use crate::{
    design::{FONT_UI, MS_PAGE_ENTER, MS_POPUP_OPEN, ShellTokens, c, dur_ms, rgb_a},
    domain::{AlertDnd, AppModal, HotPosition, Page, PopupMode, UpdateState},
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
    pub prov_drag: crate::ui::drag_flip::DragFlipController,
    pub studio_drag: crate::ui::drag_flip::DragFlipController,
    pub main_scroll: gpui::ScrollHandle,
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
            prov_drag: crate::ui::drag_flip::DragFlipController::new(),
            studio_drag: crate::ui::drag_flip::DragFlipController::new(),
            main_scroll: gpui::ScrollHandle::new(),
            popup_closing: false,
            toast_closing: None,
            closing: ClosingFlags::default(),
            on_sync_tray: None,
            on_hide_or_quit: None,
            on_desktop_popup: None,
        }
    }

    pub fn sync_tray_now(&self, cx: &mut gpui::App) {
        if let Some(f) = &self.on_sync_tray {
            f(&self.state, cx);
        }
    }

    pub fn dispatch(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        // Deduplicate chart hover and slider no-op updates to guarantee zero redundant paints.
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
            Action::OverviewHoverHmCell(ref opt) if self.state.ins_selected_cell == *opt => {
                return;
            }
            Action::SetPopupScale(s) if s.clamp(75, 125) == self.state.popup_scale => {
                return;
            }
            Action::SetAlertThreshold(v) if v.clamp(5, 95) == self.state.alert_threshold => {
                return;
            }
            Action::SetAlert5hPct(v) if v.clamp(5, 95) == self.state.alert_5h_pct && self.state.alert_target.is_none() => {
                return;
            }
            Action::SetAlertWkPct(v) if v.clamp(5, 95) == self.state.alert_wk_pct && self.state.alert_target.is_none() => {
                return;
            }
            _ => {}
        }
        match &action {
            Action::Navigate(_)
            | Action::SetProviderFilter(_)
            | Action::SetProviderQuery(_)
            | Action::ClearProviderSearch
            | Action::ResetProviderFilters => {
                self.prov_drag.reset_layout_snapshots();
                self.studio_drag.reset_layout_snapshots();
            }
            Action::SetSkin(_)
            | Action::SetPopupScale(_)
            | Action::ResetPopupScale
            | Action::RestoreStudioDefaults => {
                self.studio_drag.reset_layout_snapshots();
            }
            Action::ToggleProvider(id) => {
                self.prov_drag.mark_toggle(id.0);
                self.studio_drag.reset_layout_snapshots();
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
                            .timer(std::time::Duration::from_millis(crate::design::MS_ACCORDION))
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
                    | Action::SetHotPosition(_)
                    | Action::ToggleCustomThemePanel
                    | Action::InsightsSetHmMode(_)
                    | Action::InsightsSetWindow(_)
                    | Action::InsightsSetRange(_)
                    | Action::InsightsToggleCustomize
                    | Action::ToggleProvider(_)
                    | Action::ReorderProvider { .. }
                    | Action::RestoreProviderOrder(_)
                    | Action::SetProviderFilter(_)
                    | Action::ResetProviderFilters
                    | Action::ToggleSourceMenu(_)
                    | Action::ToggleHotCorner
                    | Action::ToggleAlert
                    | Action::ToggleAlertReset
                    | Action::ToggleAlert5h
                    | Action::ToggleAlertWk
                    | Action::ToggleAlertOverride(_)
                    | Action::ToggleAlertOverrideMute(_)
                    | Action::ToggleCredits
                    | Action::ToggleReducedMotion
                    | Action::ToggleHoverOpen
                    | Action::ToggleLaunchAtSignin
                    | Action::ToggleRecordHistory
                    | Action::ToggleDebugLog
                    | Action::SendTestToast
                    | Action::DismissToast
                    | Action::ClosePopup
                    | Action::TestNotch
                    | Action::TogglePopup
                    | Action::TogglePopupMenu
                    | Action::ToggleSidebar
                    | Action::StepPopupPage(_)
                    | Action::SetPopupPage(_)
                    | Action::AskClearHistory
                    | Action::AskResetAllSettings
                    | Action::CancelModal
            ) {
            420
        } else if matches!(
            action,
            Action::SetPopupScale(_)
                | Action::SetAlertThreshold(_)
                | Action::SetAlert5hPct(_)
                | Action::SetAlertWkPct(_)
                | Action::SetCustomColor { .. }
                | Action::OverviewHoverHmCell(_)
                | Action::InsightsHoverBurndownEnter(_)
                | Action::InsightsHoverBurndownLeave(_)
        ) {
            16
        } else {
            80
        };
        let is_drag_reorder = matches!(action, Action::ReorderProvider { .. });
        let effect = reduce(&mut self.state, action);
        match effect {
            SideEffect::SyncTrayState => {
                if !(is_drag_reorder
                    && (self.prov_drag.is_dragging() || self.studio_drag.is_dragging()))
                    && let Some(f) = &self.on_sync_tray
                {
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
            SideEffect::CopySettingsJson => {
                let s = &self.state;
                let json = format!(
                    "{{\n  \"theme\": \"{:?}\",\n  \"skin\": \"{:?}\",\n  \"readout\": \"{:?}\",\n  \"popup_scale\": {},\n  \"hotkey\": \"{}\",\n  \"refresh_sec\": {},\n  \"retention_days\": {},\n  \"record_history\": {},\n  \"debug_log\": {},\n  \"alert_enabled\": {},\n  \"alert_5h_on\": {},\n  \"alert_5h_pct\": {},\n  \"alert_wk_on\": {},\n  \"alert_wk_pct\": {},\n  \"alert_reset\": {},\n  \"alert_dnd\": \"{:?}\"\n}}",
                    s.theme_id,
                    s.skin,
                    s.readout,
                    s.popup_scale,
                    s.hotkey,
                    s.refresh_sec,
                    s.retention_days,
                    s.record_history,
                    s.debug_log,
                    s.alert_enabled,
                    s.alert_5h_on,
                    s.alert_5h_pct,
                    s.alert_wk_on,
                    s.alert_wk_pct,
                    s.alert_reset,
                    s.alert_dnd,
                );
                cx.write_to_clipboard(ClipboardItem::new_string(json));
            }
            SideEffect::StartUpdateCheck => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(850))
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        app.state.update_state = UpdateState::UpToDate;
                        cx.notify();
                    });
                })
                .detach();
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

    fn nav_icon(page: Page, active: bool, t: ShellTokens) -> gpui::Div {
        let col = if active { t.accent } else { t.text_2 };
        let svg_str = match page {
            Page::Overview => format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><rect x="2.2" y="2.2" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="10" y="2.2" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="2.2" y="10" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/><rect x="10" y="10" width="5.8" height="5.8" rx="1.4" stroke="#{hex:06x}" stroke-width="1.45"/></svg>"##,
                hex = col >> 8
            ),
            Page::Insights => format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M2.5 13.5L6.8 9.2L10 12.2L15.5 5.5" stroke="#{hex:06x}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.2 5.5H15.5V8.8" stroke="#{hex:06x}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
                hex = col >> 8
            ),
            Page::Providers => format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M9 2.5L15 5.8L9 9.1L3 5.8L9 2.5Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/><path d="M3 9L9 12.3L15 9M3 12.2L9 15.5L15 12.2" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
                hex = col >> 8
            ),
            Page::Studio => format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="64" height="64" fill="none"><path d="M9 2.4L10.9 6.7L15.6 7.1L12 10.2L13.1 14.8L9 12.3L4.9 14.8L6 10.2L2.4 7.1L7.1 6.7L9 2.4Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/></svg>"##,
                hex = col >> 8
            ),
            Page::Settings => format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="64" height="64" fill="none" stroke="#{hex:06x}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M2 12h3M19 12h3M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12"/><circle cx="12" cy="12" r="7"/></svg>"##,
                hex = col >> 8
            ),
        };
        let bg = if active {
            rgb_a(t.accent >> 8, 0.14)
        } else {
            rgb_a(t.text >> 8, 0.04)
        };
        div()
            .size(px(26.))
            .flex_none()
            .rounded(px(7.))
            .bg(bg)
            .flex()
            .items_center()
            .justify_center()
            .child(crate::ui::components::svg_icon(svg_str, 14.0, 14.0))
    }

    fn nav_item(
        p: Page,
        active: bool,
        collapsed: bool,
        dnd_dot: bool,
        t: ShellTokens,
        on_action: impl Fn(Action, &mut Window, &mut gpui::App) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let mut row = div()
            .id(gpui::ElementId::Name(format!("nav-{}", p.label()).into()))
            .relative()
            .flex()
            .items_center()
            .when(collapsed, |d| d.justify_center().px_0().py(px(6.)))
            .when(!collapsed, |d| d.gap(px(9.)).px(px(8.)).py(px(6.)))
            .rounded(px(9.))
            .text_size(px(12.5))
            .cursor_pointer()
            .when(active, |d| {
                d.bg(rgb_a(t.text >> 8, 0.075))
                    .text_color(c(t.text))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |d| {
                d.text_color(c(t.text_2))
                    .hover(move |s| s.bg(rgb_a(t.text >> 8, 0.045)).text_color(c(t.text)))
            })
            .on_click(move |_, w, cx| on_action(Action::Navigate(p), w, cx))
            .child(Self::nav_icon(p, active, t));
        if !collapsed {
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .child(p.label()),
            );
            if dnd_dot {
                row = row.child(
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(rgb(0xf59e0b))
                        .shadow(vec![gpui::BoxShadow {
                            color: rgb_a(0xf59e0b, 0.65).into(),
                            offset: gpui::point(px(0.), px(0.)),
                            blur_radius: px(6.),
                            spread_radius: px(0.),
                        }])
                        .flex_none(),
                );
            }
        } else if dnd_dot {
            row = row.child(
                div()
                    .absolute()
                    .top(px(5.))
                    .right(px(9.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(rgb(0xf59e0b))
                    .shadow(vec![gpui::BoxShadow {
                        color: rgb_a(0xf59e0b, 0.65).into(),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(6.),
                        spread_radius: px(0.),
                    }]),
            );
        }
        row
    }
}

impl Render for HeadroomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = ShellTokens::for_polarity(self.state.shell);
        let entity = cx.entity();
        let on_action = move |act: Action, w: &mut Window, cx: &mut gpui::App| {
            entity.update(cx, |this, cx| this.dispatch(act, w, cx));
        };

        // Sidebar (slim 204px rail, pinned bottom Settings, no Live card, no logo)
        let collapsed = self.state.sidebar_collapsed;
        let on_sb = on_action.clone();
        let mut nav = div().flex().flex_col().gap(px(3.)).flex_1().px(px(10.));
        for p in [Page::Overview, Page::Insights, Page::Providers, Page::Studio] {
            let active = self.state.page == p;
            let cb = on_action.clone();
            nav = nav.child(Self::nav_item(p, active, collapsed, false, t, cb));
        }
        let dnd_active = self.state.alert_dnd != AlertDnd::Off;
        let nav_foot = div()
            .flex_none()
            .px(px(10.))
            .pt(px(8.))
            .border_t_1()
            .border_color(c(t.stroke))
            .child(Self::nav_item(
                Page::Settings,
                self.state.page == Page::Settings,
                collapsed,
                dnd_active,
                t,
                on_action.clone(),
            ));

        let sidebar_header = if !collapsed {
            div()
                .h(px(40.))
                .flex_none()
                .flex()
                .items_center()
                .when(!window.is_maximized(), |d| d.pt(px(6.)))
                .child({
                    let d = div()
                        .id("drag-sb-brand")
                        .flex_1()
                        .h_full()
                        .pl(px(14.))
                        .pr(px(8.))
                        .window_control_area(gpui::WindowControlArea::Drag)
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(crate::ui::components::svg_icon(
                            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="64" height="64"><rect width="512" height="512" rx="112" fill="#1a1a1a" stroke="#ffffff" stroke-opacity="0.22" stroke-width="20"/><g fill="#ffffff"><circle cx="188" cy="188" r="47"/><circle cx="324" cy="188" r="47"/><circle cx="188" cy="324" r="47"/></g><circle cx="324" cy="324" r="47" fill="#f5f5f5" fill-opacity="0.4"/></svg>"##.to_string(),
                            22.0,
                            22.0,
                        ))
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
                        .child(crate::ui::components::svg_icon(
                            format!(
                                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><rect x="2.5" y="3.5" width="15" height="13" rx="2" stroke="#{hex:06x}" stroke-width="1.5"/><path d="M7.5 3.5V16.5" stroke="#{hex:06x}" stroke-width="1.5"/></svg>"##,
                                hex = t.text_3 >> 8
                            ),
                            15.0,
                            15.0,
                        )),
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
                .when(!window.is_maximized(), |d| d.pt(px(6.)))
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

        let sb_from_w = if collapsed { 204.0 } else { 58.0 };
        let sb_to_w = if collapsed { 58.0 } else { 204.0 };
        let sb_anim = {
            use std::cell::RefCell;
            use std::time::Instant;
            thread_local! {
                static SB_CACHE: RefCell<(bool, Option<Instant>)> = const { RefCell::new((false, None)) };
            }
            let dur = dur_ms(180, self.state.reduced_motion);
            SB_CACHE.with(|c| {
                let mut st = c.borrow_mut();
                if st.0 != collapsed {
                    st.0 = collapsed;
                    if self.state.reduced_motion {
                        st.1 = None;
                        false
                    } else {
                        st.1 = Some(Instant::now());
                        true
                    }
                } else if let Some(t0) = st.1 {
                    if !self.state.reduced_motion && t0.elapsed() < dur {
                        true
                    } else {
                        st.1 = None;
                        false
                    }
                } else {
                    false
                }
            })
        };
        let sidebar_base = div()
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pb(px(12.))
            .child(sidebar_header)
            .child(nav)
            .child(nav_foot);
        let sidebar = if sb_anim {
            sidebar_base
                .with_animation(
                    gpui::ElementId::Name(format!("sb-w-{collapsed}").into()),
                    Animation::new(dur_ms(180, self.state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| el.w(px(sb_from_w + (sb_to_w - sb_from_w) * d)),
                )
                .into_any_element()
        } else {
            sidebar_base.w(px(sb_to_w)).into_any_element()
        };

        // Top bar (clean Win11 caption controls)
        let on_min = on_action.clone();
        let on_max = on_action.clone();
        let on_close = on_action.clone();
        let title_bar = div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1().h_full().when(!window.is_maximized(), |d| d.pt(px(6.))).child({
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

        // Active page body (capped at 1320px centered canvas)
        let sidebar_w = if collapsed { 58. } else { 204. };
        let viewport_w = f32::from(window.viewport_size().width);
        let viewport_h = f32::from(window.viewport_size().height) - 40.;
        let content_width = (viewport_w - sidebar_w - 64.).min(1320.).max(320.);
        let scale_factor = window.scale_factor();
        let center_page = matches!(
            self.state.page,
            Page::Overview | Page::Insights | Page::Studio | Page::Settings
        );
        let page_el = match self.state.page {
            Page::Overview => {
                render_overview(&self.state, t, content_width, scale_factor, &on_action)
            }
            Page::Insights => render_insights(
                &self.state,
                t,
                &self.closing,
                content_width,
                scale_factor,
                &on_action,
            ),
            Page::Providers => {
                let entity_drop = cx.entity();
                let on_drop_commit = move |_: &mut Window, cx: &mut gpui::App| {
                    entity_drop.update(cx, |this, cx| this.sync_tray_now(cx));
                };
                render_providers(
                    &self.state,
                    t,
                    &self.closing,
                    content_width,
                    &self.prov_drag,
                    &self.main_scroll,
                    &on_action,
                    on_drop_commit,
                )
            }
            Page::Studio => {
                let entity_drop = cx.entity();
                let on_drop_commit = move |_: &mut Window, cx: &mut gpui::App| {
                    entity_drop.update(cx, |this, cx| this.sync_tray_now(cx));
                };
                render_studio(
                    &self.state,
                    t,
                    &self.studio_drag,
                    &self.main_scroll,
                    &on_action,
                    on_drop_commit,
                )
            }
            Page::Settings => render_settings(&self.state, t, &self.closing, &on_action),
        };

        let mut inner = div()
            .w_full()
            .max_w(px(1320.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(16.))
            .when(center_page, |d| {
                d.min_h(px((viewport_h - 44.).max(560.))).justify_center()
            });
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
        if center_page {
            // Balance the attached page title so the cards body sits truly centered vertically.
            inner = inner.child(div().h(px(46.)).flex_none());
        }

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
                    .track_scroll(&self.main_scroll)
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(!center_page, |d| d.overflow_y_scroll())
                    .when(center_page, |d| d.overflow_hidden())
                    .px(px(32.))
                    .pt(px(12.))
                    .pb(px(32.))
                    .child(inner),
            );

        let on_key = on_action.clone();
        let prov_drag_key = self.prov_drag.clone();
        let studio_drag_key = self.studio_drag.clone();
        let is_any_card_dragging = (self.state.page == Page::Providers
            && self.prov_drag.is_dragging())
            || (self.state.page == Page::Studio && self.studio_drag.is_dragging());
        let popup_open = self.state.popup_open;
        let src_menu_open = self.state.open_src_menu.is_some();
        let ins_cust_open = self.state.ins_customize_open;
        let modal_open = self.state.active_modal.is_some();
        let rec_hotkey = self.state.recording_hotkey;
        let prov_search = self.state.page == Page::Providers && self.state.prov_search_focused;
        let cur_query = self.state.prov_query.clone();
        let mut root = div()
            .relative()
            .size_full()
            .when(is_any_card_dragging, |d| d.cursor_grabbing())
            .track_focus(&self.focus_handle)
            .on_key_down(move |ev, w, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "escape" {
                    if prov_drag_key.is_dragging() {
                        if let Some(orig) = prov_drag_key.cancel_drag(std::time::Instant::now()) {
                            let restore: Vec<_> =
                                orig.into_iter().map(crate::domain::ProviderId).collect();
                            #[cfg(windows)]
                            crate::tray::mark_drag_active_ms(260);
                            on_key(Action::RestoreProviderOrder(restore), w, cx);
                        }
                    } else if studio_drag_key.is_dragging() {
                        if let Some(orig) = studio_drag_key.cancel_drag(std::time::Instant::now()) {
                            let restore: Vec<_> =
                                orig.into_iter().map(crate::domain::ProviderId).collect();
                            #[cfg(windows)]
                            crate::tray::mark_drag_active_ms(260);
                            on_key(Action::RestoreProviderOrder(restore), w, cx);
                        }
                    } else if rec_hotkey {
                        on_key(Action::CancelRecordHotkey, w, cx);
                    } else if modal_open {
                        on_key(Action::CancelModal, w, cx);
                    } else if popup_open {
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
                if rec_hotkey && !matches!(key, "control" | "shift" | "alt" | "platform") {
                    let mut parts = Vec::new();
                    if ev.keystroke.modifiers.control {
                        parts.push("Ctrl".to_string());
                    }
                    if ev.keystroke.modifiers.alt {
                        parts.push("Alt".to_string());
                    }
                    if ev.keystroke.modifiers.shift {
                        parts.push("Shift".to_string());
                    }
                    let k = if key.len() == 1 {
                        key.to_ascii_uppercase()
                    } else {
                        let mut chars = key.chars();
                        match chars.next() {
                            Some(f) => f.to_ascii_uppercase().to_string() + chars.as_str(),
                            None => key.to_string(),
                        }
                    };
                    parts.push(k);
                    on_key(Action::SetHotkey(parts.join("+")), w, cx);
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
            .child(
                // HTML .mica-bg ambient top glow gradient
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(480.))
                    .bg(gpui::linear_gradient(
                        180.0,
                        gpui::linear_color_stop(
                            rgb_a(if t.is_light() { 0x0067c0 } else { 0xffffff }, if t.is_light() { 0.055 } else { 0.042 }),
                            0.0,
                        ),
                        gpui::linear_color_stop(
                            rgb_a(if t.is_light() { 0x0067c0 } else { 0xffffff }, 0.0),
                            1.0,
                        ),
                    )),
            )
            .child(sidebar)
            .child(content_pane);

        // Floating Providers / Studio drag ghost overlay (root-level non-interactive layer)
        if self.state.page == Page::Providers
            && let Some(ghost) = self
                .prov_drag
                .ghost_render_info(std::time::Instant::now(), window.viewport_size())
        {
            root = root.child(crate::ui::pages::providers::render_provider_drag_ghost(
                &self.state,
                ghost,
                t,
            ));
        } else if self.state.page == Page::Studio
            && let Some(ghost) = self
                .studio_drag
                .ghost_render_info(std::time::Instant::now(), window.viewport_size())
        {
            root = root.child(crate::surfaces::popup::render_popup_card_drag_ghost(
                &self.state,
                ghost,
                crate::ui::pages::studio::studio_stage_scale(&self.state),
            ));
        }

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
                    scale_override: None,
                    theme_override: None,
                    page_override: None,
                    drag: None,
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

        // Centered confirmation modal (Clear history / Reset all settings)
        if let Some(modal) = self.state.active_modal {
            let on_cancel = on_action.clone();
            let on_cancel_bd = on_action.clone();
            let on_confirm = on_action.clone();
            let (title, body, confirm_lbl, confirm_act) = match modal {
                AppModal::ClearHistory => (
                    "Clear usage history?",
                    "This removes all locally recorded quota snapshots and resets your activity heatmap. Connected providers and settings are kept.",
                    "Clear history",
                    Action::ConfirmClearHistory,
                ),
                AppModal::ResetAll => (
                    "Reset all settings?",
                    "This restores all Studio themes, skins, alerts, display rules, and shortcuts to defaults. Connected providers and history are kept.",
                    "Reset all settings",
                    Action::ConfirmResetAllSettings,
                ),
            };
            root = root.child(
                div()
                    .id("modal-backdrop")
                    .absolute()
                    .inset_0()
                    .bg(rgb_a(0x000000, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, w, cx| on_cancel_bd(Action::CancelModal, w, cx))
                    .child(
                        div()
                            .id("modal-card")
                            .w(px(400.))
                            .rounded(px(12.))
                            .bg(c(t.card))
                            .border_1()
                            .border_color(c(t.stroke_strong))
                            .p(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .size(px(30.))
                                            .rounded(px(8.))
                                            .bg(rgb_a(0xef4444, 0.14))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(crate::ui::components::svg_icon(
                                                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="14" height="14" fill="none"><path d="M8 2.4L14 13H2L8 2.4Z" stroke="#f87171" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.4v3M8 11.2h.01" stroke="#f87171" stroke-width="1.4" stroke-linecap="round"/></svg>"##.to_string(),
                                                14.0,
                                                14.0,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child(title),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(c(t.text_2))
                                    .child(body),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap(px(8.))
                                    .pt(px(4.))
                                    .child(
                                        f_btn("modal-cancel", "Cancel", BtnVariant::Default, BtnSize::Sm, t)
                                            .on_click(move |_, w, cx| on_cancel(Action::CancelModal, w, cx)),
                                    )
                                    .child(
                                        f_btn("modal-confirm", confirm_lbl, BtnVariant::Danger, BtnSize::Sm, t)
                                            .on_click(move |_, w, cx| on_confirm(confirm_act.clone(), w, cx)),
                                    ),
                            )
                            .with_animation(
                                gpui::ElementId::Name(format!("modal-in-{modal:?}").into()),
                                Animation::new(dur_ms(200, self.state.reduced_motion))
                                    .with_easing(ease_out_quint()),
                                |el, d| el.opacity(d).mt(px(8. * (1.0 - d))),
                            ),
                    )
                    .with_animation(
                        gpui::ElementId::Name(format!("modal-bd-in-{modal:?}").into()),
                        Animation::new(dur_ms(160, self.state.reduced_motion))
                            .with_easing(ease_out_quint()),
                        |el, d| el.opacity(d),
                    ),
            );
        }

        // Redesigned floating Toast notification (frosted 14px card, bell badge, circular x, 4.5s progress bar)
        let toast_is_closing = self.state.toast.is_none() && self.toast_closing.is_some();
        if let Some(toast) = self.state.toast.as_ref().or(self.toast_closing.as_ref()) {
            let on_dis = on_action.clone();
            let red_bg = rgb_a(0xef4444, 0.14);
            let close_bg = rgb_a(t.text >> 8, 0.06);
            root = root.child(
                div()
                    .absolute()
                    .right(px(20.))
                    .bottom(px(20.))
                    .w(px(336.))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .bg(rgb_a(t.card >> 8, 0.94))
                    .border_1()
                    .border_color(c(t.stroke_strong))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .p(px(13.))
                            .flex()
                            .items_start()
                            .gap(px(11.))
                            .child(
                                div()
                                    .size(px(32.))
                                    .flex_none()
                                    .rounded(px(9.))
                                    .bg(red_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(crate::ui::components::svg_icon(
                                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><path d="M10 3a4.5 4.5 0 0 0-4.5 4.5v2.9L4 12.8v.7h12v-.7l-1.5-2.4V7.5A4.5 4.5 0 0 0 10 3Z" stroke="#f87171" stroke-width="1.5" stroke-linejoin="round"/><path d="M8.3 15.2a1.8 1.8 0 0 0 3.4 0" stroke="#f87171" stroke-width="1.5" stroke-linecap="round"/></svg>"##.to_string(),
                                        16.0,
                                        16.0,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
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
                                div()
                                    .id("toast-close")
                                    .size(px(24.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(close_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.))
                                    .text_color(c(t.text_2))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb_a(t.text >> 8, 0.14)).text_color(c(t.text)))
                                    .on_click(move |_, w, cx| on_dis(Action::DismissToast, w, cx))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .h(px(2.))
                            .w_full()
                            .bg(rgb_a(0xf87171, 0.72)),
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
                            if toast_is_closing { 190 } else { 260 },
                            self.state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if toast_is_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).right(px(20. - 18. * p))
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
