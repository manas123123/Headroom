use crate::{
    analytics::{dot_fraction, grid_filled},
    design::rgb_a,
    domain::{PopupTheme, QuotaWindow, SkinId},
    providers::{COL_OFFSETS, LINE_OFFSETS},
    ui::components::{rgba_from_rgb, sparkline_svg_el},
};
use gpui::{
    AnyElement, Bounds, ContentMask, FontWeight, canvas, div, fill, pattern_slash, point,
    prelude::*, px, relative, rgb, size,
};

pub fn render_skin_vis(
    skin: SkinId,
    q: QuotaWindow,
    theme: PopupTheme,
    show_used: bool,
    alert_threshold: u8,
    scale: f32,
    card_inner_w: f32,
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
                    let diam = ((bw - 3.0 * scale * 9.0) / 10.0)
                        .min((bh - 3.0 * scale) / 2.0)
                        .min(10.5 * scale)
                        .max(2.0);
                    let gap_x = ((bw - diam * 10.0) / 9.0).clamp(3.0 * scale, 18.0 * scale);
                    let gap_y = (3.5 * scale).min((bh - diam * 2.0).max(2.0));
                    let r = diam * 0.5;
                    let total_w = diam * 10.0 + gap_x * 9.0;
                    let total_h = diam * 2.0 + gap_y;
                    let ox = f32::from(b.origin.x) + ((bw - total_w) * 0.5).max(0.0);
                    let oy = f32::from(b.origin.y) + (bh - total_h) * 0.5;
                    for row in 0..2 {
                        for col in 0..10 {
                            let idx = row * 10 + col;
                            let frac = dot_fraction(val, idx);
                            let cx = ox + col as f32 * (diam + gap_x) + r;
                            let cy = oy + row as f32 * (diam + gap_y) + r;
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
                                let clip = Bounds::new(
                                    point(px(cx - r), px(cy - r)),
                                    size(px(diam * frac), px(diam)),
                                );
                                w.with_content_mask(Some(ContentMask { bounds: clip }), |w| {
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
                                });
                            }
                        }
                    }
                },
            )
            .w_full()
            .h(s(24.))
            .into_any_element()
        }
        SkinId::Numerals | SkinId::NumeralsCompact => {
            let sz = if skin == SkinId::NumeralsCompact {
                26.
            } else {
                34.
            };
            let h = sz * 1.06;
            let lh = sz * 1.02;
            let fill_color = if rem <= alert_threshold {
                theme.alert
            } else {
                theme.accent
            };
            let label = format!("{val}%");
            let fill_frac = if val == 0 {
                0.0
            } else if val >= 100 {
                1.0
            } else {
                0.12 + (val as f32 / 100.0) * 0.76
            };
            div()
                .relative()
                .w_full()
                .h(s(h))
                .child(
                    div()
                        .w_full()
                        .h(s(h))
                        .flex()
                        .items_end()
                        .text_size(s(sz))
                        .font_weight(FontWeight::BOLD)
                        .line_height(s(lh))
                        .text_color(rgb_a(theme.text, 0.22))
                        .child(label.clone()),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(relative(fill_frac))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .h(s(h))
                                .flex()
                                .items_end()
                                .text_size(s(sz))
                                .font_weight(FontWeight::BOLD)
                                .line_height(s(lh))
                                .text_color(rgb(fill_color))
                                .child(label),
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
                    let gap_y = 1.6 * scale;
                    let cell = ((bw - 1.6 * scale * 24.0) / 25.0)
                        .min((bh - gap_y * 3.0) / 4.0)
                        .min(6.0 * scale)
                        .max(1.5);
                    let gap_x = ((bw - cell * 25.0) / 24.0).clamp(1.5 * scale, 5.0 * scale);
                    let total_w = cell * 25.0 + gap_x * 24.0;
                    let total_h = cell * 4.0 + gap_y * 3.0;
                    let ox = f32::from(b.origin.x) + ((bw - total_w) * 0.5).max(0.0);
                    let oy = f32::from(b.origin.y) + (bh - total_h) * 0.5;
                    for r in 0..4 {
                        for c in 0..25 {
                            let on = grid_filled(val, r, c);
                            w.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(
                                            px(ox + c as f32 * (cell + gap_x)),
                                            px(oy + r as f32 * (cell + gap_y)),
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
            .h(s(26.))
            .into_any_element()
        }
        SkinId::Lines => {
            let stroke_col = rgba_from_rgb(bar_rgb, 1.0);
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
            div()
                .w_full()
                .h(s(26.))
                .overflow_hidden()
                .child(sparkline_svg_el(
                    &pts,
                    stroke_col,
                    1.8 * scale,
                    card_inner_w,
                    26.0 * scale,
                    2.0,
                ))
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
                    let min_gap = 3.5 * scale;
                    let raw_w = (bw - min_gap * (n - 1) as f32) / n as f32;
                    let bar_w = raw_w.min(26.0 * scale).max(2.0);
                    let gap = ((bw - bar_w * n as f32) / (n - 1).max(1) as f32)
                        .clamp(min_gap, 10.0 * scale);
                    let total_w = bar_w * n as f32 + gap * (n - 1) as f32;
                    let ox = f32::from(b.origin.x) + ((bw - total_w) * 0.5).max(0.0);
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
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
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
