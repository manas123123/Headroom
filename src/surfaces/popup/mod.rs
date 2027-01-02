mod card;
pub mod fillets;
pub mod skins;

pub use card::render_popup_card_drag_ghost;

use crate::{
    design::rgb_a,
    domain::{HotPosition, Page, ProviderId, SkinId},
    state::{Action, AppState},
    surfaces::popup::{card::render_provider_card, fillets::notch_fillets},
};
use std::{cell::RefCell, collections::HashMap, sync::Arc, time::Instant};

type PopupPageCacheEntry = (usize, f32, Option<Instant>);

thread_local! {
    static POPUP_PAGE_CACHE: RefCell<HashMap<String, PopupPageCacheEntry>> =
        RefCell::new(HashMap::new());
}

pub fn clear_transient_caches() {
    POPUP_PAGE_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        m.clear();
        m.shrink_to_fit();
    });
}

use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, Image, ImageFormat, div, ease_out_quint, img,
    prelude::*, px, rgb,
};

pub struct PopupOpts<'a> {
    pub skin: SkinId,
    pub live: bool,
    pub interactive: bool,
    pub fillets: Option<HotPosition>,
    pub external_fillets: bool,
    pub scaled: bool,
    pub id_prefix: &'a str,
    pub max_width: Option<f32>,
    pub fill_window: bool,
    pub scale_override: Option<f32>,
    pub theme_override: Option<crate::domain::ThemeId>,
    pub page_override: Option<usize>,
    pub drag: Option<crate::ui::drag_flip::DragFlipController>,
}

