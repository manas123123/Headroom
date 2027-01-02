pub mod actions;
pub mod reducer;

pub use actions::*;
pub use reducer::*;

use crate::{
    auth::DetectedAccount,
    design::{
        popup_theme,
        skin_registry::skin_id_key,
        theme_registry::theme_id_key,
    },
    domain::{
        AlertDnd, AlertOverride, AlertResetScope, AlertScope, AppModal, ConnectionState,
        HeatmapMode, HotPosition, InsightsCardId, InsightsRange, OnboardingStep, Page, PopupMode,
        PopupTheme, ProviderFilter, ProviderId, ProviderSnapshot, QuotaWindow, ReadoutId, Scenario,
        ShellPolarity, SkinFilter, SkinId, StudioTab, ThemeFilter, ThemeId, UpdateState,
    },
    providers::{ProviderPlugin, registry},
    storage::settings_repo::PersistedSettings,
};

#[derive(Clone, Debug)]
pub struct ToastMessage {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub page: Page,
    pub shell: ShellPolarity,
    pub sidebar_collapsed: bool,
    pub studio_tab: StudioTab,
    pub theme_filter: ThemeFilter,
    pub custom_open: bool,
    pub skin_filter: SkinFilter,
    pub prov_query: String,
    pub prov_search_focused: bool,
    pub prov_filter: ProviderFilter,

    pub show_used: bool,
    pub show_clock: bool,
    pub show_credits: bool,
    pub reduced_motion: bool,

    pub theme_id: ThemeId,
    pub custom_theme: PopupTheme,
    pub custom_slot: CustomColorSlot,
    pub skin: SkinId,
    pub readout: ReadoutId,
    pub popup_scale: u16,

    pub enabled_order: Vec<ProviderId>,
    pub sources: [usize; registry::PROVIDER_COUNT],
    pub connections: [ConnectionState; registry::PROVIDER_COUNT],
    pub live_snapshots: [Option<ProviderSnapshot>; registry::PROVIDER_COUNT],

    pub overview_window: usize,
    pub ins_selected: Option<Vec<ProviderId>>,
    pub ins_window: usize,
    pub ins_range: InsightsRange,
    pub ins_compare_prev: bool,
    pub ins_selected_day: Option<usize>,
    pub ins_selected_win: Option<usize>,
    pub ins_selected_cell: Option<String>,
    pub ins_bd_hover: Option<usize>,
    pub ins_hm_mode: HeatmapMode,
    pub ins_hm_month_offset: i32,
    pub ins_customize_open: bool,
    pub ins_cards: [bool; 6],

    pub tray_only: bool,
    pub hover_open: bool,
    pub hot_enabled: bool,
    pub hot_position: HotPosition,
    pub delay_ms: u32,
    pub second_display: bool,
    pub taskbar_displays: Option<Vec<u8>>,
    pub hot_displays: Option<Vec<u8>>,
    pub launch_at_signin: bool,
    pub hotkey: String,
    pub recording_hotkey: bool,

    pub alert_enabled: bool,
    pub alert_threshold: u8,
    pub alert_scope: AlertScope,
    pub alert_reset: bool,
    pub alert_reset_scope: AlertResetScope,
    pub alert_dnd: AlertDnd,
    pub alert_target: Option<ProviderId>,
    pub alert_5h_on: bool,
    pub alert_5h_pct: u8,
    pub alert_wk_on: bool,
    pub alert_wk_pct: u8,
    pub alert_overrides: [Option<AlertOverride>; registry::PROVIDER_COUNT],

    pub refresh_sec: u32,
    pub retention_days: u32,
    pub record_history: bool,
    pub debug_log: bool,
    pub history_cleared: bool,
    pub confirm_clear: bool,
    pub active_modal: Option<AppModal>,
    pub update_state: UpdateState,

    pub scenario: Scenario,
    pub open_src_menu: Option<ProviderId>,
    pub popup_open: bool,
    pub popup_pinned: bool,
    pub popup_mode: PopupMode,
    pub popup_anchor: HotPosition,
    pub popup_menu: bool,
    pub popup_page: usize,
    pub notice: Option<String>,
    pub toast: Option<ToastMessage>,
    pub running: bool,
    pub onboarding_completed: bool,
    pub onboarding_open: bool,
    pub onboarding_step: OnboardingStep,
    pub onboarding_detected: Vec<DetectedAccount>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            page: Page::Overview,
            shell: ShellPolarity::Dark,
            sidebar_collapsed: false,
            studio_tab: StudioTab::Themes,
            theme_filter: ThemeFilter::All,
            custom_open: false,
            skin_filter: SkinFilter::All,
            prov_query: String::new(),
            prov_search_focused: false,
            prov_filter: ProviderFilter::All,

            show_used: false,
            show_clock: false,
            show_credits: true,
            reduced_motion: crate::design::system_prefers_reduced_motion(),

