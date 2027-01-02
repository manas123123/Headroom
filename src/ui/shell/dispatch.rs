use crate::{
    domain::{PopupMode, UpdateState},
    providers::registry,
    state::{Action, SideEffect, reduce},
    ui::shell::HeadroomApp,
};
use gpui::{ClipboardItem, Context, Window};

impl HeadroomApp {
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
            Action::SetAlert5hPct(v)
                if v.clamp(5, 95) == self.state.alert_5h_pct
                    && self.state.alert_target.is_none() =>
            {
                return;
            }
            Action::SetAlertWkPct(v)
                if v.clamp(5, 95) == self.state.alert_wk_pct
                    && self.state.alert_target.is_none() =>
            {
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
                    | Action::SetAlertResetScope(_)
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
        let is_launch_toggle = matches!(action, Action::ToggleLaunchAtSignin);
        let effect = reduce(&mut self.state, action);
        if is_launch_toggle {
            #[cfg(windows)]
            if let Err(err) =
                crate::tray::os_integration::set_launch_at_signin(self.state.launch_at_signin)
            {
                self.state.notice = Some(format!("Could not update startup setting: {err}"));
            }
        }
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
                self.prov_drag.reset_layout_snapshots();
                self.studio_drag.reset_layout_snapshots();
                crate::ui::pages::overview::clear_cache();
                crate::ui::pages::insights::clear_cache();
                crate::ui::components::clear_transient_caches();
                crate::surfaces::popup::clear_transient_caches();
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
                    "{{\n  \"theme\": \"{:?}\",\n  \"skin\": \"{:?}\",\n  \"readout\": \"{:?}\",\n  \"popup_scale\": {},\n  \"hotkey\": \"{}\",\n  \"refresh_sec\": {},\n  \"retention_days\": {},\n  \"record_history\": {},\n  \"debug_log\": {},\n  \"alert_enabled\": {},\n  \"alert_5h_on\": {},\n  \"alert_5h_pct\": {},\n  \"alert_wk_on\": {},\n  \"alert_wk_pct\": {},\n  \"alert_reset\": {},\n  \"alert_reset_scope\": \"{:?}\",\n  \"alert_dnd\": \"{:?}\"\n}}",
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
                    s.alert_reset_scope,
                    s.alert_dnd,
                );
                cx.write_to_clipboard(ClipboardItem::new_string(json));
            }
            SideEffect::StartUpdateCheck => {
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async {
                            #[cfg(windows)]
                            {
                                crate::tray::os_integration::check_latest_github_release(
                                    env!("CARGO_PKG_VERSION"),
                                )
                            }
                            #[cfg(not(windows))]
                            {
                                Ok::<Option<String>, String>(None)
                            }
                        })
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        app.state.update_state = UpdateState::UpToDate;
                        if let Ok(Some(tag)) = result {
                            app.state.notice = Some(format!("Update available: {tag}"));
                        }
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
}
