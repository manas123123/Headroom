use crate::domain::{PopupTheme, ReadoutId, ThemeId};

pub fn popup_theme(id: ThemeId, custom: PopupTheme) -> PopupTheme {
    if id == ThemeId::Custom {
        custom
    } else {
        super::theme_registry::builtin_popup_theme(id)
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

/// Convert 24-bit RGB hex to `(hue 0..360, sat 0..1, val 0..1)`.
pub fn rgb_to_hsv(hex: u32) -> (f32, f32, f32) {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 1e-5 {
        0.0
    } else if (max - r).abs() < 1e-5 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-5 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max <= 1e-5 { 0.0 } else { d / max };
    (h, s, max)
}

/// Convert `(hue 0..360, sat 0..1, val 0..1)` to 24-bit RGB hex.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (rp, gp, bp) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let r = ((rp + m) * 255.0).round() as u32;
    let g = ((gp + m) * 255.0).round() as u32;
    let b = ((bp + m) * 255.0).round() as u32;
    (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hsv_roundtrip() {
        for hex in [
            0xff0000u32,
            0x00ff00,
            0x0000ff,
            0x60cdff,
            0xfb7185,
            0x18181b,
        ] {
            let (h, s, v) = rgb_to_hsv(hex);
            let back = hsv_to_rgb(h, s, v);
            let dr = ((hex >> 16) & 0xff).abs_diff((back >> 16) & 0xff);
            let dg = ((hex >> 8) & 0xff).abs_diff((back >> 8) & 0xff);
            let db = (hex & 0xff).abs_diff(back & 0xff);
            assert!(
                dr <= 1 && dg <= 1 && db <= 1,
                "roundtrip failed for #{hex:06x} -> #{back:06x}"
            );
        }
    }
}
