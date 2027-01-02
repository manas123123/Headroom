use std::{io, ptr::null_mut};

use gpui::{
    Animation, AnimationExt, App, AsyncApp, Bounds, Context, Global, Render, Window, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, ease_out_quint, point, prelude::*, px, rgb, size,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{ClientToScreen, SetWindowRgn},
    UI::WindowsAndMessaging::*,
};

use crate::{
    design::{FONT_UI, dur_ms},
    domain::{HotPosition, Page, PopupMode, SkinId},
    state::{Action, AppState, SideEffect, reduce},
    surfaces::popup::{PopupOpts, fillets::notch_fillets, render_popup},
};

use super::{
    Event, FullWindow, TrayEvents, TrayState,
    hot_corner::{HotWatchState, sync_hot_watch},
    pacer::{install_hwnd_frame_pacer, mark_ui_active_ms},
    placement::{POPUP_HEIGHT, client_flush_origin, fillet_insets, popup_placement},
    window_ops::{disable_dwm_popup_border, hide_popup, native_handle, open_external_url},
};

#[derive(Clone, Copy, Default)]
pub(super) struct PopupAnim {
    pub(super) seq: u64,
    pub(super) closing: bool,
    pub(super) target_w: f32,
    pub(super) target_h: f32,
}
impl Global for PopupAnim {}

pub(super) struct PopupWindow(pub(super) WindowHandle<TrayPopup>);
impl Global for PopupWindow {}

pub(super) fn notify_popup_window(cx: &mut App) {
    if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
        let _ = pop.update(cx, |_, _, cx| cx.notify());
    }
}

pub(super) struct TrayPopup {
    focus_handle: gpui::FocusHandle,
    hwnd: Option<HWND>,
}

impl TrayPopup {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let hwnd = native_handle(window).ok();
        cx.observe_global::<TrayState>(move |this, cx| {
            if this
                .hwnd
                .is_some_and(|h| unsafe { IsWindowVisible(h) } == 0)
            {
                return;
            }
            cx.notify();
        })
        .detach();
        Self { focus_handle, hwnd }
    }
}

