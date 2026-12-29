use crate::{
    design::{FONT_UI, MS_PAGE_ENTER, MS_POPUP_OPEN, ShellTokens, c, dur_ms, rgb_a},
    domain::{HotPosition, Page, PopupMode},
    providers::registry,
    state::{Action, AppState, SideEffect, ToastMessage, reduce},
    surfaces::popup::{PopupOpts, render_popup},
    ui::{
        components::{BtnSize, BtnVariant, f_btn},
        pages::{
            insights::render_insights, overview::render_overview, providers::render_providers,
            settings::render_settings, studio::render_studio,
        },
    },
};
use gpui::{
    Animation, AnimationExt, ClipboardItem, Context, FontWeight, Render, Window, div,
    ease_out_quint, prelude::*, px, rgb,
};

#[derive(Clone, Default)]
pub struct ClosingFlags {
    pub src_menu: Option<crate::domain::ProviderId>,
    pub ins_customize: bool,
    pub hot_panel: bool,
    pub alert_panel: bool,
    pub notice: Option<String>,
}

pub struct HeadroomApp {
    pub state: AppState,
    pub focus_handle: gpui::FocusHandle,
    pub popup_closing: bool,
    pub toast_closing: Option<ToastMessage>,
    pub closing: ClosingFlags,
    pub on_sync_tray: Option<Box<dyn Fn(&AppState, &mut gpui::App) + 'static>>,
    pub on_hide_or_quit: Option<Box<dyn Fn(bool, &mut gpui::App) + 'static>>,
    pub on_desktop_popup: Option<Box<dyn Fn(PopupMode, &mut gpui::App) + 'static>>,
}

