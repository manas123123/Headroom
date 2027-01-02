#[allow(dead_code)]
pub mod adapter;
#[allow(dead_code)]
pub mod antigravity;
#[allow(dead_code)]
pub mod claude;
#[allow(dead_code)]
pub mod codex;
#[allow(dead_code)]
pub mod gemini;
pub mod registry;

use crate::domain::{ConnectionState, ProviderId, ProviderMeta, QuotaWindow, Scenario};

pub const LINE_OFFSETS: [u8; 32] = [
    36, 36, 35, 33, 33, 31, 31, 30, 30, 29, 27, 26, 26, 24, 24, 23, 21, 20, 20, 17, 16, 16, 14, 13,
    13, 10, 9, 7, 6, 5, 2, 0,
];
pub const COL_OFFSETS: [u8; 8] = [36, 31, 29, 27, 21, 17, 9, 0];

#[derive(Clone, Copy, Debug)]
pub struct ProviderFixture {
    pub meta: ProviderMeta,
    pub remaining: [u8; 2],
    pub resets: [&'static str; 2],
    pub clock: [&'static str; 2],
    pub elapsed: [u8; 2],
    pub credits: Option<u32>,
    pub resets_avail: Option<u32>,
}

pub trait ProviderPlugin: Send + Sync {
    #[allow(dead_code)]
    fn meta(&self) -> ProviderMeta;
    fn mock_quota(
        &self,
        window: usize,
        conn: ConnectionState,
        scenario: Scenario,
        sample: bool,
    ) -> QuotaWindow;
    fn mock_credits(
        &self,
        conn: ConnectionState,
        scenario: Scenario,
        show_credits: bool,
        sample: bool,
    ) -> Option<u32>;
    fn mock_resets(
        &self,
        conn: ConnectionState,
        scenario: Scenario,
        show_credits: bool,
        sample: bool,
    ) -> Option<u32>;
}

impl ProviderPlugin for ProviderFixture {
    fn meta(&self) -> ProviderMeta {
        self.meta
    }

    fn mock_quota(
        &self,
        window: usize,
        conn: ConnectionState,
        scenario: Scenario,
        sample: bool,
    ) -> QuotaWindow {
        let w = window.min(1);
        if !conn.can_read() || (!sample && self.meta.id.0 == 0 && scenario == Scenario::Unavailable)
        {
            return QuotaWindow {
                remaining: None,
                reset: None,
                clock: None,
                reset_at: None,
                elapsed: self.elapsed[w],
                unused: false,
            };
        }
        let unused = !sample && self.meta.id.0 == 0 && w == 0 && scenario == Scenario::Unused;
        let mut rem = self.remaining[w];
        if !sample && self.meta.id.0 == 0 && w == 0 {
            if scenario == Scenario::Zero {
                rem = 0;
            } else if matches!(scenario, Scenario::Full | Scenario::Unused) {
                rem = 100;
            }
        }
        QuotaWindow {
            remaining: Some(rem),
            reset: if unused { None } else { Some(self.resets[w]) },
            clock: if unused { None } else { Some(self.clock[w]) },
            reset_at: None,
            elapsed: self.elapsed[w],
            unused,
        }
    }

    fn mock_credits(
        &self,
        conn: ConnectionState,
        scenario: Scenario,
        show_credits: bool,
        sample: bool,
    ) -> Option<u32> {
        if !show_credits
            || self
                .mock_quota(0, conn, scenario, sample)
                .remaining
                .is_none()
        {
            return None;
        }
        if !sample && self.meta.id.0 == 0 {
            if scenario == Scenario::NoCredits {
                return None;
            }
            if scenario == Scenario::ZeroCredits {
                return Some(0);
            }
        }
        self.credits
    }

    fn mock_resets(
        &self,
        conn: ConnectionState,
        scenario: Scenario,
        show_credits: bool,
        sample: bool,
    ) -> Option<u32> {
        if !show_credits
            || self
                .mock_quota(0, conn, scenario, sample)
                .remaining
                .is_none()
        {
            return None;
        }
        if !sample && self.meta.id.0 == 0 {
            if scenario == Scenario::NoCredits {
                return None;
            }
            if scenario == Scenario::ZeroCredits {
                return Some(0);
            }
        }
        self.resets_avail
    }
}

#[allow(dead_code)]
pub fn provider_color(id: ProviderId, active: &[ProviderId]) -> u32 {
    const SERIES: [u32; 9] = [
        0x60cdff, 0x4ade80, 0xfacc15, 0xc084fc, 0xfb7185, 0x2dd4bf, 0xfb923c, 0x818cf8, 0xf472b6,
    ];
    let idx = active.iter().position(|p| *p == id).unwrap_or(id.0);
    SERIES[idx % SERIES.len()]
}