pub fn render_popup(
    state: &AppState,
    opts: PopupOpts<'_>,
    on_action: impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let theme = opts
        .theme_override
        .map_or_else(|| state.active_theme(), |tid| crate::design::popup_theme(tid, state.custom_theme));
    let sample = !opts.live;
    let scale = if let Some(s_ov) = opts.scale_override {
        s_ov
    } else if opts.scaled {
        state.popup_scale as f32 / 100.0
    } else {
        1.0
    };
    let s = |v: f32| px(v * scale);

    let all_ids: Vec<ProviderId> = if sample {
        vec![ProviderId(0), ProviderId(1)]
    } else {
        state.active_providers().to_vec()
    };
    let total_pages = all_ids.len().div_ceil(4).max(1);
    let cur_page = if sample {
        0
    } else {
        opts.page_override.unwrap_or(state.popup_page).min(total_pages - 1)
    };
    let ids: &[ProviderId] = if sample {
        &all_ids
    } else {
        let start = cur_page * 4;
        let end = (start + 4).min(all_ids.len());
        &all_ids[start..end]
    };

    let base_w = opts
        .max_width
        .map_or(opts.skin.width(), |mw| opts.skin.width().min(mw));
    let two_col = !opts.skin.stacked() && ids.len() >= 2 && opts.skin != SkinId::CompactRows;
    let card_inner_w = if two_col {
        ((base_w - 22.0 - 7.0) * 0.5 - 18.0) * scale
    } else {
        (base_w - 22.0 - 18.0) * scale
    }
    .max(48.0);

    let mut cards_wrap = div()
        .w_full()
        .when(opts.fill_window, |d| d.flex_1())
        .flex()
        .flex_col()
        .gap(s(7.));
    if two_col {
        let mut rows = div()
            .w_full()
            .when(opts.fill_window, |d| d.flex_1())
            .flex()
            .flex_col()
            .gap(s(7.));
        for pair in ids.chunks(2) {
            let mut row = div().w_full().flex().gap(s(7.));
            for &id in pair {
                row = row.child(div().flex_1().min_w_0().child(render_provider_card(
                    state,
                    id,
                    &opts,
                    theme,
                    scale,
                    true,
                    card_inner_w,
                    &on_action,
                )));
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1().min_w_0());
            }
            rows = rows.child(row);
        }
        cards_wrap = rows;
    } else if ids.is_empty() {
        cards_wrap = cards_wrap.child(
            div()
                .p(s(10.))
                .rounded(s(9.))
                .bg(rgb(theme.card))
                .border_1()
                .border_color(rgb_a(theme.text, 0.09))
                .text_size(s(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text))
                .child("No providers enabled"),
        );
    } else {
        for &id in ids {
            cards_wrap = cards_wrap.child(render_provider_card(
                state,
                id,
                &opts,
                theme,
                scale,
                false,
                card_inner_w,
                &on_action,
            ));
        }
    }

    let mut root = div()
        .relative()
        .flex()
        .flex_col()
        .gap(s(8.))
        .when(opts.fill_window && opts.fillets.is_none(), |d| {
            d.w_full().h_full().overflow_hidden()
        })
        .when(opts.fill_window && opts.fillets.is_some(), |d| d.w_full())
        .when(!opts.fill_window, |d| d.w(s(base_w)))
        .when(opts.live && opts.interactive && total_pages > 1, |d| {
            let cb = on_action.clone();
            d.on_scroll_wheel(move |ev, w, cx| {
                let dy = ev.delta.pixel_delta(px(20.)).y;
                if dy < px(-1.) {
                    cb(Action::StepPopupPage(1), w, cx);
                } else if dy > px(1.) {
                    cb(Action::StepPopupPage(-1), w, cx);
                }
            })
        })
        .p(s(11.))
        .when_some(opts.fillets, |d, pos| match pos {
            HotPosition::TopCenter => d.rounded_b(s(18.)),
            HotPosition::BottomCenter => d.rounded_t(s(18.)),
            HotPosition::MiddleLeft => d.rounded_r(s(18.)),
            HotPosition::MiddleRight => d.rounded_l(s(18.)),
            HotPosition::TopLeft => d.rounded_br(s(18.)),
            HotPosition::TopRight => d.rounded_bl(s(18.)),
            HotPosition::BottomLeft => d.rounded_tr(s(18.)),
            HotPosition::BottomRight => d.rounded_tl(s(18.)),
        })
        .when(opts.fillets.is_none(), |d| {
            d.rounded(s(14.))
                .border_1()
                .border_color(rgb_a(theme.text, 0.14))
                .when(opts.live && opts.id_prefix != "tray-pop", |d| {
                    d.shadow(vec![gpui::BoxShadow {
                        color: rgb_a(0x000000, 0.48).into(),
                        offset: gpui::point(px(0.), px(6.)),
                        blur_radius: px(14.),
                        spread_radius: px(0.),
                    }])
                })
        })
        .bg(rgb(theme.bg))
        .text_color(rgb(theme.text));

    if let Some(pos) = opts.fillets
        && !opts.external_fillets
    {
        for fillet in notch_fillets(pos, theme.bg) {
            root = root.child(fillet);
        }
    }

    if opts.live {
        let on_pin = on_action.clone();
        let on_ref = on_action.clone();
        let on_menu = on_action.clone();
        let pinned = state.popup_pinned;
        let interactive = opts.interactive;
        let prefix = opts.id_prefix;
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(s(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text))
                        .child("Headroom"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(s(2.))
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-pin").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(11.))
                                .when(pinned, |d| {
                                    d.bg(rgb_a(theme.accent, 0.22))
                                        .text_color(rgb(theme.accent))
                                })
                                .when(!pinned, |d| d.text_color(rgb_a(theme.text, 0.65)))
                                .when(interactive, |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| {
                                            on_pin(Action::TogglePopupPin, w, cx)
                                        })
                                })
                                .child(render_pin_icon(
                                    if pinned {
                                        rgb(theme.accent)
                                    } else {
                                        rgb_a(theme.text, 0.72)
                                    },
                                    pinned,
                                    scale,
                                )),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-refresh").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(12.))
                                .text_color(rgb_a(theme.text, 0.65))
                                .when(interactive, |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| on_ref(Action::Refresh, w, cx))
                                })
                                .child("↻"),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-more").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(12.))
                                .text_color(rgb_a(theme.text, 0.65))
                                .when(interactive && prefix != "ov-prev", |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| {
                                            on_menu(Action::TogglePopupMenu, w, cx)
                                        })
                                })
                                .child("⋯"),
                        ),
                ),
        );
    }

    let morph_dir = if opts.live && total_pages > 1 {
        let key = opts.id_prefix.to_string();
        let dur = crate::design::dur_ms(240, state.reduced_motion);
        POPUP_PAGE_CACHE.with(|cache| {
            let mut map = cache.borrow_mut();
            match map.get_mut(&key) {
                None => {
                    if map.len() > 32 {
                        map.clear();
                    }
                    map.insert(key, (cur_page, 1.0, None));
                    None
                }
                Some((prev_page, prev_dir, anim_start)) => {
                    if *prev_page != cur_page {
                        let dir = if cur_page > *prev_page { 1.0 } else { -1.0 };
                        *prev_page = cur_page;
                        *prev_dir = dir;
                        if state.reduced_motion {
                            *anim_start = None;
                            None
                        } else {
                            *anim_start = Some(Instant::now());
                            Some(dir)
                        }
                    } else if let Some(t0) = *anim_start {
                        if !state.reduced_motion && t0.elapsed() < dur {
                            Some(*prev_dir)
                        } else {
                            *anim_start = None;
                            None
                        }
                    } else {
                        None
                    }
                }
            }
        })
    } else {
        None
    };

    if let Some(dir) = morph_dir {
        let prefix = opts.id_prefix;
        root = root.child(cards_wrap.with_animation(
            gpui::ElementId::Name(format!("{prefix}-morph-p{cur_page}").into()),
            Animation::new(crate::design::dur_ms(240, state.reduced_motion))
                .with_easing(ease_out_quint()),
            move |el, d| {
                let p = 1.0 - d;
                el.opacity(0.15 + 0.85 * d).ml(px(14. * dir * scale * p))
            },
        ));
    } else {
        root = root.child(cards_wrap);
    }

    if !sample && total_pages > 1 {
        let mut pager = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(s(6.))
            .pt(s(2.));
        for i in 0..total_pages {
            let cb = on_action.clone();
            let active = i == cur_page;
            let prefix = opts.id_prefix;
            pager = pager.child(
                div()
                    .id(gpui::ElementId::Name(format!("{prefix}-pg-{i}").into()))
                    .size(s(if active { 7. } else { 6. }))
                    .rounded_full()
                    .bg(if active {
                        rgb(0xffffff)
                    } else {
                        rgb_a(0x000000, 0.45)
                    })
                    .border_1()
                    .border_color(if active {
                        rgb(0xffffff)
                    } else {
                        rgb_a(theme.text, 0.28)
                    })
                    .when(opts.interactive, |d| {
                        d.cursor_pointer()
                            .on_click(move |_, w, cx| cb(Action::SetPopupPage(i), w, cx))
                    }),
            );
        }
        root = root.child(pager);
    }

    if opts.live && opts.interactive && opts.id_prefix != "ov-prev" && state.popup_menu {
        let prefix = opts.id_prefix;
        let menu_items: [(&str, Action, bool); 4] = [
            ("Open Headroom", Action::Navigate(Page::Overview), false),
            ("Providers", Action::Navigate(Page::Providers), false),
            ("Settings", Action::Navigate(Page::Settings), false),
            ("Quit", Action::Quit, true),
        ];
        let on_leave = on_action.clone();
        let mut menu = div()
            .id(gpui::ElementId::Name(format!("{prefix}-menu-box").into()))
            .absolute()
            .top(s(32.))
            .right(s(10.))
            .w(s(146.))
            .p(s(3.))
            .rounded(s(8.))
            .bg(rgb(theme.card))
            .border_1()
            .border_color(rgb_a(theme.text, 0.20))
            .shadow_lg()
            .occlude()
            .flex()
            .flex_col()
            .gap(s(1.))
            .on_hover(move |hovered, w, cx| {
                if !*hovered {
                    on_leave(Action::TogglePopupMenu, w, cx);
                }
            });
        for (i, (label, act, danger)) in menu_items.into_iter().enumerate() {
            let cb = on_action.clone();
            menu = menu.child(
                div()
                    .id(gpui::ElementId::Name(format!("{prefix}-menu-{i}").into()))
                    .px(s(8.))
                    .py(s(4.))
                    .rounded(s(5.))
                    .text_size(s(11.5))
                    .text_color(rgb(if danger { theme.alert } else { theme.text }))
                    .cursor_pointer()
                    .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                    .on_click(move |_, w, cx| {
                        cb(Action::ClosePopup, w, cx);
                        cb(act.clone(), w, cx);
                    })
                    .child(label),
            );
        }
        root = root.child(
            menu.with_animation(
                gpui::ElementId::Name(format!("{prefix}-menu-bloom").into()),
                Animation::new(crate::design::dur_ms(150, state.reduced_motion))
                    .with_easing(ease_out_quint()),
                move |el, d| el.opacity(d).mt(px(-4. * scale * (1.0 - d))),
            ),
        );
    }

    root.into_any_element()
}