            theme_id: ThemeId::Mono,
            custom_theme: PopupTheme {
                bg: 0x10141c,
                card: 0x18202c,
                accent: 0x38bdf8,
                text: 0xf1f5f9,
                alert: 0xfb7185,
            },
            custom_slot: CustomColorSlot::Accent,
            skin: SkinId::Inline,
            readout: ReadoutId::Rings,
            popup_scale: 100,

            enabled_order: vec![ProviderId(0)],
            sources: [0; registry::PROVIDER_COUNT],
            connections: [ConnectionState::Ready; registry::PROVIDER_COUNT],
            live_snapshots: [None; registry::PROVIDER_COUNT],

            overview_window: 0,
            ins_selected: None,
            ins_window: 0,
            ins_range: InsightsRange::D7,
            ins_compare_prev: true,
            ins_selected_day: None,
            ins_selected_win: None,
            ins_selected_cell: None,
            ins_bd_hover: None,
            ins_hm_mode: HeatmapMode::Weekly,
            ins_hm_month_offset: 0,
            ins_customize_open: false,
            ins_cards: [true; 6],

            tray_only: false,
            hover_open: true,
            hot_enabled: true,
            hot_position: HotPosition::TopCenter,
            delay_ms: 350,
            second_display: false,
            taskbar_displays: Some(vec![1]),
            hot_displays: Some(vec![1]),
            launch_at_signin: false,
            hotkey: "Ctrl+Shift+H".to_string(),
            recording_hotkey: false,

            alert_enabled: true,
            alert_threshold: 20,
            alert_scope: AlertScope::Both,
            alert_reset: true,
            alert_reset_scope: AlertResetScope::Both,
            alert_dnd: AlertDnd::Off,
            alert_target: None,
            alert_5h_on: true,
            alert_5h_pct: 20,
            alert_wk_on: true,
            alert_wk_pct: 40,
            alert_overrides: [None; registry::PROVIDER_COUNT],

            refresh_sec: 120,
            retention_days: 30,
            record_history: true,
            debug_log: false,
            history_cleared: false,
            confirm_clear: false,
            active_modal: None,
            update_state: UpdateState::Idle,

