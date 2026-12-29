use crate::{
    analytics::{dot_fraction, grid_filled},
    design::rgb_a,
    domain::{PopupTheme, QuotaWindow, SkinId},
    providers::{COL_OFFSETS, LINE_OFFSETS},
    ui::components::{paint_polyline, rgba_from_rgb},
};
use gpui::{
    AnyElement, Bounds, FontWeight, PathBuilder, canvas, div, fill, pattern_slash, point,
    prelude::*, px, relative, rgb, size,
};

pub fn render_skin_vis(
    skin: SkinId,
    q: QuotaWindow,
    theme: PopupTheme,
    show_used: bool,
    alert_threshold: u8,
    scale: f32,
) -> AnyElement {
    let s = |v: f32| px(v * scale);
    let Some(rem) = q.remaining else {
        return div()
            .w_full()
            .h(s(5.))
            .rounded_full()
            .bg(rgb_a(theme.text, 0.14))
            .into_any_element();
    };
    let val = if show_used {
        100u8.saturating_sub(rem)
    } else {
        rem
    };
    let bar_rgb = if rem <= alert_threshold {
        theme.alert
    } else {
        theme.accent
    };

    match skin {
        SkinId::Dots => {
            let track_col = rgb_a(theme.text, 0.15);
            let fill_col = rgb(bar_rgb);
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let bw = f32::from(b.size.width);
                    let bh = f32::from(b.size.height);
                    let gap = 3.2 * scale;
                    let diam = ((bw - gap * 9.0) / 10.0).min((bh - gap) / 2.0).max(2.0);
                    let r = diam * 0.5;
                    let total_w = diam * 10.0 + gap * 9.0;
                    let total_h = diam * 2.0 + gap;
                    let ox = f32::from(b.origin.x) + (bw - total_w) * 0.5;
                    let oy = f32::from(b.origin.y) + (bh - total_h) * 0.5;
                    for row in 0..2 {
                        for col in 0..10 {
                            let idx = row * 10 + col;
                            let frac = dot_fraction(val, idx);
                            let cx = ox + col as f32 * (diam + gap) + r;
                            let cy = oy + row as f32 * (diam + gap) + r;
                            // Empty circular dot track
                            w.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(px(cx - r), px(cy - r)),
                                        size(px(diam), px(diam)),
                                    ),
                                    track_col,
                                )
                                .corner_radii(px(r)),
                            );
                            if frac >= 0.999 {
                                w.paint_quad(
                                    fill(
                                        Bounds::new(
                                            point(px(cx - r), px(cy - r)),
                                            size(px(diam), px(diam)),
                                        ),
                                        fill_col,
                                    )
                                    .corner_radii(px(r)),
                                );
                            } else if frac > 0.001 {
                                // Exact circular chord clip from left edge to x_cut
                                let x_rel = (2.0 * frac - 1.0).clamp(-1.0, 1.0);
                                let half_angle = x_rel.acos(); // 0 at right, PI at left
                                let steps = 16;
                                let mut pb = PathBuilder::fill();
                                for i in 0..=steps {
                                    let ang = half_angle
                                        + (std::f32::consts::TAU - 2.0 * half_angle)
                                            * (i as f32 / steps as f32);
                                    let p = point(px(cx + r * ang.cos()), px(cy - r * ang.sin()));
                                    if i == 0 {
                                        pb.move_to(p);
                                    } else {
                                        pb.line_to(p);
                                    }
                                }
                                pb.close();
                                if let Ok(path) = pb.build() {
                                    w.paint_path(path, fill_col);
                                }
                            }
                        }
                    }
                },
            )
            .w_full()
            .h(s(22.))
            .into_any_element()
        }
        SkinId::Numerals | SkinId::NumeralsCompact => {
            let sz = if skin == SkinId::NumeralsCompact {
                22.
            } else {
                30.
            };
            let pct_sz = if skin == SkinId::NumeralsCompact {
                12.
            } else {
                15.
            };
            let num_color = if rem <= alert_threshold {
                theme.alert
            } else {
                theme.text
            };
            div()
                .flex()
                .flex_col()
                .gap(s(4.))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(s(1.5))
                        .child(
                            div()
                                .text_size(s(sz))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(num_color))
                                .line_height(px(sz * scale))
                                .child(format!("{val}")),
                        )
                        .child(
                            div()
                                .text_size(s(pct_sz))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb_a(num_color, 0.52))
                                .child("%"),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(s(2.5))
                        .rounded_full()
                        .bg(rgb_a(theme.text, 0.14))
                        .child(
                            div()
                                .h_full()
                                .w(relative(val as f32 / 100.0))
                                .rounded_full()
                                .bg(rgb(bar_rgb)),
                        ),
                )
                .into_any_element()
        }
        SkinId::Grid => {
            let track_col = rgb_a(theme.text, 0.12);
            let fill_col = rgb(bar_rgb);
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let bw = f32::from(b.size.width);
                    let bh = f32::from(b.size.height);
                    let gap = 1.6 * scale;
                    let cell = ((bw - gap * 24.0) / 25.0)
                        .min((bh - gap * 3.0) / 4.0)
                        .max(1.5);
                    let total_w = cell * 25.0 + gap * 24.0;
                    let total_h = cell * 4.0 + gap * 3.0;
                    let ox = f32::from(b.origin.x) + (bw - total_w) * 0.5;
                    let oy = f32::from(b.origin.y) + (bh - total_h) * 0.5;
                    for r in 0..4 {
                        for c in 0..25 {
                            let on = grid_filled(val, r, c);
                            w.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(
                                            px(ox + c as f32 * (cell + gap)),
                                            px(oy + r as f32 * (cell + gap)),
                                        ),
                                        size(px(cell), px(cell)),
                                    ),
                                    if on { fill_col } else { track_col },
                                )
                                .corner_radii(px(1.0 * scale)),
                            );
                        }
                    }
                },
            )
            .w_full()
            .h(s(22.))
            .into_any_element()
        }
        SkinId::Lines => {
            let stroke_col = rgba_from_rgb(bar_rgb, 1.0);
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let pts: Vec<(f32, f32)> = LINE_OFFSETS
                        .iter()
                        .enumerate()
                        .map(|(i, &o)| {
                            let y_pct = (rem.saturating_add(o)).min(100) as f32 / 100.0;
                            (
                                i as f32 / (LINE_OFFSETS.len() - 1) as f32,
                                0.92 - y_pct * 0.82,
                            )
                        })
                        .collect();
                    paint_polyline(w, b, &pts, 1.8 * scale, stroke_col);
                },
            )
            .w_full()
            .h(s(26.))
            .into_any_element()
        }
        SkinId::Columns => {
            let dim_col = rgb_a(bar_rgb, 0.40);
            let live_col = rgb(bar_rgb);
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let bw = f32::from(b.size.width);
                    let bh = f32::from(b.size.height);
                    let n = COL_OFFSETS.len();
                    let gap = 3.5 * scale;
                    let raw_w = (bw - gap * (n - 1) as f32) / n as f32;
                    let bar_w = raw_w.min(11.0 * scale).max(2.0);
                    let total_w = bar_w * n as f32 + gap * (n - 1) as f32;
                    let ox = f32::from(b.origin.x) + (bw - total_w) * 0.5;
                    let by = f32::from(b.origin.y) + bh;
                    for (i, &o) in COL_OFFSETS.iter().enumerate() {
                        let pct = ((rem.saturating_add(o)).min(100) as f32 / 100.0).max(0.10);
                        let bar_h = (bh * pct).max(2.0);
                        let col = if i == n - 1 { live_col } else { dim_col };
                        w.paint_quad(
                            fill(
                                Bounds::new(
                                    point(px(ox + i as f32 * (bar_w + gap)), px(by - bar_h)),
                                    size(px(bar_w), px(bar_h)),
                                ),
                                col,
                            )
                            .corner_radii(px(1.5 * scale)),
                        );
                    }
                },
            )
            .w_full()
            .h(s(22.))
            .into_any_element()
        }
        SkinId::Hatched => div()
            .w_full()
            .h(s(6.))
            .rounded(s(3.))
            .bg(rgb_a(theme.text, 0.10))
            .overflow_hidden()
            .flex()
            .child(
                div()
                    .h_full()
                    .w(relative(val as f32 / 100.))
                    .bg(rgb(bar_rgb)),
            )
            .child(div().flex_1().h_full().bg(pattern_slash(
                rgb_a(theme.text, 0.24).into(),
                2.0,
                2.0,
            )))
            .into_any_element(),
        SkinId::Balance => div()
            .relative()
            .w_full()
            .h(s(6.))
            .rounded_full()
            .bg(rgb_a(bar_rgb, 0.34))
            .child(
                div()
                    .absolute()
                    .top(s(-2.5))
                    .bottom(s(-2.5))
                    .left(relative((val as f32 / 100.).clamp(0.02, 0.98)))
                    .w(s(2.5))
                    .rounded_full()
                    .bg(rgb(theme.text)),
            )
            .into_any_element(),
        _ => {
            // Classic / CompactRows / QuotaColumns / ProviderColumns inline bar
            let tick_pos = if show_used {
                q.elapsed as f32 / 100.
            } else {
                (100u8.saturating_sub(q.elapsed)) as f32 / 100.
            };
            div()
                .relative()
                .w_full()
                .h(s(5.))
                .rounded_full()
                .bg(rgb_a(theme.text, 0.14))
                .child(
                    div()
                        .h_full()
                        .w(relative(val as f32 / 100.))
                        .rounded_full()
                        .bg(rgb(bar_rgb)),
                )
                .when(!q.unused, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(s(-2.))
                            .bottom(s(-2.))
                            .left(relative(tick_pos.clamp(0.01, 0.99)))
                            .w(s(1.5))
                            .bg(rgb_a(theme.text, 0.72)),
                    )
                })
                .into_any_element()
        }
    }
}
