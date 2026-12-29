use crate::{
    domain::{ConnectionState, HotPosition, Page, PopupMode, ProviderFilter, Scenario, SkinId},
    providers::registry,
    state::{Action, AppState, CustomColorSlot, ToastMessage},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideEffect {
    None,
    HideMainWindow,
    QuitApp,
    SyncTrayState,
    CopyInsightsJson,
    ShowDesktopNotch,
    ShowDesktopFloat,
    OpenUrl(String),
}

pub fn reduce(state: &mut AppState, action: Action) -> SideEffect {
    match action {
        Action::Navigate(page) => {
            state.page = page;
            state.notice = None;
            state.confirm_clear = false;
            state.open_src_menu = None;
            state.prov_search_focused = false;
            state.ins_bd_hover = None;
            if page != Page::Insights {
                state.ins_hm_month_offset = 0;
                state.ins_selected_cell = None;
            }
        }
        Action::ToggleSidebar => state.sidebar_collapsed = !state.sidebar_collapsed,
        Action::ToggleShell => {
            state.shell = match state.shell {
                crate::domain::ShellPolarity::Dark => crate::domain::ShellPolarity::Light,
                crate::domain::ShellPolarity::Light => crate::domain::ShellPolarity::Dark,
            };
        }
        Action::Refresh => {
            state.notice = Some("Quotas refreshed (mock).".to_string());
        }
        Action::DismissNotice => state.notice = None,
        Action::DismissToast => state.toast = None,
        Action::SendTestToast => {
            state.toast = Some(ToastMessage {
                title: "Headroom · Low quota".to_string(),
                body: format!("Codex 5h dropped below {}%.", state.alert_threshold),
            });
        }

        // Overview
        Action::SetOverviewWindow(w) => state.overview_window = w.min(1),
        Action::FocusInInsights { provider, window } => {
            state.ins_selected = Some(vec![provider]);
            state.ins_window = window.min(1);
            state.page = Page::Insights;
            state.normalize();
        }

        // Insights
        Action::InsightsSelectAll => state.ins_selected = None,
        Action::InsightsToggleProvider(id) => {
            match &mut state.ins_selected {
                None => state.ins_selected = Some(vec![id]),
                Some(sel) => {
                    if let Some(pos) = sel.iter().position(|x| *x == id) {
                        sel.remove(pos);
                    } else {
                        sel.push(id);
                    }
                    if sel.is_empty() || sel.len() == state.enabled_order.len() {
                        state.ins_selected = None;
                    }
                }
            }
            state.normalize();
        }
        Action::InsightsSetWindow(w) => {
            state.ins_window = w.min(1);
            state.ins_bd_hover = None;
        }
        Action::InsightsSetRange(r) => {
            state.ins_range = r;
            state.ins_bd_hover = None;
        }
        Action::InsightsToggleComparePrev => state.ins_compare_prev = !state.ins_compare_prev,
        Action::InsightsPickDay(d) => {
            state.ins_selected_day = if state.ins_selected_day == Some(d) {
                None
            } else {
                Some(d.min(6))
            };
        }
        Action::InsightsPickOutcome(i) => {
            state.ins_selected_win = if state.ins_selected_win == Some(i) {
                None
            } else {
                Some(i.min(7))
            };
        }
        Action::InsightsPickHmCell(key) => {
            state.ins_selected_cell = if state.ins_selected_cell.as_deref() == Some(key.as_str()) {
                None
            } else {
                Some(key)
            };
        }
        Action::InsightsHoverBurndownEnter(i) => {
            state.ins_bd_hover = Some(i.min(crate::analytics::burndown::HIST_STEPS));
        }
        Action::InsightsHoverBurndownLeave(i) => {
            if state.ins_bd_hover == Some(i) {
                state.ins_bd_hover = None;
            }
        }
        Action::InsightsSetHmMode(mode) => {
            state.ins_hm_mode = mode;
            state.ins_selected_cell = None;
        }
        Action::InsightsStepHmMonth(delta) => {
            state.ins_hm_month_offset = (state.ins_hm_month_offset + delta).clamp(-24, 12);
            state.ins_selected_cell = None;
        }
        Action::InsightsResetHmMonth => {
            state.ins_hm_month_offset = 0;
            state.ins_selected_cell = None;
        }
        Action::InsightsToggleCustomize => state.ins_customize_open = !state.ins_customize_open,
        Action::InsightsToggleCard(card) => {
            let idx = card.index();
            state.ins_cards[idx] = !state.ins_cards[idx];
        }
        Action::InsightsShowAllCards => state.ins_cards = [true; 6],
        Action::InsightsExportJson => {
            let count = state.insights_providers().len();
            state.notice = Some(format!(
                "Copied Insights JSON for {count} provider{} ({} · {}) to clipboard.",
                if count == 1 { "" } else { "s" },
                if state.ins_window == 0 {
                    "5h"
                } else {
                    "Weekly"
                },
                state.ins_range.short_label()
            ));
            return SideEffect::CopyInsightsJson;
        }

        // Providers
        Action::SetProviderFilter(f) => state.prov_filter = f,
        Action::SetProviderQuery(q) => state.prov_query = q,
        Action::SetProviderSearchFocused(v) => state.prov_search_focused = v,
        Action::ClearProviderSearch => state.prov_query.clear(),
        Action::ResetProviderFilters => {
            state.prov_query.clear();
            state.prov_filter = ProviderFilter::All;
        }
        Action::ToggleProvider(id) => {
            if let Some(pos) = state.enabled_order.iter().position(|x| *x == id) {
                state.enabled_order.remove(pos);
            } else {
                state.enabled_order.push(id);
            }
            state.normalize();
            return SideEffect::SyncTrayState;
        }
        Action::MoveProvider { id, delta } => {
            if let Some(i) = state.enabled_order.iter().position(|x| *x == id) {
                let target = i as isize + delta;
                if target >= 0 && (target as usize) < state.enabled_order.len() {
                    state.enabled_order.swap(i, target as usize);
                    return SideEffect::SyncTrayState;
                }
            }
        }
        Action::ReorderProvider { from, to } => {
            if from != to
                && let (Some(i), Some(j)) = (
                    state.enabled_order.iter().position(|x| *x == from),
                    state.enabled_order.iter().position(|x| *x == to),
                )
            {
                let moved = state.enabled_order.remove(i);
                state.enabled_order.insert(j, moved);
                return SideEffect::SyncTrayState;
            }
        }
        Action::ToggleSourceMenu(id) => {
            state.open_src_menu = if state.open_src_menu == Some(id) {
                None
            } else {
                Some(id)
            };
        }
        Action::CloseSourceMenu => state.open_src_menu = None,
        Action::PickSource { id, source_idx } => {
            if id.0 < state.sources.len() {
                state.sources[id.0] = source_idx;
            }
            state.open_src_menu = None;
        }
        Action::ProviderAction(id) => {
            let meta = registry::get(id).meta;
            match state.conn(id) {
                ConnectionState::SignedOut => {
                    state.connections[id.0] = ConnectionState::Ready;
                    state.notice = Some(format!(
                        "Signed in (simulated). Setup guide: https://headroom.app/guides/{}",
                        meta.guide_slug
                    ));
                }
                ConnectionState::Outage => {
                    state.notice = Some(format!("Opened {}", meta.status_url));
                    return SideEffect::OpenUrl(meta.status_url.to_string());
                }
                _ => {
                    let next = if id.0 == 0 && state.scenario == Scenario::RetryFailure {
                        ConnectionState::Error
                    } else {
                        ConnectionState::Ready
                    };
                    state.connections[id.0] = next;
                    state.notice = Some(format!(
                        "{} {}.",
                        meta.short,
                        if next == ConnectionState::Error {
                            "retry failed (simulated)"
                        } else {
                            "reconnected (simulated)"
                        }
                    ));
                }
            }
            return SideEffect::SyncTrayState;
        }
        Action::OpenDashboard(id) => {
            let url = registry::get(id).meta.dashboard_url;
            state.popup_open = false;
            state.popup_menu = false;
            state.notice = Some(format!("Opened {url}"));
            return SideEffect::OpenUrl(url.to_string());
        }
        Action::OpenAuthGuide(id) => {
            let slug = registry::get(id).meta.guide_slug;
            let url = format!("https://headroom.app/guides/{slug}");
            state.notice = Some(format!("Opened auth guide: {url}"));
            return SideEffect::OpenUrl(url);
        }

        // Studio
        Action::SetStudioTab(tab) => state.studio_tab = tab,
        Action::SetSkinFilter(f) => state.skin_filter = f,
        Action::SetTheme(id) => {
            state.theme_id = id;
            return SideEffect::SyncTrayState;
        }
        Action::SetSkin(skin) => {
            state.skin = skin;
            return SideEffect::SyncTrayState;
        }
        Action::SetReadout(r) => {
            state.readout = r;
            return SideEffect::SyncTrayState;
        }
        Action::SetPopupScale(s) => {
            state.popup_scale = s.clamp(75, 125);
            return SideEffect::SyncTrayState;
        }
        Action::ResetPopupScale => {
            state.popup_scale = 100;
            return SideEffect::SyncTrayState;
        }
        Action::ToggleCredits => {
            state.show_credits = !state.show_credits;
            return SideEffect::SyncTrayState;
        }
        Action::ToggleReducedMotion => {
            state.reduced_motion = !state.reduced_motion;
            return SideEffect::SyncTrayState;
        }
        Action::RestoreStudioDefaults => {
            state.theme_id = crate::domain::ThemeId::Obs;
            state.skin = SkinId::Inline;
            state.readout = crate::domain::ReadoutId::Rings;
            state.popup_scale = 100;
            state.show_credits = true;
            state.notice = Some("Restored defaults.".to_string());
            return SideEffect::SyncTrayState;
        }
        Action::SetCustomSlot(slot) => state.custom_slot = slot,
        Action::SetCustomColor { slot, hex } => {
            match slot {
                CustomColorSlot::Bg => state.custom_theme.bg = hex,
                CustomColorSlot::Card => state.custom_theme.card = hex,
                CustomColorSlot::Accent => state.custom_theme.accent = hex,
                CustomColorSlot::Text => state.custom_theme.text = hex,
                CustomColorSlot::Alert => state.custom_theme.alert = hex,
            }
            return SideEffect::SyncTrayState;
        }

        // Settings
        Action::ToggleHotCorner => {
            state.hot_enabled = !state.hot_enabled;
            return SideEffect::SyncTrayState;
        }
        Action::SetHotPosition(pos) => {
            state.hot_position = pos;
            return SideEffect::SyncTrayState;
        }
        Action::SetHotDelay(ms) => {
            state.delay_ms = ms;
            return SideEffect::SyncTrayState;
        }
        Action::SetSecondDisplay(v) => {
            state.second_display = v;
            return SideEffect::SyncTrayState;
        }
        Action::ToggleAlert => state.alert_enabled = !state.alert_enabled,
        Action::SetAlertThreshold(v) => state.alert_threshold = v.clamp(5, 50),
        Action::SetAlertScope(s) => state.alert_scope = s,
        Action::ToggleAlertReset => state.alert_reset = !state.alert_reset,
        Action::SetTrayOnly(v) => {
            state.tray_only = v;
            return SideEffect::SyncTrayState;
        }
        Action::ToggleHoverOpen => {
            state.hover_open = !state.hover_open;
            return SideEffect::SyncTrayState;
        }
        Action::ToggleLaunchAtSignin => state.launch_at_signin = !state.launch_at_signin,
        Action::SetShowUsed(v) => {
            state.show_used = v;
            return SideEffect::SyncTrayState;
        }
        Action::SetShowClock(v) => {
            state.show_clock = v;
            return SideEffect::SyncTrayState;
        }
        Action::SetRefreshSec(s) => state.refresh_sec = s,
        Action::SetRetentionDays(d) => state.retention_days = d,
        Action::ToggleRecordHistory => state.record_history = !state.record_history,
        Action::AskClearHistory => state.confirm_clear = true,
        Action::CancelClearHistory => state.confirm_clear = false,
        Action::ConfirmClearHistory => {
            state.history_cleared = true;
            state.confirm_clear = false;
            state.notice = Some("Sample history cleared.".to_string());
        }

        // Popup & Preview
        Action::TogglePopup => {
            state.popup_mode = PopupMode::Tray;
            state.popup_anchor = if state.tray_only {
                HotPosition::BottomRight
            } else {
                HotPosition::BottomLeft
            };
            state.popup_open = !state.popup_open;
            state.popup_menu = false;
            return SideEffect::ShowDesktopFloat;
        }
        Action::TestNotch => {
            state.popup_mode = PopupMode::Notch;
            state.popup_anchor = state.hot_position;
            state.popup_open = true;
            state.popup_menu = false;
            return SideEffect::ShowDesktopNotch;
        }
        Action::ClosePopup => {
            if !state.popup_pinned {
                state.popup_open = false;
                state.popup_menu = false;
            }
        }
        Action::TogglePopupPin => state.popup_pinned = !state.popup_pinned,
        Action::TogglePopupMenu => state.popup_menu = !state.popup_menu,
        Action::SetPopupPage(p) => {
            let total = state.enabled_order.len().div_ceil(4).max(1);
            state.popup_page = p.min(total - 1);
        }
        Action::StepPopupPage(delta) => {
            let total = state.enabled_order.len().div_ceil(4).max(1) as isize;
            if total > 1 {
                state.popup_page = (state.popup_page as isize + delta).rem_euclid(total) as usize;
            }
        }
        Action::SetScenario(sc) => {
            state.scenario = sc;
            state.connections = [ConnectionState::Ready; registry::PROVIDER_COUNT];
            state.history_cleared = false;
            state.enabled_order = match sc {
                Scenario::Both => vec![crate::domain::ProviderId(0), crate::domain::ProviderId(1)],
                Scenario::Extra => (0..4).map(crate::domain::ProviderId).collect(),
                Scenario::None => Vec::new(),
                _ => vec![crate::domain::ProviderId(0)],
            };
            state.connections[0] = match sc {
                Scenario::SignedOut => ConnectionState::SignedOut,
                Scenario::Checking => ConnectionState::Checking,
                Scenario::Stale => ConnectionState::Stale,
                Scenario::Outage => ConnectionState::Outage,
                Scenario::Error | Scenario::RetryFailure => ConnectionState::Error,
                _ => ConnectionState::Ready,
            };
            state.normalize();
            return SideEffect::SyncTrayState;
        }
        Action::Quit => {
            state.popup_open = false;
            state.popup_menu = false;
            return SideEffect::QuitApp;
        }
        Action::Relaunch => {
            state.running = true;
            state.page = Page::Overview;
            return SideEffect::HideMainWindow;
        }
    }
    SideEffect::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        analytics::{daily_burn::compute_daily_burn, heatmap::compute_monthly_heatmap},
        domain::ProviderId,
    };

    #[test]
    fn toggle_and_reorder_providers() {
        let mut s = AppState::new();
        assert_eq!(s.enabled_order, vec![ProviderId(0)]);
        reduce(&mut s, Action::ToggleProvider(ProviderId(2)));
        reduce(&mut s, Action::ToggleProvider(ProviderId(1)));
        assert_eq!(
            s.enabled_order,
            vec![ProviderId(0), ProviderId(2), ProviderId(1)]
        );
        reduce(
            &mut s,
            Action::ReorderProvider {
                from: ProviderId(1),
                to: ProviderId(0),
            },
        );
        assert_eq!(
            s.enabled_order,
            vec![ProviderId(1), ProviderId(0), ProviderId(2)]
        );
    }

    #[test]
    fn insights_solo_multi_and_prune() {
        let mut s = AppState::new();
        reduce(&mut s, Action::SetScenario(Scenario::Extra));
        reduce(&mut s, Action::InsightsToggleProvider(ProviderId(2)));
        assert_eq!(s.ins_selected, Some(vec![ProviderId(2)]));
        reduce(&mut s, Action::InsightsToggleProvider(ProviderId(0)));
        assert_eq!(s.insights_providers().len(), 2);
        reduce(&mut s, Action::ToggleProvider(ProviderId(2)));
        assert_eq!(s.ins_selected, Some(vec![ProviderId(0)]));
        reduce(&mut s, Action::ToggleProvider(ProviderId(0)));
        assert_eq!(s.ins_selected, None);
    }

    #[test]
    fn daily_burn_exceeds_100_percent() {
        let inputs = vec![
            (ProviderId(0), Some(68), 0x60cdff),
            (ProviderId(1), Some(81), 0x4ade80),
            (ProviderId(2), Some(24), 0xfacc15),
            (ProviderId(3), Some(55), 0xc084fc),
        ];
        let report = compute_daily_burn(&inputs, 0, true);
        assert!(report.max_day > 100);
        assert_eq!(report.days.len(), 7);
    }

    #[test]
    fn monthly_heatmap_has_valid_calendar_days() {
        let hm = compute_monthly_heatmap(&[(ProviderId(0), Some(68))], false);
        assert!((28..=31).contains(&hm.cells.len()));
        assert!(hm.first_dow_mon < 7);
    }

    #[test]
    fn heatmap_month_offset_and_reset_on_navigation() {
        use crate::analytics::heatmap::{compute_monthly_heatmap_for_offset, shift_year_month};
        assert_eq!(shift_year_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_year_month(2026, 12, 1), (2027, 1));

        let mut s = AppState::new();
        reduce(&mut s, Action::Navigate(Page::Insights));
        reduce(&mut s, Action::InsightsStepHmMonth(-3));
        assert_eq!(s.ins_hm_month_offset, -3);
        let past = compute_monthly_heatmap_for_offset(&[(ProviderId(0), Some(68))], false, -3);
        assert!(!past.is_current_month);
        assert!(past.cells.iter().all(|c| !c.is_future && !c.is_today));

        let future = compute_monthly_heatmap_for_offset(&[(ProviderId(0), Some(68))], false, 2);
        assert!(!future.is_current_month);
        assert!(future.cells.iter().all(|c| c.is_future && !c.is_today));

        // Navigating away from Insights automatically resets month offset back to 0.
        reduce(&mut s, Action::Navigate(Page::Overview));
        assert_eq!(s.ins_hm_month_offset, 0);
        assert!(s.ins_selected_cell.is_none());
    }

    #[test]
    fn skins_readouts_and_insights_cards_metadata_are_valid() {
        use crate::domain::{InsightsCardId, ReadoutId, SkinFilter};
        assert_eq!(SkinId::ALL.len(), 12);
        for skin in SkinId::ALL {
            assert!(skin.width() > 0.0);
            assert!(!skin.name().is_empty());
            assert!(!skin.desc().is_empty());
            assert_ne!(skin.category(), SkinFilter::All);
        }

        assert_eq!(ReadoutId::ALL.len(), 9);
        for ro in ReadoutId::ALL {
            assert!(!ro.name().is_empty());
            assert!(!ro.desc().is_empty());
        }

        let mut s = AppState::new();
        assert_eq!(s.enabled_cards_count(), 6);
        for card in InsightsCardId::ALL {
            reduce(&mut s, Action::InsightsToggleCard(card));
            assert!(!s.card_enabled(card));
        }
        assert_eq!(s.enabled_cards_count(), 0);
        reduce(&mut s, Action::InsightsShowAllCards);
        assert_eq!(s.enabled_cards_count(), 6);
    }

    #[test]
    fn custom_theme_colors_apply_when_custom_active() {
        use crate::domain::ThemeId;
        let mut s = AppState::new();
        reduce(&mut s, Action::SetTheme(ThemeId::Custom));
        reduce(
            &mut s,
            Action::SetCustomColor {
                slot: CustomColorSlot::Bg,
                hex: 0x112233,
            },
        );
        reduce(
            &mut s,
            Action::SetCustomColor {
                slot: CustomColorSlot::Accent,
                hex: 0x44ccff,
            },
        );
        reduce(
            &mut s,
            Action::SetCustomColor {
                slot: CustomColorSlot::Alert,
                hex: 0xff5566,
            },
        );
        let t = s.active_theme();
        assert_eq!(t.bg, 0x112233);
        assert_eq!(t.accent, 0x44ccff);
        assert_eq!(t.alert, 0xff5566);
    }

    #[test]
    fn popup_pin_prevents_close_until_unpinned() {
        let mut s = AppState::new();
        reduce(&mut s, Action::TestNotch);
        assert!(s.popup_open);
        assert_eq!(s.popup_mode, PopupMode::Notch);
        reduce(&mut s, Action::TogglePopupPin);
        assert!(s.popup_pinned);
        reduce(&mut s, Action::ClosePopup);
        assert!(s.popup_open);
        reduce(&mut s, Action::TogglePopupPin);
        reduce(&mut s, Action::ClosePopup);
        assert!(!s.popup_open);
        reduce(&mut s, Action::TogglePopup);
        assert!(s.popup_open);
        assert_eq!(s.popup_mode, PopupMode::Tray);
        reduce(&mut s, Action::ClosePopup);
        assert!(!s.popup_open);
    }

    #[test]
    fn external_links_emit_open_url_side_effects() {
        let mut s = AppState::new();
        let dash = reduce(&mut s, Action::OpenDashboard(ProviderId(0)));
        assert!(matches!(dash, SideEffect::OpenUrl(u) if u.starts_with("https://")));

        let guide = reduce(&mut s, Action::OpenAuthGuide(ProviderId(4)));
        assert_eq!(
            guide,
            SideEffect::OpenUrl("https://headroom.app/guides/claude".to_string())
        );

        s.connections[0] = ConnectionState::Outage;
        let status = reduce(&mut s, Action::ProviderAction(ProviderId(0)));
        assert_eq!(
            status,
            SideEffect::OpenUrl("https://status.openai.com".to_string())
        );
    }

    #[test]
    fn zero_and_all_nine_providers_popup_pagination() {
        let mut s = AppState::new();
        // Disable all active providers -> 0 active, popup page clamped to 0.
        let active_copy = s.active_providers().to_vec();
        for id in active_copy {
            reduce(&mut s, Action::ToggleProvider(id));
        }
        assert!(s.active_providers().is_empty());
        reduce(&mut s, Action::SetPopupPage(5));
        assert_eq!(s.popup_page, 0);
        reduce(&mut s, Action::StepPopupPage(1));
        assert_eq!(s.popup_page, 0);

        // Enable all 9 providers -> 3 popup pages (4 + 4 + 1).
        for i in 0..registry::PROVIDER_COUNT {
            reduce(&mut s, Action::ToggleProvider(ProviderId(i)));
        }
        assert_eq!(s.active_providers().len(), registry::PROVIDER_COUNT);
        reduce(&mut s, Action::SetPopupPage(99));
        assert_eq!(s.popup_page, 2);
        reduce(&mut s, Action::StepPopupPage(1));
        assert_eq!(s.popup_page, 0);
        reduce(&mut s, Action::StepPopupPage(-1));
        assert_eq!(s.popup_page, 2);
    }

    #[test]
    fn clamps_slider_and_month_offset_and_bounds_check_source_and_reorder() {
        let mut s = AppState::new();
        reduce(&mut s, Action::SetPopupScale(10));
        assert_eq!(s.popup_scale, 75);
        reduce(&mut s, Action::SetPopupScale(500));
        assert_eq!(s.popup_scale, 125);

        reduce(&mut s, Action::SetAlertThreshold(0));
        assert_eq!(s.alert_threshold, 5);
        reduce(&mut s, Action::SetAlertThreshold(99));
        assert_eq!(s.alert_threshold, 50);

        reduce(&mut s, Action::Navigate(Page::Insights));
        reduce(&mut s, Action::InsightsStepHmMonth(-100));
        assert_eq!(s.ins_hm_month_offset, -24);
        reduce(&mut s, Action::InsightsStepHmMonth(100));
        assert_eq!(s.ins_hm_month_offset, 12);
        reduce(&mut s, Action::Navigate(Page::Settings));
        assert_eq!(s.ins_hm_month_offset, 0);

        // Reorder with identical or missing provider is a safe no-op.
        let before = s.enabled_order.clone();
        assert_eq!(
            reduce(
                &mut s,
                Action::ReorderProvider {
                    from: before[0],
                    to: before[0],
                },
            ),
            SideEffect::None
        );
        assert_eq!(
            reduce(
                &mut s,
                Action::ReorderProvider {
                    from: ProviderId(99),
                    to: before[0],
                },
            ),
            SideEffect::None
        );
        assert_eq!(s.enabled_order, before);

        // Out-of-bounds provider ID in PickSource does not panic.
        reduce(
            &mut s,
            Action::PickSource {
                id: ProviderId(99),
                source_idx: 1,
            },
        );
        assert!(s.open_src_menu.is_none());
    }
}