            scenario: Scenario::CodexOnly,
            open_src_menu: None,
            popup_open: false,
            popup_pinned: false,
            popup_mode: PopupMode::Tray,
            popup_anchor: HotPosition::BottomRight,
            popup_menu: false,
            popup_page: 0,
            notice: None,
            toast: None,
            running: true,
            onboarding_completed: false,
            onboarding_open: false,
            onboarding_step: OnboardingStep::Welcome,
            onboarding_detected: Vec::new(),
        }
    }

    pub fn active_theme(&self) -> PopupTheme {
        popup_theme(self.theme_id, self.custom_theme)
    }

    pub fn active_providers(&self) -> &[ProviderId] {
        &self.enabled_order
    }

    pub fn is_enabled(&self, id: ProviderId) -> bool {
        self.enabled_order.contains(&id)
    }

    pub fn insights_providers(&self) -> Vec<ProviderId> {
        match &self.ins_selected {
            None => self.enabled_order.clone(),
            Some(sel) if sel.is_empty() => self.enabled_order.clone(),
            Some(sel) => {
                let f: Vec<ProviderId> = self
                    .enabled_order
                    .iter()
                    .copied()
                    .filter(|id| sel.contains(id))
                    .collect();
                if f.is_empty() {
                    self.enabled_order.clone()
                } else {
                    f
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn card_enabled(&self, id: InsightsCardId) -> bool {
        self.ins_cards[id.index()]
    }

    #[allow(dead_code)]
    pub fn enabled_cards_count(&self) -> usize {
        self.ins_cards.iter().filter(|&&on| on).count()
    }

    pub fn conn(&self, id: ProviderId) -> ConnectionState {
        self.connections
            .get(id.0)
            .copied()
            .unwrap_or(ConnectionState::Ready)
    }

    pub fn quota(&self, id: ProviderId, window: usize, sample: bool) -> QuotaWindow {
        if !sample
            && let Some(snap) = self.live_snapshots.get(id.0).and_then(|s| *s)
        {
            return snap.windows[window.min(1)];
        }
        let p = registry::get(id);
        let conn = if sample {
            ConnectionState::Ready
        } else {
            self.conn(id)
        };
        p.mock_quota(window, conn, self.scenario, sample)
    }

    pub fn credits(&self, id: ProviderId, sample: bool) -> Option<u32> {
        let p = registry::get(id);
        let conn = if sample {
            ConnectionState::Ready
        } else {
            self.conn(id)
        };
        p.mock_credits(conn, self.scenario, self.show_credits, sample)
    }

    pub fn resets_avail(&self, id: ProviderId, sample: bool) -> Option<u32> {
        let p = registry::get(id);
        let conn = if sample {
            ConnectionState::Ready
        } else {
            self.conn(id)
        };
        p.mock_resets(conn, self.scenario, self.show_credits, sample)
    }

    pub fn source_label(&self, id: ProviderId) -> &'static str {
        let meta = registry::get(id).meta;
        let idx = self.sources.get(id.0).copied().unwrap_or(0);
        meta.sources.get(idx).copied().unwrap_or(meta.sources[0])
    }

    #[allow(dead_code)]
    pub fn refresh_label(&self) -> String {
        if self.refresh_sec >= 60 {
            format!("{}m", self.refresh_sec / 60)
        } else {
            format!("{}s", self.refresh_sec)
        }
    }

    pub fn normalize(&mut self) {
        if let Some(sel) = &mut self.ins_selected {
            sel.retain(|id| self.enabled_order.contains(id));
            if sel.is_empty() || sel.len() == self.enabled_order.len() {
                self.ins_selected = None;
            }
        }
        if let Some(target) = self.alert_target
            && !self.enabled_order.contains(&target)
        {
            self.alert_target = None;
        }
        let total_pages = self.enabled_order.len().div_ceil(4).max(1);
        if self.popup_page >= total_pages {
            self.popup_page = total_pages - 1;
        }
    }

    pub fn series_color(&self, id: ProviderId) -> u32 {
        let idx = self
            .enabled_order
            .iter()
            .position(|&x| x == id)
            .unwrap_or(id.0);
        registry::SERIES_COLORS[idx % registry::SERIES_COLORS.len()]
    }

    pub fn alert_overrides_count(&self) -> usize {
        self.enabled_order
            .iter()
            .filter(|id| self.alert_overrides.get(id.0).and_then(|x| *x).is_some())
            .count()
    }

    pub fn to_persisted_settings(&self) -> PersistedSettings {
        let reset_scope = match self.alert_reset_scope {
            AlertResetScope::FiveHour => "5h",
            AlertResetScope::Weekly => "weekly",
            AlertResetScope::Both => "both",
        };
        PersistedSettings {
            onboarding_completed: self.onboarding_completed,
            theme_id: theme_id_key(self.theme_id).to_string(),
            skin_id: skin_id_key(self.skin).to_string(),
            refresh_sec: self.refresh_sec,
            retention_days: self.retention_days,
            alert_enabled: self.alert_enabled,
            alert_reset: self.alert_reset,
            alert_reset_scope: reset_scope.to_string(),
            enabled_order: self.enabled_order.iter().map(|id| id.0).collect(),
        }
    }

    pub fn apply_persisted_settings(&mut self, p: &PersistedSettings) {
        self.onboarding_completed = p.onboarding_completed;
        self.theme_id = match p.theme_id.as_str() {
            "mono" => ThemeId::Mono,
            "obs" => ThemeId::Obs,
            "spruce" => ThemeId::Spruce,
            "swiss" => ThemeId::Swiss,
            "espresso" => ThemeId::Espresso,
            "nord" => ThemeId::Nord,
            "braun" => ThemeId::Braun,
            "paper" => ThemeId::Paper,
            "sage" => ThemeId::Sage,
            "sky" => ThemeId::Sky,
            "sand" => ThemeId::Sand,
            "blush" => ThemeId::Blush,
            "custom" => ThemeId::Custom,
            _ => self.theme_id,
        };
        self.skin = match p.skin_id.as_str() {
            "inline" => SkinId::Inline,
            "dots" => SkinId::Dots,
            "numerals" => SkinId::Numerals,
            "numerals_compact" => SkinId::NumeralsCompact,
            "grid" => SkinId::Grid,
            "lines" => SkinId::Lines,
            "columns" => SkinId::Columns,
            "hatched" => SkinId::Hatched,
            "balance" => SkinId::Balance,
            "compact_rows" => SkinId::CompactRows,
            "quota_columns" => SkinId::QuotaColumns,
            "provider_columns" => SkinId::ProviderColumns,
            _ => self.skin,
        };
        self.refresh_sec = p.refresh_sec.max(15);
        self.retention_days = p.retention_days;
        self.alert_enabled = p.alert_enabled;
        self.alert_reset = p.alert_reset;
        self.alert_reset_scope = match p.alert_reset_scope.as_str() {
            "5h" => AlertResetScope::FiveHour,
            "weekly" => AlertResetScope::Weekly,
            _ => AlertResetScope::Both,
        };
        let valid_order: Vec<ProviderId> = p
            .enabled_order
            .iter()
            .copied()
            .filter(|&id| id < registry::PROVIDER_COUNT)
            .map(ProviderId)
            .collect();
        if !valid_order.is_empty() {
            self.enabled_order = valid_order;
        }
        self.normalize();
    }
}