impl Render for TrayPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self
            .hwnd
            .is_some_and(|h| unsafe { IsWindowVisible(h) } == 0)
        {
            return gpui::div().into_any_element();
        }
        let state = cx.global::<TrayState>().0.clone();
        let hwnd = native_handle(window).ok();
        let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());

        let on_action = move |act: Action, w: &mut Window, cx: &mut App| {
            let mut next = cx.global::<TrayState>().0.clone();
            match act {
                Action::Navigate(target) => {
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Open(target));
                    }
                }
                Action::FocusInInsights { .. } => {
                    let _ = reduce(&mut next, act);
                    cx.set_global(TrayState(next));
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Open(Page::Insights));
                    }
                }
                Action::ClosePopup => {
                    if !next.popup_pinned
                        && let Some(h) = hwnd
                    {
                        hide_popup_animated(h, cx);
                    }
                    next.popup_menu = false;
                    cx.set_global(TrayState(next));
                    sync_hot_watch(cx);
                    notify_popup_window(cx);
                }
                Action::Quit => {
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Quit);
                    }
                }
                other => {
                    let effect = reduce(&mut next, other);
                    cx.set_global(TrayState(next));
                    sync_hot_watch(cx);
                    match effect {
                        SideEffect::QuitApp => {
                            if let Some(hwnd) = hwnd {
                                unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
                            }
                            if let Some(tx) = &events {
                                let _ = tx.try_send(Event::Quit);
                            }
                        }
                        SideEffect::OpenUrl(url) => {
                            open_external_url(&url);
                        }
                        _ => {
                            if let Some(full) = cx.try_global::<FullWindow>().map(|fw| fw.0) {
                                let synced = cx.global::<TrayState>().0.clone();
                                let _ = full.update(cx, |view, _, cx| {
                                    view.state.popup_pinned = synced.popup_pinned;
                                    view.state.popup_page = synced.popup_page;
                                    view.state.popup_menu = synced.popup_menu;
                                    cx.notify();
                                });
                            }
                        }
                    }
                    notify_popup_window(cx);
                }
            }
        };

        let is_notch = state.popup_mode == PopupMode::Notch;
        let fillets = is_notch.then_some(state.popup_anchor);
        let (fl, ft, fr, fb) = fillets.map_or((0., 0., 0., 0.), fillet_insets);
        let anim = cx.try_global::<PopupAnim>().copied().unwrap_or_default();
        let (fallback_w, fallback_h) = popup_dimensions(&state);
        let target_w = if anim.target_w > 0.0 {
            anim.target_w
        } else {
            fallback_w
        };
        let target_h = if anim.target_h > 0.0 {
            anim.target_h
        } else {
            fallback_h
        };
        let closing = anim.closing;
        let theme = state.active_theme();
        let corner_r = px(18.0);

        let animated = if let Some(pos) = fillets {
            let pop_el = render_popup(
                &state,
                PopupOpts {
                    skin: state.skin,
                    live: true,
                    interactive: true,
                    fillets: Some(pos),
                    external_fillets: true,
                    scaled: true,
                    id_prefix: "tray-pop",
                    max_width: None,
                    fill_window: false,
                    scale_override: None,
                    theme_override: None,
                    page_override: None,
                    drag: None,
                },
                on_action,
            );
            let (sx0, sy0) = match pos {
                HotPosition::TopCenter | HotPosition::BottomCenter => (0.72_f32, 0.52_f32),
                HotPosition::MiddleLeft | HotPosition::MiddleRight => (0.52_f32, 0.72_f32),
                HotPosition::TopLeft
                | HotPosition::TopRight
                | HotPosition::BottomLeft
                | HotPosition::BottomRight => (0.68_f32, 0.68_f32),
            };
            let mut clip_box = gpui::div()
                .overflow_hidden()
                .bg(rgb(theme.bg))
                .flex()
                .flex_col()
                .when(
                    matches!(
                        pos,
                        HotPosition::BottomLeft
                            | HotPosition::BottomCenter
                            | HotPosition::BottomRight
                    ),
                    |d| d.justify_end(),
                )
                .when(
                    matches!(pos, HotPosition::MiddleLeft | HotPosition::MiddleRight),
                    |d| d.justify_center(),
                )
                .when(
                    matches!(
                        pos,
                        HotPosition::TopRight | HotPosition::MiddleRight | HotPosition::BottomRight
                    ),
                    |d| d.items_end(),
                )
                .when(
                    matches!(pos, HotPosition::TopCenter | HotPosition::BottomCenter),
                    |d| d.items_center(),
                );
            clip_box = match pos {
                HotPosition::TopCenter => clip_box.rounded_b(corner_r),
                HotPosition::BottomCenter => clip_box.rounded_t(corner_r),
                HotPosition::MiddleLeft => clip_box.rounded_r(corner_r),
                HotPosition::MiddleRight => clip_box.rounded_l(corner_r),
                HotPosition::TopLeft => clip_box.rounded_br(corner_r),
                HotPosition::TopRight => clip_box.rounded_bl(corner_r),
                HotPosition::BottomLeft => clip_box.rounded_tr(corner_r),
                HotPosition::BottomRight => clip_box.rounded_tl(corner_r),
            };
            clip_box = clip_box.child(pop_el);

            let mut morph_box = gpui::div().relative().child(clip_box);
            for fillet in notch_fillets(pos, theme.bg) {
                morph_box = morph_box.child(fillet);
            }
            let anim_ms = if closing { 200 } else { 320 };
            morph_box
                .with_animation(
                    gpui::ElementId::Name(
                        format!(
                            "tray-pop-{}-{}",
                            if closing { "out" } else { "in" },
                            anim.seq
                        )
                        .into(),
                    ),
                    Animation::new(dur_ms(anim_ms, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| {
                        let t = if closing { 1.0 - d } else { d };
                        let cur_w = target_w * (sx0 + (1.0 - sx0) * t);
                        let cur_h = target_h * (sy0 + (1.0 - sy0) * t);
                        let alpha = (t / 0.45).clamp(0.0, 1.0);
                        el.max_w(px(cur_w)).max_h(px(cur_h)).opacity(alpha)
                    },
                )
                .into_any_element()
        } else {
            let pop_el = render_popup(
                &state,
                PopupOpts {
                    skin: state.skin,
                    live: true,
                    interactive: true,
                    fillets: None,
                    external_fillets: false,
                    scaled: true,
                    id_prefix: "tray-pop",
                    max_width: None,
                    fill_window: false,
                    scale_override: None,
                    theme_override: None,
                    page_override: None,
                    drag: None,
                },
                on_action,
            );
            let anim_ms = if closing { 170 } else { 240 };
            gpui::div()
                .child(pop_el)
                .with_animation(
                    gpui::ElementId::Name(
                        format!(
                            "tray-pop-{}-{}",
                            if closing { "out" } else { "in" },
                            anim.seq
                        )
                        .into(),
                    ),
                    Animation::new(dur_ms(anim_ms, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| {
                        let p = if closing { d } else { 1.0 - d };
                        el.opacity(1.0 - p).mt(px(10.0 * p))
                    },
                )
                .into_any_element()
        };

        gpui::div()
            .size_full()
            .flex()
            .flex_col()
            .when(
                fillets.is_none()
                    || matches!(
                        fillets,
                        Some(
                            HotPosition::BottomLeft
                                | HotPosition::BottomCenter
                                | HotPosition::BottomRight
                        )
                    ),
                |d| d.justify_end(),
            )
            .when(
                matches!(
                    fillets,
                    Some(HotPosition::MiddleLeft | HotPosition::MiddleRight)
                ),
                |d| d.justify_center(),
            )
            .when(
                matches!(
                    fillets,
                    Some(
                        HotPosition::TopRight | HotPosition::MiddleRight | HotPosition::BottomRight
                    )
                ),
                |d| d.items_end(),
            )
            .when(
                fillets.is_none()
                    || matches!(
                        fillets,
                        Some(HotPosition::TopCenter | HotPosition::BottomCenter)
                    ),
                |d| d.items_center(),
            )
            .pl(px(fl))
            .pt(px(ft))
            .pr(px(fr))
            .pb(px(fb))
            .font_family(FONT_UI)
            .track_focus(&self.focus_handle)
            .on_key_down(|ev, w, cx| {
                if ev.keystroke.key == "escape" {
                    let mut next = cx.global::<TrayState>().0.clone();
                    next.popup_menu = false;
                    cx.set_global(TrayState(next));
                    if let Ok(h) = native_handle(w) {
                        hide_popup_animated(h, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(animated)
            .into_any_element()
    }
}

pub(super) fn hide_popup_animated(hwnd: HWND, cx: &mut App) {
    let state = &cx.global::<TrayState>().0;
    let reduced = state.reduced_motion;
    let wait_ms = if state.popup_mode == PopupMode::Notch {
        210
    } else {
        180
    };
    if reduced {
        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
        return;
    }
    let prev = cx.try_global::<PopupAnim>().copied().unwrap_or_default();
    if prev.closing {
        return;
    }
    let seq = prev.seq.wrapping_add(1);
    cx.set_global(PopupAnim {
        seq,
        closing: true,
        target_w: prev.target_w,
        target_h: prev.target_h,
    });
    mark_ui_active_ms(wait_ms + 80);
    if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
        let _ = pop.update(cx, |_, win, cx| {
            win.refresh();
            cx.notify();
        });
    }
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(wait_ms))
            .await;
        let still_closing = cx
            .update(|cx| {
                cx.try_global::<PopupAnim>()
                    .is_some_and(|a| a.closing && a.seq == seq)
            })
            .unwrap_or(false);
        if still_closing {
            unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
        }
    })
    .detach();
}

pub(super) fn create_popup(cx: &mut AsyncApp) -> Result<HWND, Box<dyn std::error::Error>> {
    let handle = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(SkinId::Inline.width()), px(POPUP_HEIGHT)),
                })),
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom Quotas");
                window.on_window_should_close(cx, |window, _| {
                    hide_popup(window);
                    false
                });
                cx.new(|cx| TrayPopup::new(window, cx))
            },
        )
    })??;
    let hwnd = handle.update(cx, |_, window, _| native_handle(window))??;
    disable_dwm_popup_border(hwnd);
    install_hwnd_frame_pacer(hwnd, false);
    let _ = cx.update(|cx| {
        cx.set_global(PopupWindow(handle));
        if let Some(shared) = cx.try_global::<HotWatchState>().map(|w| w.0.clone())
            && let Ok(mut guard) = shared.lock()
        {
            guard.popup_hwnd = hwnd as isize;
        }
    });
    Ok(hwnd)
}

