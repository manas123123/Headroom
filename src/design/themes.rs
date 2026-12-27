use crate::domain::{PopupTheme, ReadoutId, ThemeId};

pub fn popup_theme(id: ThemeId, custom: PopupTheme) -> PopupTheme {
    match id {
        ThemeId::Mono => PopupTheme {
            bg: 0x111113,
            card: 0x1a1a1f,
            accent: 0xf4f4f6,
            text: 0xf4f4f6,
            alert: 0xef4444,
        },
        ThemeId::Obs => PopupTheme {
            bg: 0x0b0e14,
            card: 0x141923,
            accent: 0x7c9cff,
            text: 0xf3f5f8,
            alert: 0xf87171,
        },
        ThemeId::Spruce => PopupTheme {
            bg: 0x081012,
            card: 0x111e22,
            accent: 0x2dd4bf,
            text: 0xeef7f6,
            alert: 0xfb7185,
        },
        ThemeId::Swiss => PopupTheme {
            bg: 0x0b0b0c,
            card: 0x161619,
            accent: 0xa3e635,
            text: 0xfafafa,
            alert: 0xef4444,
        },
        ThemeId::Espresso => PopupTheme {
            bg: 0x161210,
            card: 0x221c18,
            accent: 0xe09f65,
            text: 0xf5ede6,
            alert: 0xe86b64,
        },
        ThemeId::Nord => PopupTheme {
            bg: 0x1b2029,
            card: 0x242b36,
            accent: 0x88c0d0,
            text: 0xeceff4,
            alert: 0xbf616a,
        },
        ThemeId::Braun => PopupTheme {
            bg: 0xf4f2ec,
            card: 0xe9e5dc,
            accent: 0xe8501e,
            text: 0x181816,
            alert: 0xdc2626,
        },
        ThemeId::Paper => PopupTheme {
            bg: 0xfafafa,
            card: 0xefefef,
            accent: 0x111114,
            text: 0x111114,
            alert: 0xc42b1c,
        },
        ThemeId::Sage => PopupTheme {
            bg: 0xf1f4f1,
            card: 0xe4eae4,
            accent: 0x2d6a4f,
            text: 0x16241d,
            alert: 0xc2410c,
        },
        ThemeId::Sky => PopupTheme {
            bg: 0xf2f5f9,
            card: 0xe4eaf2,
            accent: 0x2563eb,
            text: 0x111827,
            alert: 0xdc2626,
        },
        ThemeId::Sand => PopupTheme {
            bg: 0xf7f3eb,
            card: 0xede6d8,
            accent: 0xb45309,
            text: 0x231c14,
            alert: 0xbe123c,
        },
        ThemeId::Blush => PopupTheme {
            bg: 0xf8f2f4,
            card: 0xeee3e7,
            accent: 0xbe185d,
            text: 0x26161c,
            alert: 0xdc2626,
        },
        ThemeId::Custom => custom,
    }
}

pub fn readout_tone(style: ReadoutId, used_pct: Option<u8>) -> u32 {
    let Some(used) = used_pct else {
        return 0x7b8089;
    };
    match style {
        ReadoutId::Heat => match used {
            0..=35 => 0xfef3c7,
            36..=60 => 0xfacc15,
            61..=80 => 0xfb923c,
            _ => 0xf87171,
        },
        ReadoutId::Traffic => match used {
            0..=35 => 0x4ade80,
            36..=65 => 0xfacc15,
            66..=80 => 0xfb923c,
            _ => 0xf87171,
        },
        ReadoutId::Cool => match used {
            0..=35 => 0x7dd3fc,
            36..=60 => 0x38bdf8,
            61..=80 => 0xc084fc,
            _ => 0xf472b6,
        },
        _ => 0xf0f0f0,
    }
}
