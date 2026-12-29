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
        mica: 0x181c_2288,
        layer: 0x2226_2ea8,
        card: 0x2c30_38e0,
        card_hover: 0x353a_44eb,
        card_solid: 0x2226_2ee6,
        stroke: 0xffff_ff1f,
        stroke_strong: 0xffff_ff30,
        text: 0xffff_ffff,
        text_2: 0xffff_ffb8,
        text_3: 0xffff_ff7a,
        accent: 0x60cd_ffff,
        accent_text: 0x041b_26ff,
        accent_soft: 0x60cd_ff24,
        ok: 0x6ccb_5fff,
        warn: 0xfce1_00ff,
        err: 0xff8a_96ff,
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
        vec![
            BoxShadow {
                color: rgb_a(0x0000_00, 0.06).into(),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
            },
            BoxShadow {
                color: rgb_a(0x0000_00, 0.04).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
            },
        ]
    } else {
        vec![
            BoxShadow {
                color: rgb_a(0x0000_00, 0.28).into(),
                offset: point(px(0.), px(2.)),
                blur_radius: px(8.),
                spread_radius: px(0.),
            },
            BoxShadow {
                color: rgb_a(0x0000_00, 0.20).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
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
