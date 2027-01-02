use crate::{
    design::{readout_tone, rgb_a},
    domain::{ProviderId, ReadoutId},
    state::AppState,
    ui::components::{rgba_from_rgb, ring_gauge_el},
};
use gpui::{AnyElement, FontWeight, Image, ImageFormat, ObjectFit, div, img, prelude::*, px, rgb};
use std::sync::{Arc, OnceLock};

fn provider_logo_image(id: ProviderId, light_bg: bool) -> Arc<Image> {
    macro_rules! cached_logo {
        ($path:literal, $fmt:expr) => {{
            static IMG: OnceLock<Arc<Image>> = OnceLock::new();
            IMG.get_or_init(|| {
                let raw = include_bytes!($path);
                let bytes = if matches!($fmt, ImageFormat::Svg) {
                    let s = String::from_utf8_lossy(raw);
                    crate::ui::components::swap_svg_rb(&s).into_bytes()
                } else {
                    raw.to_vec()
                };
                Arc::new(Image::from_bytes($fmt, bytes))
            })
            .clone()
        }};
    }
    match (id.0, light_bg) {
        (0, true) => cached_logo!("../../../assets/providers/codex-dark.png", ImageFormat::Png),
        (0, false) => cached_logo!("../../../assets/providers/codex.png", ImageFormat::Png),
        (1, _) => cached_logo!(
            "../../../assets/providers/antigravity.png",
            ImageFormat::Png
        ),
        (2, _) => cached_logo!("../../../assets/providers/gemini-web.svg", ImageFormat::Svg),
        (3, _) => cached_logo!("../../../assets/providers/ai-studio.png", ImageFormat::Png),
        (4, _) => cached_logo!("../../../assets/providers/claude.svg", ImageFormat::Svg),
        (5, true) => cached_logo!(
            "../../../assets/providers/cursor-dark.svg",
            ImageFormat::Svg
        ),
        (5, false) => cached_logo!("../../../assets/providers/cursor.svg", ImageFormat::Svg),
        (6, _) => cached_logo!("../../../assets/providers/copilot.svg", ImageFormat::Svg),
        (7, _) => cached_logo!("../../../assets/providers/windsurf.png", ImageFormat::Png),
        _ => cached_logo!("../../../assets/providers/openrouter.svg", ImageFormat::Svg),
    }
}

