#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaceKind {
    Ahead,
    OnPace,
    Reserve,
}

impl PaceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ahead => "Ahead of pace",
            Self::OnPace => "On pace",
            Self::Reserve => "In reserve",
        }
    }

    #[allow(dead_code)]
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Ahead => "Ahead",
            Self::OnPace => "On pace",
            Self::Reserve => "Reserve",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct QuotaWindow {
    pub remaining: Option<u8>,
    pub reset: Option<&'static str>,
    pub clock: Option<&'static str>,
    pub elapsed: u8,
    pub unused: bool,
}

impl QuotaWindow {
    pub fn used(self) -> Option<u8> {
        self.remaining.map(|r| 100u8.saturating_sub(r))
    }

    pub fn display_value(self, show_used: bool) -> Option<u8> {
        if show_used {
            self.used()
        } else {
            self.remaining
        }
    }

    pub fn pace(self) -> Option<PaceKind> {
        let rem = self.remaining?;
        if self.unused {
            return None;
        }
        let diff = (100i16 - i16::from(rem)) - i16::from(self.elapsed);
        if diff > 10 {
            Some(PaceKind::Ahead)
        } else if diff < -10 {
            Some(PaceKind::Reserve)
        } else {
            Some(PaceKind::OnPace)
        }
    }

    pub fn pace_pct(self) -> u16 {
        let Some(used) = self.used() else {
            return 0;
        };
        if self.unused {
            return 0;
        }
        let elapsed = u16::from(self.elapsed.max(1));
        ((u16::from(used) * 100) + (elapsed / 2)) / elapsed
    }

    pub fn fmt_pct(self, show_used: bool) -> String {
        match self.display_value(show_used) {
            Some(v) => format!("{v}%"),
            None => "—".to_string(),
        }
    }

    pub fn fmt_reset(self, show_clock: bool) -> String {
        if self.unused {
            return "Unused".to_string();
        }
        match if show_clock { self.clock } else { self.reset } {
            Some(s) if show_clock => format!("at {s}"),
            Some(s) => format!("in {s}"),
            None if self.remaining.is_none() => "Unavailable".to_string(),
            None => String::new(),
        }
    }
}