pub(super) fn show_popup(
    hwnd: HWND,
    anchor: RECT,
    corner_pos: Option<HotPosition>,
    width: f32,
    height: f32,
) -> io::Result<()> {
    let (mut bounds, _corner_diameter) = popup_placement(anchor, corner_pos, width, height)?;
    let req_w = bounds.right - bounds.left;
    let req_h = bounds.bottom - bounds.top;
    unsafe {
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            req_w,
            req_h,
            SWP_NOACTIVATE,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut win_rect = RECT::default();
        let mut client_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect) != 0 && GetClientRect(hwnd, &mut client_rect) != 0 {
            let nc_w = (win_rect.right - win_rect.left) - (client_rect.right - client_rect.left);
            let nc_h = (win_rect.bottom - win_rect.top) - (client_rect.bottom - client_rect.top);
            let mut origin = POINT { x: 0, y: 0 };
            let (cx0, cy0) = if ClientToScreen(hwnd, &mut origin) != 0 {
                (origin.x - win_rect.left, origin.y - win_rect.top)
            } else {
                (0, 0)
            };
            if corner_pos.is_some() {
                let (adj_left, adj_top) = client_flush_origin(bounds, cx0, cy0);
                bounds.left = adj_left;
                bounds.top = adj_top;
                if nc_w != 0 || nc_h != 0 || cx0 != 0 || cy0 != 0 {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        bounds.left,
                        bounds.top,
                        req_w + nc_w,
                        req_h + nc_h,
                        SWP_NOACTIVATE,
                    );
                }
                SetWindowRgn(hwnd, null_mut(), 1);
            } else {
                if nc_w > 0 || nc_h > 0 {
                    bounds.left -= nc_w;
                    bounds.top -= nc_h;
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        bounds.left,
                        bounds.top,
                        req_w + nc_w,
                        req_h + nc_h,
                        SWP_NOACTIVATE,
                    );
                }
                SetWindowRgn(hwnd, null_mut(), 1);
            }
        } else {
            SetWindowRgn(hwnd, null_mut(), 1);
        }
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            0,
            0,
            SWP_NOSIZE | SWP_SHOWWINDOW,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