pub fn provider_mark_for_bg(id: ProviderId, size_px: f32, light_bg: bool) -> AnyElement {
    div()
        .size(px(size_px))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .child(
            img(provider_logo_image(id, light_bg))
                .size(px(size_px))
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

#[allow(dead_code)]
pub fn provider_mark(id: ProviderId, size_px: f32) -> AnyElement {
    provider_mark_for_bg(id, size_px, false)
}

pub fn render_readout(state: &AppState, id: ReadoutId, sample: bool) -> AnyElement {
    let theme = state.active_theme();
    if id.is_logo_style() {
        let logo_ids: Vec<ProviderId> = if sample {
            vec![ProviderId(4), ProviderId(0), ProviderId(5)]
        } else {
            state.active_providers().to_vec()
        };
        let vis = &logo_ids[..logo_ids.len().min(3)];
        let overflow = logo_ids.len().saturating_sub(3);
        if vis.is_empty() {
            return div()
                .text_size(px(10.))
                .text_color(rgb_a(theme.text, 0.55))
                .child("—")
                .into_any_element();
        }
        let sample_pairs = |pid: ProviderId| -> (Option<u8>, Option<u8>) {
            match pid.0 {
                4 => (Some(34), Some(58)),
                0 => (Some(12), Some(91)),
                5 => (Some(82), None),
                _ => (Some(50), Some(60)),
            }
        };
        let mut row_el = div()
            .flex()
            .items_center()
            .gap(px(if id == ReadoutId::LogoRings { 6. } else { 9. }));
        for &pid in vis {
            let (v0, v1) = if sample {
                sample_pairs(pid)
            } else {
                (
                    state.quota(pid, 0, false).display_value(state.show_used),
                    state.quota(pid, 1, false).display_value(state.show_used),
                )
            };
            let (u0, u1) = if sample {
                sample_pairs(pid)
            } else {
                (
                    state.quota(pid, 0, false).used(),
                    state.quota(pid, 1, false).used(),
                )
            };
            let item = match id {
                ReadoutId::Plain => div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(provider_mark_for_bg(pid, 15., theme.is_light()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text))
                            .child(v0.map_or("—".to_string(), |v| v.to_string())),
                    ),
                ReadoutId::LogoRings => {
                    let rem = if sample {
                        sample_pairs(pid).0.map(|u| 100u8.saturating_sub(u))
                    } else {
                        state.quota(pid, 0, false).remaining
                    };
                    let arc_col = match rem {
                        None => rgba_from_rgb(theme.text, 0.16),
                        Some(r) if r <= state.alert_threshold => rgba_from_rgb(theme.alert, 1.0),
                        Some(_) => rgba_from_rgb(theme.accent, 1.0),
                    };
                    let track_col = rgba_from_rgb(theme.text, 0.18);
                    let frac = rem.unwrap_or(0) as f32 / 100.0;
                    div()
                        .relative()
                        .size(px(22.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(ring_gauge_el(frac, 22., 1.8, track_col, arc_col)),
                        )
                        .child(provider_mark_for_bg(pid, 12., theme.is_light()))
                }
                _ => {
                    let c0 = readout_tone(id, u0);
                    let c1 = readout_tone(id, u1);
                    let mut stack = div()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .text_size(px(if v1.is_some() { 9.5 } else { 10.5 }))
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(10.5))
                        .child(
                            div()
                                .text_color(rgb(c0))
                                .child(v0.map_or("—".to_string(), |v| format!("{v}%"))),
                        );
                    if let Some(val1) = v1 {
                        stack = stack.child(div().text_color(rgb(c1)).child(format!("{val1}%")));
                    }
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(provider_mark_for_bg(pid, 15., theme.is_light()))
                        .child(stack)
                }
            };
            row_el = row_el.child(item);
        }
        if overflow > 0 {
            row_el = row_el.child(overflow_pill(overflow, theme.accent, theme.bg));
        }
        return row_el.into_any_element();
    }

    let ids: Vec<ProviderId> = if sample {
        vec![ProviderId(0), ProviderId(1)]
    } else {
        state.active_providers().to_vec()
    };
    let vis = &ids[..ids.len().min(2)];
    let overflow = ids.len().saturating_sub(2);
    if vis.is_empty() {
        return div()
            .text_size(px(10.))
            .text_color(rgb_a(theme.text, 0.55))
            .child("—")
            .into_any_element();
    }
    let pairs: Vec<(Option<u8>, Option<u8>)> = vis
        .iter()
        .map(|&pid| {
            (
                state.quota(pid, 0, sample).remaining,
                state.quota(pid, 1, sample).remaining,
            )
        })
        .collect();
    let slots: Vec<Option<u8>> = pairs.iter().flat_map(|&(a, b)| [a, b]).collect();

    let mut wrap = div().flex().items_center().gap(px(4.));
    match id {
        ReadoutId::Rings => {
            for val in slots {
                let frac = val.unwrap_or(0) as f32 / 100.0;
                let fill = match val {
                    None => rgba_from_rgb(theme.text, 0.14),
                    Some(v) if v <= state.alert_threshold => rgba_from_rgb(theme.alert, 1.0),
                    Some(_) => rgba_from_rgb(theme.accent, 1.0),
                };
                let trk = rgba_from_rgb(theme.text, 0.14);
                wrap = wrap.child(ring_gauge_el(frac, 13., 2.0, trk, fill));
            }
        }
        ReadoutId::Numbers => {
            let fmt = |v: Option<u8>| match v {
                None => "—".to_string(),
                Some(r) => format!(
                    "{}",
                    if state.show_used {
                        100u8.saturating_sub(r)
                    } else {
                        r
                    }
                ),
            };
            let txt = pairs
                .iter()
                .map(|&(a, b)| match b {
                    Some(_) => format!("{}/{}", fmt(a), fmt(b)),
                    None => fmt(a),
                })
                .collect::<Vec<_>>()
                .join(" · ");
            wrap = wrap.child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(theme.text))
                    .child(txt),
            );
        }
        ReadoutId::Ticks => {
            let mut ticks = div().flex().items_end().gap(px(2.)).h(px(13.));
            for val in slots {
                let h = val.map_or(2.0, |v| (f32::from(v) / 100.0 * 13.0).max(2.0));
                let col = match val {
                    Some(v) if v <= state.alert_threshold => theme.alert,
                    _ => theme.accent,
                };
                ticks = ticks.child(div().w(px(3.)).h(px(h)).rounded(px(1.)).bg(rgb(col)));
            }
            wrap = wrap.child(ticks);
        }
        _ => {
            let mut grid = div().flex().gap(px(2.));
            for &(a, b) in &pairs {
                let mut col_el = div().flex().flex_col().gap(px(2.));
                for val in [a, b] {
                    let alpha = val.map_or(1.0, |v| (f32::from(v) / 100.0).max(0.28));
                    let col_rgb = match val {
                        None => rgb_a(theme.text, 0.14),
                        Some(v) if v <= state.alert_threshold => rgb_a(theme.alert, alpha),
                        Some(_) => rgb_a(theme.accent, alpha),
                    };
                    col_el = col_el.child(div().size(px(6.)).rounded(px(1.)).bg(col_rgb));
                }
                grid = grid.child(col_el);
            }
            wrap = wrap.child(grid);
        }
    }

    if overflow > 0 {
        wrap = wrap.child(overflow_pill(overflow, theme.accent, theme.bg));
    }
    wrap.into_any_element()
}

fn overflow_pill(count: usize, bg_rgb: u32, fg_rgb: u32) -> AnyElement {
    div()
        .px(px(4.))
        .rounded_full()
        .bg(rgb(bg_rgb))
        .text_color(rgb(fg_rgb))
        .text_size(px(9.))
        .font_weight(FontWeight::BOLD)
        .child(format!("+{count}"))
        .into_any_element()
}
