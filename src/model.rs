//! In-memory fixtures and interaction state. No OS/provider or storage access.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Desktop,
    Setup,
    History,
    Settings,
    Gallery,
}
impl Page {
    pub const ALL: [Self; 5] = [
        Self::Desktop,
        Self::Setup,
        Self::History,
        Self::Settings,
        Self::Gallery,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Setup => "Provider setup",
            Self::History => "History",
            Self::Settings => "Settings",
            Self::Gallery => "Skin gallery",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Providers,
    Appearance,
    Placement,
    History,
}
impl Tab {
    pub const ALL: [Self; 4] = [
        Self::Providers,
        Self::Appearance,
        Self::Placement,
        Self::History,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Providers => "Providers",
            Self::Appearance => "Appearance",
            Self::Placement => "Placement",
            Self::History => "History & privacy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Inline,
    Dots,
    Numerals,
    NumeralsCompact,
    Hatched,
    Balance,
    Grid,
    Lines,
    Columns,
    CompactRows,
    QuotaColumns,
    ProviderColumns,
}
impl Skin {
    pub const ALL: [Self; 12] = [
        Self::Inline,
        Self::Dots,
        Self::Numerals,
        Self::NumeralsCompact,
        Self::Hatched,
        Self::Balance,
        Self::Grid,
        Self::Lines,
        Self::Columns,
        Self::CompactRows,
        Self::QuotaColumns,
        Self::ProviderColumns,
    ];
    pub const PICKER: [Self; 8] = [
        Self::Inline,
        Self::Dots,
        Self::Numerals,
        Self::Grid,
        Self::Lines,
        Self::Columns,
        Self::Hatched,
        Self::Balance,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Inline => "Inline Countdowns",
            Self::Dots => "Dot Matrices",
            Self::Numerals => "Filled Numerals",
            Self::NumeralsCompact => "Filled Numerals Compact",
            Self::Hatched => "Solid and Hatched",
            Self::Balance => "Balance Rails",
            Self::Grid => "Square Grid",
            Self::Lines => "History Lines",
            Self::Columns => "History Columns",
            Self::CompactRows => "Compact Rows",
            Self::QuotaColumns => "Quota Columns",
            Self::ProviderColumns => "Provider Columns",
        }
    }
    pub fn stacked(self) -> bool {
        matches!(self, Self::Inline | Self::CompactRows | Self::QuotaColumns)
    }
    pub fn width(self) -> f32 {
        match self {
            Self::Inline => 288.,
            Self::NumeralsCompact => 295.2,
            _ => 380.7,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    Rings,
    Numbers,
    Ticks,
    Cells,
}
impl Readout {
    pub const ALL: [Self; 4] = [Self::Rings, Self::Numbers, Self::Ticks, Self::Cells];
    pub fn label(self) -> &'static str {
        match self {
            Self::Rings => "Four Rings",
            Self::Numbers => "Four Numbers",
            Self::Ticks => "Paired Ticks",
            Self::Cells => "Four Cells",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
        }
    }
    pub fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
    pub fn right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Taskbar,
    Tray,
    Hot,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Popup {
    pub source: Source,
    pub hover: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Overflow,
    Trigger(Source),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Ready,
    Missing,
    SignedOut,
    Checking,
    Error,
    Stale,
}
impl Connection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Connected",
            Self::Missing => "CLI installation required",
            Self::SignedOut => "Sign in to see quota",
            Self::Checking => "Checking connection…",
            Self::Error => "Quota check failed",
            Self::Stale => "Last successful reading 12m ago",
        }
    }
    pub fn can_read(self) -> bool {
        matches!(self, Self::Ready | Self::Stale)
    }
    pub fn action(self) -> Option<&'static str> {
        match self {
            Self::Missing => Some("Install CLI"),
            Self::SignedOut => Some("Sign in"),
            Self::Error | Self::Stale => Some("Retry"),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaWindow {
    FiveHours,
    Weekly,
}
impl QuotaWindow {
    pub const ALL: [Self; 2] = [Self::FiveHours, Self::Weekly];
    pub fn label(self) -> &'static str {
        match self {
            Self::FiveHours => "5h limit",
            Self::Weekly => "Weekly",
        }
    }
    pub fn index(self) -> usize {
        match self {
            Self::FiveHours => 0,
            Self::Weekly => 1,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    pub remaining: Option<u8>,
    pub reset: Option<&'static str>,
    pub unused: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: usize,
    pub name: &'static str,
    pub remaining: [u8; 2],
    pub resets: [&'static str; 2],
    pub credits: Option<u8>,
}
pub const PROVIDERS: [Provider; 5] = [
    Provider {
        id: 0,
        name: "Codex",
        remaining: [68, 42],
        resets: ["2h 14m", "3d 6h"],
        credits: Some(2),
    },
    Provider {
        id: 1,
        name: "Gemini",
        remaining: [81, 56],
        resets: ["4h 02m", "5d 2h"],
        credits: None,
    },
    Provider {
        id: 2,
        name: "Sample provider A",
        remaining: [24, 73],
        resets: ["1h 8m", "2d 5h"],
        credits: Some(0),
    },
    Provider {
        id: 3,
        name: "Sample provider B",
        remaining: [37, 87],
        resets: ["3h 12m", "1d 2h"],
        credits: None,
    },
    Provider {
        id: 4,
        name: "Sample provider C",
        remaining: [55, 16],
        resets: ["1h 42m", "6d 4h"],
        credits: None,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Both,
    CodexOnly,
    GeminiOnly,
    None,
    Zero,
    Full,
    Unused,
    Unavailable,
    Missing,
    SignedOut,
    Checking,
    Stale,
    Error,
    RetryFailure,
    NoCredits,
    ZeroCredits,
    New,
    Extra,
}
impl Scenario {
    pub const ALL: [Self; 18] = [
        Self::Both,
        Self::CodexOnly,
        Self::GeminiOnly,
        Self::None,
        Self::Zero,
        Self::Full,
        Self::Unused,
        Self::Unavailable,
        Self::Missing,
        Self::SignedOut,
        Self::Checking,
        Self::Stale,
        Self::Error,
        Self::RetryFailure,
        Self::NoCredits,
        Self::ZeroCredits,
        Self::New,
        Self::Extra,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Both providers · connected",
            Self::CodexOnly => "Codex only",
            Self::GeminiOnly => "Gemini only",
            Self::None => "None enabled",
            Self::Zero => "0% left",
            Self::Full => "100% left (active)",
            Self::Unused => "Unused 5h (no countdown)",
            Self::Unavailable => "Quota unavailable",
            Self::Missing => "CLI missing",
            Self::SignedOut => "Signed out",
            Self::Checking => "Checking connection",
            Self::Stale => "Stale cached data",
            Self::Error => "Error, retry succeeds",
            Self::RetryFailure => "Error, retry fails",
            Self::NoCredits => "Reset credits omitted",
            Self::ZeroCredits => "Zero reset credits",
            Self::New => "No history",
            Self::Extra => "Extra mock providers (+N)",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Current,
    Week,
    Month,
}
impl Range {
    pub const ALL: [Self; 3] = [Self::Current, Self::Week, Self::Month];
    pub fn label(self) -> &'static str {
        match self {
            Self::Current => "Current window",
            Self::Week => "7 days",
            Self::Month => "30 days",
        }
    }
    pub fn start(self) -> &'static str {
        match self {
            Self::Current => "Window start",
            Self::Week => "7 days ago",
            Self::Month => "30 days ago",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Reading(u8),
    Gap,
    Reset,
}
pub const LINE_OFFSETS: [u8; 32] = [
    36, 36, 35, 33, 33, 31, 31, 30, 30, 29, 27, 26, 26, 24, 24, 23, 21, 20, 20, 17, 16, 16, 14, 13,
    13, 10, 9, 7, 6, 5, 2, 0,
];
pub const COLUMN_OFFSETS: [u8; 8] = [36, 31, 29, 27, 21, 17, 9, 0];
pub fn history(range: Range, remaining: u8) -> Vec<Observation> {
    let offsets: [i8; 16] = match range {
        Range::Current => [31, 31, 29, 28, 26, 26, 23, 20, -1, 17, 15, 14, 11, 7, 3, 0],
        Range::Week => [29, 28, 24, 26, 23, -1, 20, -2, 32, 19, 16, 28, 24, 15, 6, 0],
        Range::Month => [22, 31, 16, -1, 28, -2, 30, 20, 24, 19, 29, -2, 25, 15, 8, 0],
    };
    offsets
        .into_iter()
        .map(|v| match v {
            -1 => Observation::Gap,
            -2 => Observation::Reset,
            n => Observation::Reading(remaining.saturating_add(n as u8).min(100)),
        })
        .collect()
}
/// Top-to-bottom display row, left-to-right column; fill columns bottom-up.
pub fn grid_filled(remaining: u8, row: usize, column: usize) -> bool {
    column * 4 + (3 - row) < remaining as usize
}
pub fn dot_fraction(remaining: u8, index: usize) -> f32 {
    (remaining as f32 / 5. - index as f32).clamp(0., 1.)
}

#[derive(Clone, Debug)]
pub struct State {
    pub page: Page,
    pub tab: Tab,
    pub skin: Skin,
    pub readout: Readout,
    pub tray_only: bool,
    pub hover_open: bool,
    pub hot: bool,
    pub corner: Corner,
    pub delay_ms: u64,
    pub second_display: bool,
    pub launch: bool,
    pub reduced_motion: bool,
    pub refresh_minutes: u8,
    pub retention_days: u8,
    pub record_history: bool,
    pub history_cleared: bool,
    pub confirm_clear: bool,
    pub enabled: [bool; 2],
    pub order: [usize; 2],
    pub connections: [Connection; 2],
    pub scenario: Scenario,
    pub provider: usize,
    pub window: QuotaWindow,
    pub range: Range,
    pub popup: Option<Popup>,
    pub menu: Option<Menu>,
    pub setup_provider: Option<usize>,
    pub running: bool,
    pub scenario_picker: bool,
    pub notice: Option<String>,
    pub revision: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            page: Page::Desktop,
            tab: Tab::Providers,
            skin: Skin::Inline,
            readout: Readout::Rings,
            tray_only: false,
            hover_open: false,
            hot: false,
            corner: Corner::TopLeft,
            delay_ms: 350,
            second_display: false,
            launch: false,
            reduced_motion: false,
            refresh_minutes: 2,
            retention_days: 30,
            record_history: true,
            history_cleared: false,
            confirm_clear: false,
            enabled: [true; 2],
            order: [0, 1],
            connections: [Connection::Ready; 2],
            scenario: Scenario::Both,
            provider: 0,
            window: QuotaWindow::FiveHours,
            range: Range::Current,
            popup: Some(Popup {
                source: Source::Taskbar,
                hover: false,
            }),
            menu: None,
            setup_provider: None,
            running: true,
            scenario_picker: false,
            notice: None,
            revision: 0,
        }
    }
}
impl State {
    pub fn providers(&self) -> Vec<usize> {
        let mut result: Vec<_> = self
            .order
            .into_iter()
            .filter(|&id| self.enabled[id])
            .collect();
        if self.scenario == Scenario::Extra {
            result.extend([2, 3, 4]);
        }
        result
    }
    pub fn connection(&self, id: usize) -> Connection {
        self.connections
            .get(id)
            .copied()
            .unwrap_or(Connection::Ready)
    }
    pub fn quota(&self, id: usize, window: QuotaWindow) -> Quota {
        let p = PROVIDERS[id];
        let i = window.index();
        if !self.connection(id).can_read() || (id == 0 && self.scenario == Scenario::Unavailable) {
            return Quota {
                remaining: None,
                reset: None,
                unused: false,
            };
        }
        let unused = id == 0 && i == 0 && self.scenario == Scenario::Unused;
        let remaining = if id == 0 && i == 0 {
            match self.scenario {
                Scenario::Zero => 0,
                Scenario::Full | Scenario::Unused => 100,
                _ => p.remaining[i],
            }
        } else {
            p.remaining[i]
        };
        Quota {
            remaining: Some(remaining),
            reset: if unused { None } else { Some(p.resets[i]) },
            unused,
        }
    }
    pub fn credits(&self, id: usize) -> Option<u8> {
        if !self.connection(id).can_read()
            || self.quota(id, QuotaWindow::FiveHours).remaining.is_none()
        {
            return None;
        }
        if id == 0 {
            match self.scenario {
                Scenario::NoCredits => return None,
                Scenario::ZeroCredits => return Some(0),
                _ => {}
            }
        }
        PROVIDERS[id].credits
    }
    pub fn normalize_selection(&mut self) {
        let providers = self.providers();
        if !providers.contains(&self.provider) {
            self.provider = providers.first().copied().unwrap_or(0);
        }
        if self
            .setup_provider
            .is_some_and(|id| id > 1 || !self.enabled[id])
        {
            self.setup_provider = None;
        }
        if self.popup.is_some_and(|p| p.source == Source::Taskbar)
            && (self.tray_only || providers.is_empty())
        {
            self.popup = Some(Popup {
                source: Source::Tray,
                hover: false,
            });
        }
    }
    pub fn set_scenario(&mut self, scenario: Scenario) {
        self.scenario = scenario;
        self.connections = [Connection::Ready; 2];
        self.history_cleared = false;
        self.setup_provider = None;
        self.enabled = match scenario {
            Scenario::CodexOnly => [true, false],
            Scenario::GeminiOnly => [false, true],
            Scenario::None => [false, false],
            _ => [true, true],
        };
        self.connections[0] = match scenario {
            Scenario::Missing => Connection::Missing,
            Scenario::SignedOut => Connection::SignedOut,
            Scenario::Checking => Connection::Checking,
            Scenario::Stale => Connection::Stale,
            Scenario::Error | Scenario::RetryFailure => Connection::Error,
            _ => Connection::Ready,
        };
        self.scenario_picker = false;
        self.notice = None;
        self.normalize_selection();
        self.revision += 1;
    }
    pub fn open_page(&mut self, page: Page) {
        self.page = page;
        self.popup = None;
        self.menu = None;
        self.scenario_picker = false;
        self.confirm_clear = false;
        self.notice = None;
        self.revision += 1;
    }
    pub fn show_history(&mut self, id: usize, window: QuotaWindow) {
        self.provider = id;
        self.window = window;
        self.range = Range::Current;
        self.open_page(Page::History);
        self.normalize_selection();
    }
    pub fn toggle_provider(&mut self, id: usize) {
        if id < 2 {
            self.enabled[id] = !self.enabled[id];
            self.normalize_selection();
            self.revision += 1;
        }
    }
    pub fn move_provider(&mut self, id: usize, up: bool) {
        if self.enabled == [true, true]
            && ((up && self.order[1] == id) || (!up && self.order[0] == id))
        {
            self.order.swap(0, 1);
            self.revision += 1;
        }
    }
    pub fn history_empty(&self) -> bool {
        self.history_cleared
            || self.scenario == Scenario::New
            || self.quota(self.provider, self.window).remaining.is_none()
            || self.quota(self.provider, self.window).unused
    }
    pub fn anchor(&self, source: Source) -> Corner {
        match source {
            Source::Taskbar => Corner::BottomLeft,
            Source::Tray => Corner::BottomRight,
            Source::Hot => self.corner,
        }
    }
    pub fn panel_open(&mut self, source: Source, hover: bool) {
        self.popup = Some(Popup { source, hover });
        self.menu = None;
        self.revision += 1;
    }
    pub fn can_hover_open(&self, source: Source) -> bool {
        self.menu.is_none()
            && self.popup.is_none_or(|popup| {
                popup.source != source && (source == Source::Hot || popup.hover)
            })
            && if source == Source::Hot {
                self.hot
            } else {
                self.hover_open
            }
    }
    pub fn toggle_hot(&mut self) {
        self.hot = !self.hot;
        if !self.hot && self.popup.is_some_and(|p| p.source == Source::Hot) {
            self.popup = None;
        }
    }
    pub fn clear_history(&mut self) {
        self.history_cleared = true;
        self.confirm_clear = false;
        self.notice = Some("Sample history cleared. No files or accounts were changed.".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_respects_the_current_popup_and_open_menu() {
        let mut s = State {
            hover_open: true,
            hot: true,
            ..State::default()
        };
        assert!(!s.can_hover_open(Source::Tray));
        assert!(s.can_hover_open(Source::Hot));
        s.panel_open(Source::Hot, true);
        assert!(s.can_hover_open(Source::Tray));
        assert!(!s.can_hover_open(Source::Hot));
        s.menu = Some(Menu::Overflow);
        assert!(!s.can_hover_open(Source::Tray));
    }
    #[test]
    fn default_and_provider_filtering() {
        let mut s = State::default();
        assert_eq!(s.skin, Skin::Inline);
        assert_eq!(s.readout, Readout::Rings);
        assert!(!s.hot);
        assert_eq!(s.providers(), vec![0, 1]);
        s.move_provider(1, true);
        assert_eq!(s.providers(), vec![1, 0]);
        s.toggle_provider(0);
        assert_eq!(s.providers(), vec![1]);
        s.toggle_provider(1);
        assert!(s.providers().is_empty());
        assert_eq!(s.popup.unwrap().source, Source::Tray);
    }
    #[test]
    fn zero_missing_full_unused_and_credits() {
        let mut s = State::default();
        let w = QuotaWindow::FiveHours;
        s.set_scenario(Scenario::Zero);
        assert_eq!(s.quota(0, w).remaining, Some(0));
        assert!(s.quota(0, w).reset.is_some());
        s.set_scenario(Scenario::Unavailable);
        assert_eq!(s.quota(0, w).remaining, None);
        s.set_scenario(Scenario::Full);
        assert_eq!(s.quota(0, w).remaining, Some(100));
        assert!(s.quota(0, w).reset.is_some());
        s.set_scenario(Scenario::Unused);
        assert_eq!(s.quota(0, w).remaining, Some(100));
        assert_eq!(s.quota(0, w).reset, None);
        s.set_scenario(Scenario::ZeroCredits);
        assert_eq!(s.credits(0), Some(0));
        assert_eq!(s.credits(1), None);
        s.set_scenario(Scenario::NoCredits);
        assert_eq!(s.credits(0), None);
    }
    #[test]
    fn grid_order() {
        for n in 0..=100 {
            assert_eq!(
                (0..25)
                    .flat_map(|c| (0..4).map(move |r| (r, c)))
                    .filter(|&(r, c)| grid_filled(n, r, c))
                    .count(),
                n as usize
            );
        }
        assert!(grid_filled(1, 3, 0));
        assert!(!grid_filled(1, 2, 0));
        assert!(grid_filled(5, 3, 1));
    }
    #[test]
    fn history_fixture_gaps() {
        let h = history(Range::Week, 68);
        assert!(h.contains(&Observation::Gap));
        assert!(h.contains(&Observation::Reset));
        assert_eq!(h.last(), Some(&Observation::Reading(68)));
        let mut s = State::default();
        s.clear_history();
        assert!(s.history_empty());
    }
    #[test]
    fn mock_overflow_and_routing() {
        let mut s = State::default();
        s.set_scenario(Scenario::Extra);
        assert_eq!(s.providers().len(), 5);
        s.show_history(1, QuotaWindow::Weekly);
        assert_eq!(s.provider, 1);
        assert_eq!(s.window, QuotaWindow::Weekly);
    }
}
