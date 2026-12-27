use crate::{
    analytics::{dot_fraction, grid_filled},
    design::rgb_a,
    domain::{PopupTheme, QuotaWindow, SkinId},
    providers::{COL_OFFSETS, LINE_OFFSETS},
    ui::components::{paint_polyline, rgba_from_rgb},
};
use gpui::{AnyElement, FontWeight, canvas, div, pattern_slash, prelude::*, px, relative, rgb};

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
            let mut rows = div().flex().flex_col().gap(s(3.));
            for row in 0..2 {
                let mut line = div().flex().gap(s(3.)).w_full();
                for col in 0..10 {
                    let frac = dot_fraction(val, row * 10 + col);
                    line = line.child(
                        div()
                            .flex_1()
                            .h(s(7.))
                            .rounded_full()
                            .bg(rgb_a(theme.text, 0.14))
                            .overflow_hidden()
                            .child(div().h_full().w(relative(frac)).bg(rgb(bar_rgb))),
                    );
                }
                rows = rows.child(line);
            }
            rows.into_any_element()
        }
        SkinId::Numerals | SkinId::NumeralsCompact => {
            let sz = if skin == SkinId::NumeralsCompact {
                22.
            } else {
                29.
            };
            div()
                .text_size(s(sz))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(if rem <= alert_threshold {
                    theme.alert
                } else {
                    theme.text
                }))
                .line_height(px(sz * scale))
                .child(format!("{val}%"))
                .into_any_element()
        }
        SkinId::Grid => {
            let mut grid = div().flex().flex_col().gap(s(1.5)).w_full();
            for r in 0..4 {
                let mut row_el = div().flex().gap(s(1.5)).w_full();
                for c in 0..25 {
                    let on = grid_filled(val, r, c);
                    row_el = row_el.child(div().flex_1().h(s(4.5)).rounded(s(1.)).bg(if on {
                        rgb(bar_rgb)
                    } else {
                        rgb_a(theme.text, 0.12)
                    }));
                }
                grid = grid.child(row_el);
            }
            grid.into_any_element()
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
            let mut cols = div().flex().items_end().gap(s(3.)).w_full().h(s(26.));
            for (i, &o) in COL_OFFSETS.iter().enumerate() {
                let pct = (rem.saturating_add(o)).min(100) as f32 / 100.0;
                let alpha = if i == COL_OFFSETS.len() - 1 {
                    1.0
                } else {
                    0.42
                };
                cols = cols.child(
                    div()
                        .flex_1()
                        .h(relative(pct.max(0.08)))
                        .rounded(s(1.5))
                        .bg(rgb_a(bar_rgb, alpha)),
                );
            }
            cols.into_any_element()
        }
        SkinId::Hatched => div()
            .w_full()
            .h(s(8.))
            .rounded(s(4.))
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
            .h(s(8.))
            .rounded_full()
            .bg(rgb_a(bar_rgb, 0.34))
            .child(
                div()
                    .absolute()
                    .top(s(-2.))
                    .bottom(s(-2.))
                    .left(relative((val as f32 / 100.).clamp(0.02, 0.98)))
                    .w(s(3.))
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
