use crate::{
    design::{readout_tone, rgb_a},
    domain::{ProviderId, ReadoutId},
    providers::registry,
    state::AppState,
    ui::components::{paint_ring_gauge, rgba_from_rgb},
};
use gpui::{AnyElement, FontWeight, PathBuilder, canvas, div, point, prelude::*, px, rgb};

pub fn provider_mark(id: ProviderId, size_px: f32) -> AnyElement {
    let meta = registry::get(id).meta;
    let color = rgb(meta.brand_hex);
    let icon_sz = (size_px * 0.58).max(8.0);
    let icon = canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let pt = |x: f32, y: f32| {
                point(
                    b.origin.x + b.size.width * x,
                    b.origin.y + b.size.height * y,
                )
            };
            let stroke_w = px((icon_sz * 0.11).max(1.0));
            match id.0 {
                // OpenAI Codex: hexagonal rosette
                0 => {
                    let mut pb = PathBuilder::stroke(stroke_w);
                    for i in 0..=6 {
                        let a =
                            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (i as f32 / 6.0);
                        let p = pt(0.5 + 0.36 * a.cos(), 0.5 + 0.36 * a.sin());
                        if i == 0 {
                            pb.move_to(p);
                        } else {
                            pb.line_to(p);
                        }
                    }
                    if let Ok(path) = pb.build() {
                        w.paint_path(path, color);
                    }
                    let mut inner = PathBuilder::stroke(stroke_w);
                    for i in 0..=6 {
                        let a = std::f32::consts::TAU * (i as f32 / 6.0);
                        let p = pt(0.5 + 0.17 * a.cos(), 0.5 + 0.17 * a.sin());
                        if i == 0 {
                            inner.move_to(p);
                        } else {
                            inner.line_to(p);
                        }
                    }
                    if let Ok(path) = inner.build() {
                        w.paint_path(path, color);
                    }
                }
                // Gemini family (Antigravity, Web, AI Studio): 4-point sparkle
                1 | 2 | 3 => {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(0.5, 0.08));
                    pb.line_to(pt(0.62, 0.38));
                    pb.line_to(pt(0.92, 0.5));
                    pb.line_to(pt(0.62, 0.62));
                    pb.line_to(pt(0.5, 0.92));
                    pb.line_to(pt(0.38, 0.62));
                    pb.line_to(pt(0.08, 0.5));
                    pb.line_to(pt(0.38, 0.38));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        w.paint_path(path, color);
                    }
                }
                // Claude Code: 8-ray sunburst
                4 => {
                    for i in 0..8 {
                        let a = std::f32::consts::TAU * (i as f32 / 8.0);
                        let mut ray = PathBuilder::stroke(stroke_w);
                        ray.move_to(pt(0.5 + 0.10 * a.cos(), 0.5 + 0.10 * a.sin()));
                        ray.line_to(pt(0.5 + 0.42 * a.cos(), 0.5 + 0.42 * a.sin()));
                        if let Ok(path) = ray.build() {
                            w.paint_path(path, color);
                        }
                    }
                }
                // Cursor: sharp isometric cube arrow
                5 => {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(0.5, 0.10));
                    pb.line_to(pt(0.86, 0.32));
                    pb.line_to(pt(0.86, 0.70));
                    pb.line_to(pt(0.5, 0.92));
                    pb.line_to(pt(0.14, 0.70));
                    pb.line_to(pt(0.14, 0.32));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        w.paint_path(path, rgb_a(meta.brand_hex, 0.28));
                    }
                    let mut ptr = PathBuilder::fill();
                    ptr.move_to(pt(0.5, 0.16));
                    ptr.line_to(pt(0.82, 0.36));
                    ptr.line_to(pt(0.5, 0.54));
                    ptr.line_to(pt(0.18, 0.36));
                    ptr.close();
                    if let Ok(path) = ptr.build() {
                        w.paint_path(path, color);
                    }
                }
                // GitHub Copilot: stylized visor
                6 => {
                    let mut pb = PathBuilder::stroke(stroke_w);
                    pb.move_to(pt(0.14, 0.60));
                    pb.line_to(pt(0.24, 0.30));
                    pb.line_to(pt(0.76, 0.30));
                    pb.line_to(pt(0.86, 0.60));
                    pb.line_to(pt(0.70, 0.76));
                    pb.line_to(pt(0.30, 0.76));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        w.paint_path(path, color);
                    }
                    for ex in [0.38, 0.62] {
                        let mut eye = PathBuilder::stroke(px((icon_sz * 0.13).max(1.2)));
                        eye.move_to(pt(ex, 0.48));
                        eye.line_to(pt(ex, 0.59));
                        if let Ok(path) = eye.build() {
                            w.paint_path(path, color);
                        }
                    }
                }
                // Windsurf: twin angled waves
                7 => {
                    for off in [0.0_f32, 0.26_f32] {
                        let mut wv = PathBuilder::stroke(stroke_w);
                        wv.move_to(pt(0.14, 0.44 + off));
                        wv.line_to(pt(0.38, 0.24 + off));
                        wv.line_to(pt(0.62, 0.46 + off));
                        wv.line_to(pt(0.86, 0.26 + off));
                        if let Ok(path) = wv.build() {
                            w.paint_path(path, color);
                        }
                    }
                }
                // OpenRouter: branching arrows
                _ => {
                    let mut br = PathBuilder::stroke(stroke_w);
                    br.move_to(pt(0.16, 0.50));
                    br.line_to(pt(0.46, 0.50));
                    br.line_to(pt(0.78, 0.24));
                    if let Ok(path) = br.build() {
                        w.paint_path(path, color);
                    }
                    let mut br2 = PathBuilder::stroke(stroke_w);
                    br2.move_to(pt(0.46, 0.50));
                    br2.line_to(pt(0.78, 0.76));
                    if let Ok(path) = br2.build() {
                        w.paint_path(path, color);
                    }
                }
            }
        },
    )
    .size(px(icon_sz))
    .flex_none();

    div()
        .size(px(size_px))
        .rounded(px((size_px * 0.28).max(3.)))
        .bg(rgb_a(meta.brand_hex, 0.16))
        .border_1()
        .border_color(rgb_a(meta.brand_hex, 0.42))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .child(icon)
        .into_any_element()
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
                    .child(provider_mark(pid, 15.))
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
                            canvas(
                                |_, _, _| (),
                                move |b, _, w, _| {
                                    paint_ring_gauge(w, b, frac, 1.8, track_col, arc_col)
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(provider_mark(pid, 12.))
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
                        .child(provider_mark(pid, 15.))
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
    let mut flat: [Option<u8>; 4] = [None; 4];
    for (i, &pid) in vis.iter().enumerate() {
        flat[i * 2] = state.quota(pid, 0, sample).remaining;
        flat[i * 2 + 1] = state.quota(pid, 1, sample).remaining;
    }

    let mut wrap = div().flex().items_center().gap(px(4.));
    match id {
        ReadoutId::Rings => {
            for val in flat {
                let frac = val.unwrap_or(0) as f32 / 100.0;
                let fill = match val {
                    None => rgba_from_rgb(theme.text, 0.14),
                    Some(v) if v <= state.alert_threshold => rgba_from_rgb(theme.alert, 1.0),
                    Some(_) => rgba_from_rgb(theme.accent, 1.0),
                };
                let trk = rgba_from_rgb(theme.text, 0.14);
                wrap = wrap.child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| paint_ring_gauge(w, b, frac, 2.0, trk, fill),
                    )
                    .size(px(13.)),
                );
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
            let txt = if ids.len() > 1 {
                format!(
                    "{}/{} · {}/{}",
                    fmt(flat[0]),
                    fmt(flat[1]),
                    fmt(flat[2]),
                    fmt(flat[3])
                )
            } else {
                format!("{}/{}", fmt(flat[0]), fmt(flat[1]))
            };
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
            for val in flat {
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
            let mut grid = div().flex().flex_col().gap(px(2.));
            for row in 0..2 {
                let mut r_el = div().flex().gap(px(2.));
                for col in 0..2 {
                    let val = flat[row * 2 + col];
                    let alpha = val.map_or(1.0, |v| (f32::from(v) / 100.0).max(0.28));
                    let col_rgb = match val {
                        None => rgb_a(theme.text, 0.14),
                        Some(v) if v <= state.alert_threshold => rgb_a(theme.alert, alpha),
                        Some(_) => rgb_a(theme.accent, alpha),
                    };
                    r_el = r_el.child(div().size(px(6.)).rounded(px(1.)).bg(col_rgb));
                }
                grid = grid.child(r_el);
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