fn render_pin_icon(color: gpui::Rgba, filled: bool, scale: f32) -> impl IntoElement {
    thread_local! {
        static PIN_CACHE: RefCell<HashMap<(u32, bool), Arc<Image>>> = RefCell::new(HashMap::new());
    }
    let key_rgb = ((color.r * 255.0).round() as u32) << 24
        | ((color.g * 255.0).round() as u32) << 16
        | ((color.b * 255.0).round() as u32) << 8
        | ((color.a * 255.0).round() as u32);
    let image = PIN_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&(key_rgb, filled)) {
            return existing.clone();
        }
        let (hex, a) = crate::ui::components::svg_hex_alpha(key_rgb);
        let body = if filled {
            format!(
                r#"<path d="M7.68 3.36H16.32V5.76L14.4 6.96L14.88 12L18.24 14.4H5.76L9.12 12L9.6 6.96L7.68 5.76Z" fill="{hex}" fill-opacity="{a:.3}"/>"#
            )
        } else {
            format!(
                r#"<path d="M7.68 3.36H16.32V5.76L14.4 6.96L14.88 12L18.24 14.4H5.76L9.12 12L9.6 6.96L7.68 5.76Z" fill="none" stroke="{hex}" stroke-opacity="{a:.3}" stroke-width="1.8" stroke-linejoin="round"/>"#
            )
        };
        let svg = format!(
            r#"<svg width="32" height="32" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">{body}<line x1="12" y1="14.4" x2="12" y2="21.6" stroke="{hex}" stroke-opacity="{a:.3}" stroke-width="1.9" stroke-linecap="round"/></svg>"#
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert((key_rgb, filled), built.clone());
        built
    });
    img(image).size(px(12. * scale)).flex_none()
}
