#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Detect,
    Customize,
    Finish,
}

impl OnboardingStep {
    pub const ALL: [Self; 4] = [Self::Welcome, Self::Detect, Self::Customize, Self::Finish];

    pub fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Detect => 1,
            Self::Customize => 2,
            Self::Finish => 3,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::Detect),
            Self::Detect => Some(Self::Customize),
            Self::Customize => Some(Self::Finish),
            Self::Finish => None,
        }
    }

    pub fn prev(self) -> Option<Self> {
        match self {
            Self::Welcome => None,
            Self::Detect => Some(Self::Welcome),
            Self::Customize => Some(Self::Detect),
            Self::Finish => Some(Self::Customize),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Insights,
    Providers,
    Studio,
    Settings,
}

impl Page {
    pub const ALL: [Self; 5] = [
        Self::Overview,
        Self::Insights,
        Self::Providers,
        Self::Studio,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Insights => "Insights",
            Self::Providers => "Providers",
            Self::Studio => "Studio",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioTab {
    Themes,
    Skins,
    Taskbar,
    Layout,
}

impl StudioTab {
    pub const ALL: [Self; 4] = [Self::Themes, Self::Skins, Self::Taskbar, Self::Layout];

    pub fn label(self) -> &'static str {
        match self {
            Self::Themes => "Themes",
            Self::Skins => "Skins",
            Self::Taskbar => "Taskbar",
            Self::Layout => "Layout",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeFilter {
    All,
    Dark,
    Light,
}

impl ThemeFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Dark, Self::Light];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinFilter {
    All,
    Minimal,
    Data,
    Compact,
}

impl SkinFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Minimal, Self::Data, Self::Compact];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Minimal => "Minimal",
            Self::Data => "Data & Charts",
            Self::Compact => "Compact",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFilter {
    All,
    Enabled,
    Available,
    Ide,
    Cli,
    Web,
    Api,
}

impl ProviderFilter {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Enabled,
        Self::Available,
        Self::Ide,
        Self::Cli,
        Self::Web,
        Self::Api,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Enabled => "Enabled",
            Self::Available => "Available",
            Self::Ide => "IDE",
            Self::Cli => "CLI",
            Self::Web => "Web",
            Self::Api => "API",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellPolarity {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinId {
    Inline,
    Dots,
    Numerals,
    NumeralsCompact,
    Grid,
    Lines,
    Columns,
    Hatched,
    Balance,
    CompactRows,
    QuotaColumns,
    ProviderColumns,
}

impl SkinId {
    pub const ALL: [Self; 12] = [
        Self::Inline,
        Self::Dots,
        Self::Numerals,
        Self::NumeralsCompact,
        Self::Grid,
        Self::Lines,
        Self::Columns,
        Self::Hatched,
        Self::Balance,
        Self::CompactRows,
        Self::QuotaColumns,
        Self::ProviderColumns,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Inline => "Classic",
            Self::Dots => "Dot Grid",
            Self::Numerals => "Big Type",
            Self::NumeralsCompact => "Compact Type",
            Self::Grid => "Pixel Grid",
            Self::Lines => "Trend Line",
            Self::Columns => "Trend Bars",
            Self::Hatched => "Hatched Bar",
            Self::Balance => "Marker Rail",
            Self::CompactRows => "Compact Rows",
            Self::QuotaColumns => "Quota Columns",
            Self::ProviderColumns => "Provider Columns",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Inline => "Inline bars & pace tick",
            Self::Dots => "2×10 fractional dots",
            Self::Numerals => "Oversized numerals",
            Self::NumeralsCompact => "Tight numeral card",
            Self::Grid => "4×25 bottom-up matrix",
            Self::Lines => "Inline sparkline",
            Self::Columns => "Mini bar progression",
            Self::Hatched => "Solid vs hatched rest",
            Self::Balance => "Range rail & needle",
            Self::CompactRows => "Dense single-line rows",
            Self::QuotaColumns => "Side-by-side 5h/Weekly",
            Self::ProviderColumns => "Two-column split",
        }
    }

    pub fn category(self) -> SkinFilter {
        match self {
            Self::Inline | Self::Numerals | Self::Hatched | Self::Balance => SkinFilter::Minimal,
            Self::Dots | Self::Grid | Self::Lines | Self::Columns => SkinFilter::Data,
            Self::NumeralsCompact
            | Self::CompactRows
            | Self::QuotaColumns
            | Self::ProviderColumns => SkinFilter::Compact,
        }
    }

    pub fn stacked(self) -> bool {
        matches!(self, Self::Inline | Self::CompactRows | Self::QuotaColumns)
    }

    pub fn width(self) -> f32 {
        match self {
            Self::Inline => 288.,
            Self::NumeralsCompact => 292.,
            _ => 320.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadoutId {
    Rings,
    Numbers,
    Ticks,
    Cells,
    Heat,
    Traffic,
    Cool,
    Plain,
    LogoRings,
}

impl ReadoutId {
    pub const ALL: [Self; 9] = [
        Self::Rings,
        Self::Numbers,
        Self::Ticks,
        Self::Cells,
        Self::Heat,
        Self::Traffic,
        Self::Cool,
        Self::Plain,
        Self::LogoRings,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rings => "Rings",
            Self::Numbers => "Percentages",
            Self::Ticks => "Mini Bars",
            Self::Cells => "Tiles",
            Self::Heat => "Heat",
            Self::Traffic => "Traffic Light",
            Self::Cool => "Cool",
            Self::Plain => "Plain",
            Self::LogoRings => "Logo Rings",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Rings => "Four progress rings",
            Self::Numbers => "Numeric 5h / weekly",
            Self::Ticks => "Paired vertical bars",
            Self::Cells => "2×2 luminance grid",
            Self::Heat => "Logo + warm usage gradient",
            Self::Traffic => "Logo + green / amber / red mono",
            Self::Cool => "Logo + cyan / violet condensed",
            Self::Plain => "Logo + session only, no %",
            Self::LogoRings => "Usage ring around each logo",
        }
    }

    pub fn is_logo_style(self) -> bool {
        matches!(
            self,
            Self::Heat | Self::Traffic | Self::Cool | Self::Plain | Self::LogoRings
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    Mono,
    Obs,
    Spruce,
    Swiss,
    Espresso,
    Nord,
    Braun,
    Paper,
    Sage,
    Sky,
    Sand,
    Blush,
    Custom,
}

impl ThemeId {
    pub const CURATED: [Self; 12] = [
        Self::Mono,
        Self::Obs,
        Self::Spruce,
        Self::Swiss,
        Self::Espresso,
        Self::Nord,
        Self::Braun,
        Self::Paper,
        Self::Sage,
        Self::Sky,
        Self::Sand,
        Self::Blush,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Mono => "Monochrome",
            Self::Obs => "Obsidian",
            Self::Spruce => "Spruce Mint",
            Self::Swiss => "Swiss Lime",
            Self::Espresso => "Espresso",
            Self::Nord => "Nord Frost",
            Self::Braun => "Braun Stone",
            Self::Paper => "Pure Paper",
            Self::Sage => "Sage Mist",
            Self::Sky => "Slate Sky",
            Self::Sand => "Warm Sand",
            Self::Blush => "Rose Chalk",
            Self::Custom => "Custom…",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupTheme {
    pub bg: u32,
    pub card: u32,
    pub accent: u32,
    pub text: u32,
    pub alert: u32,
}

impl PopupTheme {
    pub fn is_light(self) -> bool {
        let r = ((self.bg >> 16) & 0xff) as f32;
        let g = ((self.bg >> 8) & 0xff) as f32;
        let b = (self.bg & 0xff) as f32;
        (0.299 * r + 0.587 * g + 0.114 * b) > 140.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl HotPosition {
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top Left",
            Self::TopCenter => "Top Center",
            Self::TopRight => "Top Right",
            Self::MiddleLeft => "Mid Left",
            Self::MiddleRight => "Mid Right",
            Self::BottomLeft => "Bot Left",
            Self::BottomCenter => "Bot Center",
            Self::BottomRight => "Bot Right",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::TopLeft => "TL",
            Self::TopCenter => "TC",
            Self::TopRight => "TR",
            Self::MiddleLeft => "ML",
            Self::MiddleRight => "MR",
            Self::BottomLeft => "BL",
            Self::BottomCenter => "BC",
            Self::BottomRight => "BR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertScope {
    FiveHour,
    Weekly,
    Both,
}

impl AlertScope {
    pub const ALL: [Self; 3] = [Self::FiveHour, Self::Weekly, Self::Both];

    pub fn label(self) -> &'static str {
        match self {
            Self::FiveHour => "5h",
            Self::Weekly => "Weekly",
            Self::Both => "Both",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertDnd {
    Off,
    H1,
    Tomorrow,
    Indefinite,
}

impl AlertDnd {
    pub const ALL: [Self; 4] = [Self::Off, Self::H1, Self::Tomorrow, Self::Indefinite];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::H1 => "1h",
            Self::Tomorrow => "Tomorrow",
            Self::Indefinite => "Indefinite",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::H1 => "1h",
            Self::Tomorrow => "Until tomorrow",
            Self::Indefinite => "Indefinite",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertResetScope {
    FiveHour,
    Weekly,
    Both,
}

impl AlertResetScope {
    pub const ALL: [Self; 3] = [Self::FiveHour, Self::Weekly, Self::Both];

    pub fn label(self) -> &'static str {
        match self {
            Self::FiveHour => "5h",
            Self::Weekly => "Weekly",
            Self::Both => "Both",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertOverride {
    pub enabled_5h: bool,
    pub pct_5h: u8,
    pub enabled_wk: bool,
    pub pct_wk: u8,
    pub reset_on: bool,
    pub reset_scope: AlertResetScope,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppModal {
    ClearHistory,
    ResetAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsightsRange {
    H24,
    D7,
    D30,
    D90,
    Y1,
    All,
}

impl InsightsRange {
    pub const ALL: [Self; 6] = [
        Self::H24,
        Self::D7,
        Self::D30,
        Self::D90,
        Self::Y1,
        Self::All,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::H24 => "24h",
            Self::D7 => "7d",
            Self::D30 => "30d",
            Self::D90 => "90d",
            Self::Y1 => "1y",
            Self::All => "∞",
        }
    }

    pub fn long_label(self) -> &'static str {
        match self {
            Self::H24 => "Last 24 hours",
            Self::D7 => "Last 7 days",
            Self::D30 => "Last 30 days",
            Self::D90 => "Last 90 days",
            Self::Y1 => "Last year",
            Self::All => "All time",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DisplayInfo {
    pub id: u8,
    pub label: &'static str,
    pub short: &'static str,
}

pub const CONNECTED_DISPLAYS: [DisplayInfo; 3] = [
    DisplayInfo {
        id: 1,
        label: "1 · Primary",
        short: "Primary",
    },
    DisplayInfo {
        id: 2,
        label: "2",
        short: "Display 2",
    },
    DisplayInfo {
        id: 3,
        label: "3",
        short: "Display 3",
    },
];

pub fn format_display_summary(displays: &Option<Vec<u8>>) -> String {
    match displays {
        None => "All displays".to_string(),
        Some(list) if list.is_empty() => "Primary display".to_string(),
        Some(list) if list.len() == CONNECTED_DISPLAYS.len() => "All displays".to_string(),
        Some(list) if list.len() == 1 => {
            if list[0] == 1 {
                "Primary display".to_string()
            } else {
                format!("Display {}", list[0])
            }
        }
        Some(list) => {
            let mut sorted = list.clone();
            sorted.sort_unstable();
            let joined = sorted
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            format!("Displays {joined}")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeatmapMode {
    Weekly,
    Monthly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsightsCardId {
    Burndown,
    Outcomes,
    Daily,
    Heatmap,
    Routing,
    Resets,
}

impl InsightsCardId {
    pub const ALL: [Self; 6] = [
        Self::Burndown,
        Self::Outcomes,
        Self::Daily,
        Self::Heatmap,
        Self::Routing,
        Self::Resets,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Burndown => "Burn-Down & Bursts",
            Self::Outcomes => "Window Outcomes",
            Self::Daily => "Daily Burn & YoY",
            Self::Heatmap => "Activity Heatmap",
            Self::Routing => "Routing Matrix",
            Self::Resets => "Resets & Pace",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Burndown => 0,
            Self::Outcomes => 1,
            Self::Daily => 2,
            Self::Heatmap => 3,
            Self::Routing => 4,
            Self::Resets => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupMode {
    Tray,
    Notch,
}

pub const REFRESH_INTERVALS: [(u32, &str); 7] = [
    (1, "1s"),
    (5, "5s"),
    (10, "10s"),
    (30, "30s"),
    (60, "1m"),
    (120, "2m"),
    (300, "5m"),
];