impl HeadroomApp {
    pub fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        Self {
            state,
            focus_handle: cx.focus_handle(),
            popup_closing: false,
            toast_closing: None,
            closing: ClosingFlags::default(),
            on_sync_tray: None,
            on_hide_or_quit: None,
            on_desktop_popup: None,
        }
    }

    pub fn dispatch(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        // Deduplicate chart hover enter/leave to guarantee zero redundant paints.
        match action {
            Action::InsightsHoverBurndownEnter(i)
                if self.state.ins_bd_hover
                    == Some(i.min(crate::analytics::burndown::HIST_STEPS)) =>
            {
                return;
            }
            Action::InsightsHoverBurndownLeave(i) if self.state.ins_bd_hover != Some(i) => {
                return;
            }
            _ => {}
        }
        // Intercept unpinned ClosePopup and DismissToast for smooth reverse exit animations.
        if !self.state.reduced_motion {
            match &action {
                Action::ClosePopup if self.state.popup_open && !self.state.popup_pinned => {
                    if !self.popup_closing {
                        self.popup_closing = true;
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(160))
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                if app.popup_closing {
                                    app.popup_closing = false;
                                    let _ = reduce(&mut app.state, Action::ClosePopup);
                                    #[cfg(windows)]
                                    crate::tray::mark_ui_active_ms(220);
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                        #[cfg(windows)]
                        crate::tray::mark_ui_active_ms(220);
                        cx.notify();
                    }
                    return;
                }
                Action::DismissToast if self.state.toast.is_some() => {
                    if self.toast_closing.is_none() {
                        self.toast_closing = self.state.toast.take();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(160))
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                app.toast_closing = None;
                                #[cfg(windows)]
                                crate::tray::mark_ui_active_ms(220);
                                cx.notify();
                            });
                        })
                        .detach();
                        #[cfg(windows)]
                        crate::tray::mark_ui_active_ms(220);
                        cx.notify();
                    }
                    return;
                }
                Action::TogglePopup | Action::TestNotch => {
                    self.popup_closing = false;
                }
                Action::SendTestToast => {
                    self.toast_closing = None;
                }
                Action::DismissNotice if self.state.notice.is_some() => {
                    if self.closing.notice.is_none() {
                        self.closing.notice = self.state.notice.take();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(150))
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                app.closing.notice = None;
                                cx.notify();
                            });
                        })
                        .detach();
                        #[cfg(windows)]
                        crate::tray::mark_ui_active_ms(180);
                        cx.notify();
                    }
                    return;
                }
                Action::ToggleHotCorner if self.state.hot_enabled => {
                    self.closing.hot_panel = true;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(150))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            app.closing.hot_panel = false;
                            cx.notify();
                        });
                    })
                    .detach();
                }
                Action::ToggleHotCorner => {
                    self.closing.hot_panel = false;
                }
                Action::ToggleAlert if self.state.alert_enabled => {
                    self.closing.alert_panel = true;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(150))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            app.closing.alert_panel = false;
                            cx.notify();
                        });
                    })
                    .detach();
                }
                Action::ToggleAlert => {
                    self.closing.alert_panel = false;
                }
                Action::InsightsToggleCustomize if self.state.ins_customize_open => {
                    self.closing.ins_customize = true;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(140))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            app.closing.ins_customize = false;
                            cx.notify();
                        });
                    })
                    .detach();
                }
                Action::InsightsToggleCustomize => {
                    self.closing.ins_customize = false;
                }
                Action::ToggleSourceMenu(id) if self.state.open_src_menu == Some(*id) => {
                    let prev = *id;
                    self.closing.src_menu = Some(prev);
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(140))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            if app.closing.src_menu == Some(prev) {
                                app.closing.src_menu = None;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
                Action::ToggleSourceMenu(_) => {
                    self.closing.src_menu = None;
                }
                Action::CloseSourceMenu | Action::PickSource { .. }
                    if self.state.open_src_menu.is_some() =>
                {
                    if let Some(prev) = self.state.open_src_menu {
                        self.closing.src_menu = Some(prev);
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(140))
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                if app.closing.src_menu == Some(prev) {
                                    app.closing.src_menu = None;
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    }
                }
                _ => {}
            }
        }
        #[cfg(windows)]
        let anim_ms: u64 = if !self.state.reduced_motion
            && matches!(
                action,
                Action::Navigate(_)
                    | Action::SetStudioTab(_)
                    | Action::InsightsSetHmMode(_)
                    | Action::InsightsToggleCustomize
                    | Action::ToggleProvider(_)
                    | Action::ToggleSourceMenu(_)
                    | Action::ToggleHotCorner
                    | Action::ToggleAlert
                    | Action::ToggleAlertReset
                    | Action::ToggleCredits
                    | Action::ToggleReducedMotion
                    | Action::ToggleHoverOpen
                    | Action::ToggleLaunchAtSignin
                    | Action::ToggleRecordHistory
                    | Action::SendTestToast
                    | Action::DismissToast
                    | Action::ClosePopup
                    | Action::TestNotch
                    | Action::TogglePopup
                    | Action::TogglePopupMenu
                    | Action::ToggleSidebar
            ) {
            260
        } else {
            80
        };
        let effect = reduce(&mut self.state, action);
        match effect {
            SideEffect::SyncTrayState => {
                if let Some(f) = &self.on_sync_tray {
                    f(&self.state, cx);
                }
            }
            SideEffect::HideMainWindow => {
                if let Some(f) = &self.on_hide_or_quit {
                    f(false, cx);
                } else {
                    window.remove_window();
                }
            }
            SideEffect::QuitApp => {
                if let Some(f) = &self.on_hide_or_quit {
                    f(true, cx);
                } else {
                    cx.quit();
                }
            }
            SideEffect::CopyInsightsJson => {
                let win = self.state.ins_window;
                let range = self.state.ins_range.short_label();
                let entries: Vec<String> = self
                    .state
                    .insights_providers()
                    .into_iter()
                    .map(|id| {
                        let meta = registry::get(id).meta;
                        let q = self.state.quota(id, win, false);
                        let rem = q.remaining.map_or("null".to_string(), |v| v.to_string());
                        format!(
                            "    {{\"id\": {}, \"name\": \"{}\", \"remaining_pct\": {rem}}}",
                            id.0, meta.name
                        )
                    })
                    .collect();
                let json = format!(
                    "{{\n  \"window\": \"{}\",\n  \"range\": \"{range}\",\n  \"providers\": [\n{}\n  ]\n}}",
                    if win == 0 { "5h" } else { "Weekly" },
                    entries.join(",\n")
                );
                cx.write_to_clipboard(ClipboardItem::new_string(json));
            }
            SideEffect::ShowDesktopNotch => {
                if let Some(f) = &self.on_desktop_popup {
                    self.state.popup_open = false;
                    if let Some(sync) = &self.on_sync_tray {
                        sync(&self.state, cx);
                    }
                    f(PopupMode::Notch, cx);
                }
            }
            SideEffect::ShowDesktopFloat => {
                if let Some(f) = &self.on_desktop_popup {
                    self.state.popup_open = false;
                    if let Some(sync) = &self.on_sync_tray {
                        sync(&self.state, cx);
                    }
                    f(PopupMode::Tray, cx);
                }
            }
            SideEffect::OpenUrl(url) => {
                #[cfg(windows)]
                crate::tray::open_external_url(&url);
                #[cfg(not(windows))]
                let _ = url;
            }
            SideEffect::None => {}
        }
        #[cfg(windows)]
        crate::tray::mark_ui_active_ms(anim_ms);
        cx.notify();
    }

    fn brand_logo() -> gpui::Div {
        let dot = |lit: bool| {
            div()
                .size(px(4.))
                .rounded_full()
                .bg(rgb(if lit { 0xffffff } else { 0x60cdff }))
        };
        div()
            .size(px(22.))
            .flex_none()
            .rounded(px(5.))
            .bg(rgb(0x1a1a1a))
            .border_1()
            .border_color(rgb_a(0xffffff, 0.22))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.5))
            .child(div().flex().gap(px(2.5)).child(dot(true)).child(dot(true)))
            .child(div().flex().gap(px(2.5)).child(dot(true)).child(dot(false)))
    }
}

