use crate::domain::ShellPolarity;
use gpui::{BoxShadow, Rgba, point, px, rgba};

#[derive(Clone, Copy, Debug)]
pub struct ShellTokens {
    pub mica: u32,
    pub layer: u32,
    pub card: u32,
    pub card_hover: u32,
    pub card_solid: u32,
    pub stroke: u32,
    pub stroke_strong: u32,
    pub text: u32,
    pub text_2: u32,
    pub text_3: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub accent_soft: u32,
    pub ok: u32,
    pub warn: u32,
    pub err: u32,
    pub danger_bg: u32,
}

impl ShellTokens {
    pub const DARK: Self = Self {
        mica: 0x0707_07ff,
        layer: 0xffff_ff05,
        card: 0x1212_12ff,
        card_hover: 0x1a1a_1aff,
        card_solid: 0x1212_12ff,
        stroke: 0xffff_ff14,
        stroke_strong: 0xffff_ff26,
        text: 0xf4f4_f6ff,
        text_2: 0xa1a1_aaff,
        text_3: 0x7171_7aff,
        accent: 0xf4f4_f6ff,
        accent_text: 0x0909_0bff,
        accent_soft: 0xffff_ff1a,
        ok: 0x4ade_80ff,
        warn: 0xfbbf_24ff,
        err: 0xf871_71ff,
        danger_bg: 0xc42b_1cff,
    };

    pub const LIGHT: Self = Self {
        mica: 0xf3f3_f388,
        layer: 0xffff_ff78,
        card: 0xffff_ffd9,
        card_hover: 0xf7f7_f7eb,
        card_solid: 0xefef_efdd,
        stroke: 0x0000_0014,
        stroke_strong: 0x0000_0026,
        text: 0x1a1a_1aff,
        text_2: 0x0000_00a6,
        text_3: 0x0000_0073,
        accent: 0x0067_c0ff,
        accent_text: 0xffff_ffff,
        accent_soft: 0x0067_c01a,
        ok: 0x0f7b_0fff,
        warn: 0x9d5d_00ff,
        err: 0xc42b_1cff,
        danger_bg: 0xc42b_1cff,
    };

    pub fn for_polarity(p: ShellPolarity) -> Self {
        match p {
            ShellPolarity::Dark => Self::DARK,
            ShellPolarity::Light => Self::LIGHT,
        }
    }

    pub fn is_light(self) -> bool {
        self.mica == Self::LIGHT.mica
    }
}

pub fn card_shadows(t: ShellTokens) -> Vec<BoxShadow> {
    if t.is_light() {
        vec![BoxShadow {
            color: rgb_a(0x0000_00, 0.07).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(5.),
            spread_radius: px(0.),
        }]
    } else {
        vec![
            BoxShadow {
                color: rgb_a(0x0000_00, 0.45).into(),
                offset: point(px(0.), px(4.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
            },
            BoxShadow {
                color: rgb_a(0xffff_ff, 0.04).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(1.),
                spread_radius: px(0.),
            },
        ]
    }
}

pub fn c(hex_rgba: u32) -> Rgba {
    rgba(hex_rgba)
}

pub fn rgb_a(rgb24: u32, alpha: f32) -> Rgba {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    rgba((rgb24 << 8) | a)
}

pub const FONT_UI: &str = "Segoe UI";
#[allow(dead_code)]
pub const FONT_MONO: &str = "Cascadia Mono";
