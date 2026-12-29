use crate::domain::{
    AlertScope, HeatmapMode, HotPosition, InsightsCardId, InsightsRange, Page, ProviderFilter,
    ProviderId, ReadoutId, Scenario, SkinFilter, SkinId, StudioTab, ThemeId,
};

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Action {
    Navigate(Page),
    ToggleSidebar,
    ToggleShell,
    Refresh,
    DismissNotice,
    DismissToast,
    SendTestToast,

    // Overview
    SetOverviewWindow(usize),
    FocusInInsights { provider: ProviderId, window: usize },

    // Insights
    InsightsSelectAll,
    InsightsToggleProvider(ProviderId),
    InsightsSetWindow(usize),
    InsightsSetRange(InsightsRange),
    InsightsToggleComparePrev,
    InsightsPickDay(usize),
    InsightsPickOutcome(usize),
    InsightsPickHmCell(String),
    InsightsHoverBurndownEnter(usize),
    InsightsHoverBurndownLeave(usize),
    InsightsSetHmMode(HeatmapMode),
    InsightsStepHmMonth(i32),
    InsightsResetHmMonth,
    InsightsToggleCustomize,
    InsightsToggleCard(InsightsCardId),
    InsightsShowAllCards,
    InsightsExportJson,

    // Providers
    SetProviderFilter(ProviderFilter),
    SetProviderQuery(String),
    SetProviderSearchFocused(bool),
    ClearProviderSearch,
    ResetProviderFilters,
    ToggleProvider(ProviderId),
    MoveProvider { id: ProviderId, delta: isize },
    ReorderProvider { from: ProviderId, to: ProviderId },
    ToggleSourceMenu(ProviderId),
    CloseSourceMenu,
    PickSource { id: ProviderId, source_idx: usize },
    ProviderAction(ProviderId),
    OpenDashboard(ProviderId),
    OpenAuthGuide(ProviderId),

    // Studio
    SetStudioTab(StudioTab),
    SetSkinFilter(SkinFilter),
    SetTheme(ThemeId),
    SetSkin(SkinId),
    SetReadout(ReadoutId),
    SetPopupScale(u16),
    ResetPopupScale,
    ToggleCredits,
    ToggleReducedMotion,
    RestoreStudioDefaults,
    SetCustomSlot(CustomColorSlot),
    SetCustomColor { slot: CustomColorSlot, hex: u32 },

    // Settings
    ToggleHotCorner,
    SetHotPosition(HotPosition),
    SetHotDelay(u32),
    SetSecondDisplay(bool),
    ToggleAlert,
    SetAlertThreshold(u8),
    SetAlertScope(AlertScope),
    ToggleAlertReset,
    SetTrayOnly(bool),
    ToggleHoverOpen,
    ToggleLaunchAtSignin,
    SetShowUsed(bool),
    SetShowClock(bool),
    SetRefreshSec(u32),
    SetRetentionDays(u32),
    ToggleRecordHistory,
    AskClearHistory,
    CancelClearHistory,
    ConfirmClearHistory,

    // Popup & Preview
    TogglePopup,
    TestNotch,
    ClosePopup,
    TogglePopupPin,
    TogglePopupMenu,
    SetPopupPage(usize),
    StepPopupPage(isize),
    SetScenario(Scenario),
    Quit,
    Relaunch,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomColorSlot {
    Bg,
    Card,
    Accent,
    Text,
    Alert,
}