impl Render for HeadroomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = ShellTokens::for_polarity(self.state.shell);
        let entity = cx.entity();
        let on_action = move |act: Action, w: &mut Window, cx: &mut gpui::App| {
            entity.update(cx, |this, cx| this.dispatch(act, w, cx));
        };

        // Sidebar
        let collapsed = self.state.sidebar_collapsed;
        let on_sb = on_action.clone();
        let mut nav = div().flex().flex_col().gap(px(2.)).flex_1().px(px(10.));
        for p in Page::ALL {
            let active = self.state.page == p;
            let cb = on_action.clone();
            let count = if p == Page::Providers {
                Some(self.state.active_providers().len())
            } else {
                None
            };
            let mut item = div()
                .id(gpui::ElementId::Name(format!("nav-{}", p.label()).into()))
                .relative()
                .flex()
                .items_center()
                .when(collapsed, |d| d.justify_center().px_0())
                .when(!collapsed, |d| d.justify_between().px(px(12.)))
                .py(px(9.))
                .rounded(px(6.))
                .text_size(px(13.))
                .cursor_pointer()
                .when(active, |d| {
                    d.bg(c(t.layer))
                        .text_color(c(t.text))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(9.))
                                .bottom(px(9.))
                                .w(px(3.))
                                .rounded_full()
                                .bg(c(t.accent)),
                        )
                })
                .when(!active, |d| {
                    d.text_color(c(t.text_2))
                        .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                })
                .on_click(move |_, w, cx| cb(Action::Navigate(p), w, cx))
                .child(if collapsed {
                    p.label().chars().next().unwrap_or('•').to_string()
                } else {
                    p.label().to_string()
                });
            if !collapsed && let Some(cnt) = count {
                item = item.child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded_full()
                        .bg(c(t.card_solid))
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(t.text_2))
                        .child(format!("{cnt}")),
                );
            }
            nav = nav.child(item);
        }

        let sidebar_header = if !collapsed {
            div()
                .h(px(40.))
                .flex_none()
                .flex()
                .items_center()
                .pt(px(6.))
                .child({
                    let d = div()
                        .id("drag-sb-brand")
                        .flex_1()
                        .h_full()
                        .pl(px(16.))
                        .pr(px(8.))
                        .window_control_area(gpui::WindowControlArea::Drag)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(Self::brand_logo())
                        .child("Headroom");
                    #[cfg(windows)]
                    let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                        cx.stop_propagation();
                        if ev.click_count >= 2 {
                            crate::tray::toggle_maximize(w);
                        } else {
                            crate::tray::begin_window_drag(w);
                        }
                    });
                    d
                })
                .child(
                    div()
                        .id("sb-toggle")
                        .size(px(26.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(c(t.text_3))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                        .on_click(move |_, w, cx| on_sb(Action::ToggleSidebar, w, cx))
                        .child("«"),
                )
                .child({
                    let d = div()
                        .id("drag-sb-r")
                        .w(px(10.))
                        .h_full()
                        .window_control_area(gpui::WindowControlArea::Drag);
                    #[cfg(windows)]
                    let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                        cx.stop_propagation();
                        if ev.click_count >= 2 {
                            crate::tray::toggle_maximize(w);
                        } else {
                            crate::tray::begin_window_drag(w);
                        }
                    });
                    d
                })
        } else {
            div()
                .h(px(40.))
                .flex_none()
                .flex()
                .items_center()
                .pt(px(6.))
                .child({
                    let d = div()
                        .id("drag-sbc-l")
                        .flex_1()
                        .h_full()
                        .window_control_area(gpui::WindowControlArea::Drag);
                    #[cfg(windows)]
                    let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                        cx.stop_propagation();
                        if ev.click_count >= 2 {
                            crate::tray::toggle_maximize(w);
                        } else {
                            crate::tray::begin_window_drag(w);
                        }
                    });
                    d
                })
                .child(
                    div()
                        .id("sb-toggle")
                        .size(px(26.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(c(t.text_3))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                        .on_click(move |_, w, cx| on_sb(Action::ToggleSidebar, w, cx))
                        .child("»"),
                )
                .child({
                    let d = div()
                        .id("drag-sbc-r")
                        .flex_1()
                        .h_full()
                        .window_control_area(gpui::WindowControlArea::Drag);
                    #[cfg(windows)]
                    let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                        cx.stop_propagation();
                        if ev.click_count >= 2 {
                            crate::tray::toggle_maximize(w);
                        } else {
                            crate::tray::begin_window_drag(w);
                        }
                    });
                    d
                })
        };

        let sidebar = div()
            .w(px(if collapsed { 58. } else { 232. }))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pb(px(12.))
            .child(sidebar_header)
            .child(nav);

        // Top bar (clean Win11 caption controls)
        let on_min = on_action.clone();
        let on_max = on_action.clone();
        let on_close = on_action.clone();
        let title_bar = div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1().h_full().pt(px(6.)).child({
                let d = div()
                    .id("drag-titlebar")
                    .size_full()
                    .window_control_area(gpui::WindowControlArea::Drag);
                #[cfg(windows)]
                let d = d.on_mouse_down(gpui::MouseButton::Left, |ev, w, cx| {
                    cx.stop_propagation();
                    if ev.click_count >= 2 {
                        crate::tray::toggle_maximize(w);
                    } else {
                        crate::tray::begin_window_drag(w);
                    }
                });
                d
            }))
            .child(
                div()
                    .flex()
                    .h_full()
                    .child(
                        div()
                            .id("cap-min")
                            .w(px(44.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .text_color(c(t.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                            .on_click(move |_, w, _| w.minimize_window())
                            .child("─"),
                    )
                    .child(
                        div()
                            .id("cap-max")
                            .w(px(44.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(c(t.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(c(t.layer)).text_color(c(t.text)))
                            .on_click(move |_, w, cx| {
                                let _ = &on_max;
                                let _ = cx;
                                #[cfg(windows)]
                                crate::tray::toggle_maximize(w);
                                #[cfg(not(windows))]
                                w.zoom_window();
                            })
                            .child(
                                div()
                                    .size(px(10.))
                                    .border_1()
                                    .border_color(c(t.text_2))
                                    .rounded(px(1.)),
                            ),
                    )
                    .child(
                        div()
                            .id("cap-close")
                            .w(px(44.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .text_color(c(t.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(c(t.danger_bg)).text_color(rgb(0xffffff)))
                            .on_click(move |_, w, cx| {
                                let _ = &on_min;
                                on_close(Action::Relaunch, w, cx);
                            })
                            .child("✕"),
                    ),
            );

        // Active page body
        let sidebar_w = if collapsed { 58. } else { 232. };
        let content_width = (f32::from(window.viewport_size().width) - sidebar_w - 64.).max(320.);
        let page_el = match self.state.page {
            Page::Overview => render_overview(&self.state, t, &on_action),
            Page::Insights => render_insights(&self.state, t, &self.closing, &on_action),
            Page::Providers => {
                render_providers(&self.state, t, &self.closing, content_width, &on_action)
            }
            Page::Studio => render_studio(&self.state, t, &on_action),
            Page::Settings => render_settings(&self.state, t, &self.closing, &on_action),
        };

        let mut inner = div().w_full().flex().flex_col().gap(px(16.));
        let notice_is_closing = self.state.notice.is_none() && self.closing.notice.is_some();
        if let Some(msg) = self.state.notice.as_ref().or(self.closing.notice.as_ref()) {
            let on_dis = on_action.clone();
            inner = inner.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(c(t.accent_soft))
                    .border_1()
                    .border_color(rgb_a(t.accent >> 8, 0.32))
                    .text_size(px(12.5))
                    .text_color(c(t.text))
                    .child(msg.clone())
                    .child(
                        f_btn("notice-dismiss", "✕", BtnVariant::Ghost, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| on_dis(Action::DismissNotice, w, cx)),
                    )
                    .with_animation(
                        gpui::ElementId::Name(
                            if notice_is_closing {
                                "notice-out"
                            } else {
                                "notice-in"
                            }
                            .into(),
                        ),
                        Animation::new(dur_ms(
                            if notice_is_closing { 150 } else { 180 },
                            self.state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if notice_is_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).mt(px(-6. * p))
                        },
                    ),
            );
        }
        inner = inner.child(
            div().child(page_el).with_animation(
                gpui::ElementId::Name(format!("page-enter-{}", self.state.page.label()).into()),
                Animation::new(dur_ms(MS_PAGE_ENTER, self.state.reduced_motion))
                    .with_easing(ease_out_quint()),
                |el, d| el.opacity(0.25 + 0.75 * d).mt(px(8. * (1.0 - d))),
            ),
        );

        let content_pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c(t.layer))
            .rounded_tl(px(10.))
            .border_t_1()
            .border_l_1()
            .border_color(c(t.stroke))
            .flex()
            .flex_col()
            .child(title_bar)
            .child(
                div()
                    .id("main-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px(px(32.))
                    .pt(px(6.))
                    .pb(px(56.))
                    .child(inner),
            );

        let on_key = on_action.clone();
        let popup_open = self.state.popup_open;
        let src_menu_open = self.state.open_src_menu.is_some();
        let ins_cust_open = self.state.ins_customize_open;
        let prov_search = self.state.page == Page::Providers && self.state.prov_search_focused;
        let cur_query = self.state.prov_query.clone();
        let mica_bg = {
            use std::sync::{Arc, OnceLock};
            let light = t.is_light();
            static DARK_BG: OnceLock<Arc<gpui::Image>> = OnceLock::new();
            static LIGHT_BG: OnceLock<Arc<gpui::Image>> = OnceLock::new();
            let image = if light {
                LIGHT_BG
                    .get_or_init(|| {
                        let svg = r##"<svg width="1280" height="720" viewBox="0 0 1280 720" preserveAspectRatio="none" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="g1" cx="8%" cy="0%" r="68%"><stop offset="0%" stop-color="#0067c0" stop-opacity="0.07"/><stop offset="100%" stop-color="#0067c0" stop-opacity="0"/></radialGradient><radialGradient id="g2" cx="92%" cy="92%" r="62%"><stop offset="0%" stop-color="#0067c0" stop-opacity="0.045"/><stop offset="100%" stop-color="#0067c0" stop-opacity="0"/></radialGradient></defs><rect width="1280" height="720" fill="url(#g1)"/><rect width="1280" height="720" fill="url(#g2)"/></svg>"##;
                        Arc::new(gpui::Image::from_bytes(
                            gpui::ImageFormat::Svg,
                            svg.as_bytes().to_vec(),
                        ))
                    })
                    .clone()
            } else {
                DARK_BG
                    .get_or_init(|| {
                        let svg = r##"<svg width="1280" height="720" viewBox="0 0 1280 720" preserveAspectRatio="none" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="g1" cx="8%" cy="0%" r="68%"><stop offset="0%" stop-color="#60cdff" stop-opacity="0.11"/><stop offset="100%" stop-color="#60cdff" stop-opacity="0"/></radialGradient><radialGradient id="g2" cx="92%" cy="92%" r="62%"><stop offset="0%" stop-color="#60cdff" stop-opacity="0.065"/><stop offset="100%" stop-color="#60cdff" stop-opacity="0"/></radialGradient></defs><rect width="1280" height="720" fill="url(#g1)"/><rect width="1280" height="720" fill="url(#g2)"/></svg>"##;
                        Arc::new(gpui::Image::from_bytes(
                            gpui::ImageFormat::Svg,
                            svg.as_bytes().to_vec(),
                        ))
                    })
                    .clone()
            };
            gpui::img(image)
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(gpui::ObjectFit::Fill)
        };
        let mut root = div()
            .relative()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(move |ev, w, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "escape" {
                    if popup_open {
                        on_key(Action::ClosePopup, w, cx);
                    } else if src_menu_open {
                        on_key(Action::CloseSourceMenu, w, cx);
                    } else if ins_cust_open {
                        on_key(Action::InsightsToggleCustomize, w, cx);
                    } else if prov_search {
                        on_key(Action::SetProviderSearchFocused(false), w, cx);
                    }
                    return;
                }
                if prov_search {
                    if key == "backspace" {
                        let mut q = cur_query.clone();
                        q.pop();
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key == "space" {
                        let mut q = cur_query.clone();
                        q.push(' ');
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key == "enter" {
                        on_key(Action::SetProviderSearchFocused(false), w, cx);
                    } else if let Some(ch) = &ev.keystroke.key_char
                        && !ev.keystroke.modifiers.control
                        && !ev.keystroke.modifiers.alt
                        && !ch.chars().any(|c| c.is_control())
                    {
                        let mut q = cur_query.clone();
                        q.push_str(ch);
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key.len() == 1
                        && !ev.keystroke.modifiers.control
                        && !ev.keystroke.modifiers.alt
                    {
                        let mut q = cur_query.clone();
                        q.push_str(key);
                        on_key(Action::SetProviderQuery(q), w, cx);
                    }
                }
            })
            .bg(c(t.mica))
            .text_color(c(t.text))
            .font_family(FONT_UI)
            .text_size(px(13.5))
            .flex()
            .child(mica_bg)
            .child(sidebar)
            .child(content_pane);

        // In-window popup / notch preview overlay
        if self.state.popup_open {
            let pop_closing = self.popup_closing;
            let on_bd = on_action.clone();
            root = root.child(
                div()
                    .id("popup-backdrop")
                    .absolute()
                    .inset_0()
                    .bg(rgb_a(0x000000, 0.28))
                    .on_click(move |_, w, cx| on_bd(Action::ClosePopup, w, cx))
                    .with_animation(
                        gpui::ElementId::Name(
                            if pop_closing {
                                "backdrop-out"
                            } else {
                                "backdrop-in"
                            }
                            .into(),
                        ),
                        Animation::new(dur_ms(160, self.state.reduced_motion))
                            .with_easing(ease_out_quint()),
                        move |el, d| el.opacity(if pop_closing { 1.0 - d } else { d }),
                    ),
            );

            let fillets = if self.state.popup_mode == PopupMode::Notch {
                Some(self.state.popup_anchor)
            } else {
                None
            };
            let pop_el = render_popup(
                &self.state,
                PopupOpts {
                    skin: self.state.skin,
                    live: true,
                    interactive: true,
                    fillets,
                    external_fillets: false,
                    scaled: true,
                    id_prefix: "live-pop",
                    max_width: None,
                    fill_window: false,
                },
                on_action.clone(),
            );
            let mut host = div().absolute();
            host = match (self.state.popup_mode, self.state.popup_anchor) {
                (PopupMode::Tray, HotPosition::BottomLeft) => host.bottom(px(16.)).left(px(16.)),
                (PopupMode::Tray, _) => host.bottom(px(16.)).right(px(16.)),
                (PopupMode::Notch, HotPosition::TopLeft) => host.top_0().left_0(),
                (PopupMode::Notch, HotPosition::TopCenter) => {
                    host.top_0().left_0().right_0().flex().justify_center()
                }
                (PopupMode::Notch, HotPosition::TopRight) => host.top_0().right_0(),
                (PopupMode::Notch, HotPosition::MiddleLeft) => {
                    host.left_0().top_0().bottom_0().flex().items_center()
                }
                (PopupMode::Notch, HotPosition::MiddleRight) => {
                    host.right_0().top_0().bottom_0().flex().items_center()
                }
                (PopupMode::Notch, HotPosition::BottomLeft) => host.bottom_0().left_0(),
                (PopupMode::Notch, HotPosition::BottomCenter) => {
                    host.bottom_0().left_0().right_0().flex().justify_center()
                }
                (PopupMode::Notch, HotPosition::BottomRight) => host.bottom_0().right_0(),
            };
            let (dx, dy) = match (self.state.popup_mode, self.state.popup_anchor) {
                (
                    PopupMode::Notch,
                    HotPosition::TopLeft | HotPosition::TopCenter | HotPosition::TopRight,
                ) => (0.0, -16.0),
                (PopupMode::Notch, HotPosition::MiddleLeft) => (-16.0, 0.0),
                (PopupMode::Notch, HotPosition::MiddleRight) => (16.0, 0.0),
                (
                    PopupMode::Notch,
                    HotPosition::BottomLeft | HotPosition::BottomCenter | HotPosition::BottomRight,
                ) => (0.0, 16.0),
                (PopupMode::Tray, _) => (0.0, 12.0),
            };
            root = root.child(
                host.child(
                    div().child(pop_el).with_animation(
                        gpui::ElementId::Name(
                            format!(
                                "live-pop-{}-{:?}-{:?}",
                                if pop_closing { "out" } else { "in" },
                                self.state.popup_mode,
                                self.state.popup_anchor
                            )
                            .into(),
                        ),
                        Animation::new(dur_ms(
                            if pop_closing { 160 } else { MS_POPUP_OPEN },
                            self.state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if pop_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).mt(px(dy * p)).ml(px(dx * p))
                        },
                    ),
                ),
            );
        }

        // Floating Toast notification
        let toast_is_closing = self.state.toast.is_none() && self.toast_closing.is_some();
        if let Some(toast) = self.state.toast.as_ref().or(self.toast_closing.as_ref()) {
            let on_dis = on_action.clone();
            root = root.child(
                div()
                    .absolute()
                    .right(px(18.))
                    .bottom(px(18.))
                    .w(px(320.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(t.stroke_strong))
                    .flex()
                    .child(div().w(px(3.)).flex_none().bg(c(t.accent)))
                    .child(
                        div()
                            .flex_1()
                            .p(px(12.))
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child(toast.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(c(t.text_2))
                                            .child(toast.body.clone()),
                                    ),
                            )
                            .child(
                                f_btn("toast-close", "✕", BtnVariant::Ghost, BtnSize::Sm, t)
                                    .on_click(move |_, w, cx| on_dis(Action::DismissToast, w, cx)),
                            ),
                    )
                    .with_animation(
                        gpui::ElementId::Name(
                            if toast_is_closing {
                                "toast-out"
                            } else {
                                "toast-in"
                            }
                            .into(),
                        ),
                        Animation::new(dur_ms(
                            if toast_is_closing { 160 } else { 200 },
                            self.state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if toast_is_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).mr(px(-18. * p))
                        },
                    ),
            );
        }

        #[cfg(windows)]
        if !window.is_maximized() {
            use crate::tray::{TopResizeEdge, begin_top_resize};
            root = root.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(6.))
                    .flex()
                    .child(
                        div()
                            .id("resize-tl")
                            .w(px(12.))
                            .h_full()
                            .cursor(gpui::CursorStyle::ResizeUpLeftDownRight)
                            .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                                cx.stop_propagation();
                                begin_top_resize(w, TopResizeEdge::TopLeft);
                            }),
                    )
                    .child(
                        div()
                            .id("resize-t")
                            .flex_1()
                            .h_full()
                            .cursor(gpui::CursorStyle::ResizeUpDown)
                            .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                                cx.stop_propagation();
                                begin_top_resize(w, TopResizeEdge::Top);
                            }),
                    )
                    .child(
                        div()
                            .id("resize-tr")
                            .w(px(12.))
                            .h_full()
                            .cursor(gpui::CursorStyle::ResizeUpRightDownLeft)
                            .on_mouse_down(gpui::MouseButton::Left, |_, w, cx| {
                                cx.stop_propagation();
                                begin_top_resize(w, TopResizeEdge::TopRight);
                            }),
                    ),
            );
        }

        root
    }
}