pub(super) fn popup_dimensions(state: &AppState) -> (f32, f32) {
    let ids = state.active_providers();
    let count = ids.len().min(4);
    let rows = count.div_ceil(2);
    let scale = state.popup_scale as f32 / 100.0;
    let base_h = if count == 0 {
        120.
    } else {
        let (rows_n, card_h) = match state.skin {
            SkinId::Inline => (count, 96.),
            SkinId::CompactRows => (count, 82.),
            SkinId::QuotaColumns => (count, 114.),
            SkinId::Dots => (rows, 136.),
            SkinId::Grid | SkinId::Lines => (rows, 140.),
            SkinId::Columns => (rows, 132.),
            SkinId::Numerals => (rows, 160.),
            SkinId::NumeralsCompact => (rows, 144.),
            SkinId::Hatched | SkinId::Balance | SkinId::ProviderColumns => (rows, 100.),
        };
        54. + rows_n as f32 * card_h + rows_n.saturating_sub(1) as f32 * 7. + 28.
    };
    let pager = if ids.len() > 4 { 22. } else { 0. };
    (state.skin.width() * scale, (base_h + pager) * scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ProviderId;

    #[test]
    fn popup_dimensions_scale_and_add_pager_over_four_providers() {
        let mut s = AppState::new();
        s.enabled_order.clear();
        let (w0, h0) = popup_dimensions(&s);
        assert_eq!(w0, SkinId::Inline.width());
        assert_eq!(h0, 120.);

        s.enabled_order = vec![ProviderId(0)];
        let (_, h1) = popup_dimensions(&s);
        assert_eq!(h1, 54. + 96. + 28.);

        s.enabled_order = vec![ProviderId(0), ProviderId(1)];
        let (_, h2) = popup_dimensions(&s);
        assert_eq!(h2, 54. + 2. * 96. + 7. + 28.);

        s.enabled_order = (0..3).map(ProviderId).collect();
        let (_, h3) = popup_dimensions(&s);
        assert_eq!(h3, 54. + 3. * 96. + 14. + 28.);

        s.enabled_order = (0..4).map(ProviderId).collect();
        let (_, h4) = popup_dimensions(&s);
        assert_eq!(h4, 54. + 4. * 96. + 21. + 28.);

        s.enabled_order = (0..5).map(ProviderId).collect();
        let (_, h5) = popup_dimensions(&s);
        assert_eq!(h5, h4 + 22.);

        s.skin = SkinId::Dots;
        s.popup_scale = 125;
        let (wd, hd) = popup_dimensions(&s);
        assert_eq!(wd, SkinId::Dots.width() * 1.25);
        assert_eq!(hd, (54. + 2. * 136. + 7. + 28. + 22.) * 1.25);
    }

    #[test]
    fn popup_dimensions_verified_for_all_provider_counts_and_skins() {
        let natural_card_h = |skin: SkinId| -> f32 {
            match skin {
                SkinId::Inline => 94.,
                SkinId::CompactRows => 80.,
                SkinId::QuotaColumns => 112.,
                SkinId::Dots => 134.,
                SkinId::Grid | SkinId::Lines => 138.,
                SkinId::Columns => 130.,
                SkinId::Numerals => 158.08,
                SkinId::NumeralsCompact => 141.12,
                SkinId::Hatched | SkinId::Balance => 98.,
                SkinId::ProviderColumns => 96.,
            }
        };
        for skin in SkinId::ALL {
            let two_col = !skin.stacked() && skin != SkinId::CompactRows;
            let inner_card_w = if two_col {
                (skin.width() - 22. - 7.) * 0.5
            } else {
                skin.width() - 22.
            };
            assert!(
                inner_card_w >= 110.0,
                "skin={skin:?} 2-col card too narrow: {inner_card_w}"
            );
            for scale in [100u16, 125u16] {
                let mut s = AppState::new();
                s.skin = skin;
                s.popup_scale = scale;
                let sf = scale as f32 / 100.0;

                let mut prev_h = 0.0_f32;
                let mut h_at_4 = 0.0_f32;
                for count in [0usize, 1, 2, 3, 4, 5, 6, 9] {
                    s.enabled_order = (0..count).map(ProviderId).collect();
                    let (w, h) = popup_dimensions(&s);
                    assert_eq!(w, skin.width() * sf, "skin={skin:?} count={count}");

                    let natural_h = if count == 0 {
                        90.0 * sf
                    } else {
                        let vis_count = count.min(4);
                        let rows_n = if two_col {
                            vis_count.div_ceil(2)
                        } else {
                            vis_count
                        };
                        let pager_nat = if count > 4 { 17.0 } else { 0.0 };
                        (52.0
                            + rows_n as f32 * natural_card_h(skin)
                            + rows_n.saturating_sub(1) as f32 * 7.0
                            + pager_nat)
                            * sf
                    };
                    assert!(
                        h >= natural_h,
                        "skin={skin:?} count={count} scale={scale}: h={h} < natural={natural_h}"
                    );
                    assert!(
                        h - natural_h <= 45.0 * sf,
                        "skin={skin:?} count={count} scale={scale}: excess={}",
                        h - natural_h
                    );

                    if count == 0 {
                        assert_eq!(h, 120.0 * sf);
                    } else if count <= 4 {
                        assert!(
                            h >= prev_h,
                            "non-monotonic height for {skin:?} count={count}: {h} < {prev_h}"
                        );
                        prev_h = h;
                        if count == 4 {
                            h_at_4 = h;
                        }
                    } else {
                        assert!(
                            (h - (h_at_4 + 22.0 * sf)).abs() < 1e-3,
                            "pager height mismatch for {skin:?} count={count}"
                        );
                    }
                }
            }
        }
    }
}
