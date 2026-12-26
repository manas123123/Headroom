//! Native declarative shapes and GPUI canvases. All geometry is logical pixels.
use crate::{
    model::{self, COLUMN_OFFSETS, LINE_OFFSETS, Observation, QuotaWindow, Readout, Skin, State},
    theme::*,
};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Div, FontWeight, PathBuilder, Pixels,
    SharedString, TextRun, Window, canvas, div, ease_out_quint, linear_color_stop, linear_gradient,
    pattern_slash, point, prelude::*, px, relative, rgb,
};
use std::time::Duration;

fn segment(path: &mut PathBuilder, b: Bounds<Pixels>, x: f32, y: f32, first: bool) {
    let p = point(
        b.origin.x + b.size.width * x,
        b.origin.y + b.size.height * y,
    );
    if first {
        path.move_to(p);
    } else {
        path.line_to(p);
    }
}
fn stroke(w: &mut Window, p: PathBuilder, color: u32) {
    if let Ok(path) = p.build() {
        w.paint_path(path, rgb(color));
    }
}

pub fn track(level: Option<u8>, height: Pixels) -> Div {
    div()
        .w_full()
        .h(height)
        .rounded(height / 2.)
        .bg(rgb(TRACK))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(f32::from(level.unwrap_or(0)) / 100.))
                .bg(rgb(TEXT))
                .rounded(height / 2.),
        )
}
fn arc(w: &mut Window, b: Bounds<Pixels>, fraction: f32, color: u32) {
    if fraction <= 0. {
        return;
    }
    let mut path = PathBuilder::stroke(px(1.6));
    let samples = (48. * fraction).ceil() as usize;
    for i in 0..=samples {
        let angle = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::TAU * fraction * i as f32 / samples as f32;
        segment(
            &mut path,
            b,
            0.5 + 0.38 * angle.cos(),
            0.5 + 0.38 * angle.sin(),
            i == 0,
        );
    }
    stroke(w, path, color);
}
fn ring(level: Option<u8>, bg: u32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            if let Some(level) = level {
                arc(w, b, 1., 0x54606c);
                arc(w, b, level as f32 / 100., TEXT);
            } else {
                for i in 0..8 {
                    let mut path = PathBuilder::stroke(px(0.9));
                    for j in 0..=4 {
                        let a = std::f32::consts::TAU * (i as f32 / 8. + j as f32 / 4. / 16.);
                        segment(
                            &mut path,
                            b,
                            0.5 + 0.42 * a.cos(),
                            0.5 + 0.42 * a.sin(),
                            j == 0,
                        );
                    }
                    stroke(w, path, 0xa6b0bc);
                }
            }
        },
    )
    .size(px(11.))
    .bg(rgb(bg))
    .into_any_element()
}
fn micro(style: Readout, value: Option<u8>, bg: u32) -> AnyElement {
    match style {
        Readout::Rings => ring(value, bg),
        Readout::Numbers => row()
            .w(px(25.))
            .h(px(11.))
            .justify_center()
            .text_size(px(10.))
            .text_color(rgb(if value.is_none() { MUTED } else { TEXT }))
            .child(value.map(|v| format!("{v}%")).unwrap_or_else(|| "–".into()))
            .into_any_element(),
        Readout::Ticks | Readout::Cells => {
            let (w, h) = if style == Readout::Ticks {
                (22., 5.)
            } else {
                (11., 11.)
            };
            let mut box_el = div()
                .relative()
                .w(px(w))
                .h(px(h))
                .border_1()
                .border_color(rgb(0x87909b))
                .rounded(px(2.))
                .overflow_hidden();
            if let Some(v) = value {
                let amount = v as f32 / 100.;
                let inside = div().absolute().left_0().bottom_0().bg(rgb(TEXT));
                box_el = box_el.child(if style == Readout::Ticks {
                    inside.w(px(w * amount)).h_full()
                } else {
                    inside.h(px(h * amount)).w_full()
                });
            } else {
                box_el = box_el.border_dashed().border_color(rgb(0xa6b0bc));
            }
            box_el.into_any_element()
        }
    }
}
pub fn readout(s: &State, style: Readout, bg: u32) -> Div {
    let ids = s.providers();
    if ids.is_empty() {
        return mark(18.);
    }
    let mut output = row().gap(px(if style == Readout::Numbers { 8. } else { 4. }));
    for &id in ids.iter().take(4) {
        output = output.child(
            col()
                .items_center()
                .gap(px(2.))
                .child(micro(
                    style,
                    s.quota(id, QuotaWindow::FiveHours).remaining,
                    bg,
                ))
                .child(micro(style, s.quota(id, QuotaWindow::Weekly).remaining, bg)),
        );
    }
    if ids.len() > 4 {
        output = output.child(muted(format!("+{}", ids.len() - 4)));
    }
    output
}

pub fn dots(remaining: u8, width: Pixels) -> Div {
    const COLUMNS: usize = 10;
    let gap = scaled(3.);
    let width = width.min(scaled(110.));
    let diameter = (width - gap * (COLUMNS - 1)) / COLUMNS as f32;
    col().w(width).gap(gap).children((0..2).map(|row_index| {
        row().gap(gap).children((0..COLUMNS).map(|column| {
            let fraction = model::dot_fraction(remaining, row_index * COLUMNS + column);
            let fill = match fraction {
                0. => rgb(TRACK).into(),
                1. => rgb(TEXT).into(),
                // Separate the stops slightly because GPUI divides by the distance between them.
                _ => linear_gradient(
                    90.,
                    linear_color_stop(rgb(TEXT), fraction - 0.001),
                    linear_color_stop(rgb(TRACK), fraction + 0.001),
                ),
            };
            div().size(diameter).flex_none().rounded_full().bg(fill)
        }))
    }))
}
fn square_grid(remaining: u8, width: Pixels) -> Div {
    let gap = scaled(1.);
    let width = width.min(scaled(100.));
    let square = (width - gap * 24) / 25.;
    let mut all = col().w(width).gap(gap);
    for r in 0..4 {
        let mut line = row().gap(gap);
        for c in 0..25 {
            line = line.child(div().size(square).flex_none().bg(rgb(
                if model::grid_filled(remaining, r, c) {
                    TEXT
                } else {
                    TRACK
                },
            )));
        }
        all = all.child(line);
    }
    all
}
fn hatched(remaining: u8) -> Div {
    let radius = scaled(3.);
    let stripe_unit = f32::from(scaled(std::f32::consts::SQRT_2));
    div()
        .relative()
        .w_full()
        .h(scaled(14.))
        .rounded(radius)
        .bg(rgb(0x242424))
        .child(div().size_full().rounded(radius).bg(pattern_slash(
            rgb(0x585858).into(),
            stripe_unit,
            3. * stripe_unit,
        )))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(f32::from(remaining) / 100.))
                .rounded_l(radius)
                .bg(rgb(TEXT)),
        )
}
fn balance(remaining: u8) -> Div {
    let rail = div()
        .relative()
        .w_full()
        .h(scaled(15.))
        .border_1()
        .border_color(rgb(0x5a5a5a))
        .rounded_full()
        .child(
            div()
                .absolute()
                .left(relative(0.5))
                .top(scaled(3.))
                .bottom(scaled(3.))
                .w(scaled(1.))
                .bg(rgb(0x777777)),
        )
        .child(
            row()
                .absolute()
                .left(relative(f32::from(remaining) / 100.))
                .top_0()
                .bottom_0()
                .child(
                    div()
                        .ml(scaled(-4.))
                        .size(scaled(8.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(TEXT)),
                ),
        );
    div().w_full().px(scaled(2.)).child(rail)
}
#[derive(IntoElement)]
pub struct Numeral(pub u8);

impl RenderOnce for Numeral {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let remaining = self.0;
        let height = scaled(29.);
        let tracking = height * -0.06;
        let font = quota_font(FontWeight(650.));
        let run = TextRun {
            len: 1,
            font: font.clone(),
            color: rgb(TEXT).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let glyphs: Vec<_> = format!("{remaining}%")
            .chars()
            .map(|character| {
                let text = SharedString::from(character.to_string());
                let width = window
                    .text_system()
                    .shape_line(text.clone(), height, std::slice::from_ref(&run), None)
                    .width;
                (text, width)
            })
            .collect();
        let width = glyphs
            .iter()
            .fold(tracking * (glyphs.len() - 1), |total, (_, width)| {
                total + *width
            });
        let glyph_layer = |color| {
            row()
                .w(width)
                .text_size(height)
                .line_height(relative(1.))
                .font(font.clone())
                .text_color(rgb(color))
                .whitespace_nowrap()
                .children(glyphs.iter().enumerate().map(|(index, (text, width))| {
                    div()
                        .w(*width)
                        .flex_none()
                        .ml(if index > 0 { tracking } else { px(0.) })
                        .child(text.clone())
                }))
        };
        div()
            .relative()
            .flex_none()
            .w(width)
            .h(height)
            .child(glyph_layer(if remaining == 100 { TEXT } else { 0x777777 }))
            .children((0 < remaining && remaining < 100).then(|| {
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(height * (f32::from(remaining) / 100.))
                    .overflow_hidden()
                    .child(glyph_layer(TEXT).absolute().bottom_0().left_0())
            }))
    }
}
fn sparkline(remaining: u8) -> Div {
    col()
        .w_full()
        .h(scaled(36.))
        .border_b_1()
        .border_color(rgb(TRACK))
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    // The reference fills the area two percentage points above and below the trace.
                    let points = LINE_OFFSETS.iter().enumerate().map(|(i, offset)| {
                        let reading = f32::from(remaining.saturating_add(*offset).min(100));
                        (
                            i as f32 / (LINE_OFFSETS.len() - 1) as f32,
                            0.05 + (100. - reading) * 0.009,
                        )
                    });
                    let mut path = PathBuilder::fill();
                    for (index, (x, y)) in points.clone().enumerate() {
                        segment(&mut path, b, x, y - 0.02, index == 0);
                    }
                    for (x, y) in points.rev() {
                        segment(&mut path, b, x, y + 0.02, false);
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        w.paint_path(path, rgb(TEXT));
                    }
                },
            )
            .size_full(),
        )
}
fn columns(remaining: u8) -> Div {
    let mut group = row()
        .items_end()
        .w_full()
        .h(scaled(24.))
        .gap(scaled(2.))
        .border_b_1()
        .border_color(rgb(TRACK));
    for (i, off) in COLUMN_OFFSETS.into_iter().enumerate() {
        let fraction = f32::from(remaining.saturating_add(off).min(100)) / 100.;
        group = group.child(
            div()
                .flex_1()
                .h(relative(fraction))
                .min_h(scaled(1.))
                .rounded_t(scaled(2.))
                .bg(rgb(if i == 7 { TEXT } else { 0x777777 })),
        );
    }
    group
}
pub fn graphic(skin: Skin, remaining: u8, width: Option<Pixels>) -> Div {
    let graphic = match skin {
        Skin::Dots => return dots(remaining, width.unwrap_or(scaled(110.))),
        Skin::Numerals | Skin::NumeralsCompact => return div().child(Numeral(remaining)),
        Skin::Grid => return square_grid(remaining, width.unwrap_or(scaled(100.))),
        Skin::Hatched => hatched(remaining),
        Skin::Balance => balance(remaining),
        Skin::Lines => sparkline(remaining),
        Skin::Columns => columns(remaining),
        _ => track(Some(remaining), scaled(3.)),
    };
    if let Some(width) = width {
        graphic.w(width)
    } else {
        graphic
    }
}
pub fn history_chart(samples: Vec<Observation>, motion_revision: Option<u64>) -> Div {
    let mut chart = row()
        .items_end()
        .w_full()
        .h(px(130.))
        .gap(px(4.))
        .border_b_1()
        .border_color(rgb(0x555555));
    let count = samples.len();
    let mut reading_index = 0;
    for (i, item) in samples.into_iter().enumerate() {
        let bar = match item {
            Observation::Reading(v) => {
                let height = px(130. * f32::from(v) / 100.);
                let bar = div()
                    .h(height)
                    .w_full()
                    .rounded_t(px(2.))
                    .bg(rgb(if i + 1 == count { TEXT } else { 0x818181 }));
                let delay = 8 * reading_index;
                reading_index += 1;
                let bar = if let Some(revision) = motion_revision {
                    let duration = 175 + delay;
                    let ease = ease_out_quint();
                    bar.with_animation(
                        SharedString::from(format!("history-bar-{revision}-{i}")),
                        Animation::new(Duration::from_millis(duration)),
                        move |bar, fraction| {
                            let elapsed = fraction * duration as f32 - delay as f32;
                            let progress = ease((elapsed / 175.).clamp(0., 1.));
                            bar.h(height * (0.35 + 0.65 * progress))
                                .opacity(0.45 + 0.55 * progress)
                        },
                    )
                    .into_any_element()
                } else {
                    bar.into_any_element()
                };
                col().justify_end().h_full().child(bar)
            }
            Observation::Gap => col().h_full().bg(rgb(0x131313)).child(
                canvas(
                    |_, _, _| (),
                    |b, _, w, _| {
                        let mut p = PathBuilder::stroke(px(0.85));
                        for i in 0..22 {
                            let y = i as f32 / 20.;
                            segment(&mut p, b, 0., y.min(1.), true);
                            segment(&mut p, b, 1., (y - 0.15).clamp(0., 1.), false);
                        }
                        stroke(w, p, 0x252525);
                    },
                )
                .size_full(),
            ),
            Observation::Reset => col().h_full().items_center().child(
                canvas(
                    |_, _, _| (),
                    |b, _, w, _| {
                        let mut p = PathBuilder::stroke(px(1.));
                        for i in 0..20 {
                            let y = i as f32 / 20.;
                            segment(&mut p, b, 0.5, y, true);
                            segment(&mut p, b, 0.5, y + 0.027, false);
                        }
                        stroke(w, p, TEXT);
                        let center = point(b.origin.x + b.size.width * 0.5, b.origin.y + px(4.));
                        let mut diamond = PathBuilder::fill();
                        diamond.move_to(point(center.x, center.y - px(3.)));
                        diamond.line_to(point(center.x + px(3.), center.y));
                        diamond.line_to(point(center.x, center.y + px(3.)));
                        diamond.line_to(point(center.x - px(3.), center.y));
                        diamond.close();
                        stroke(w, diamond, TEXT);
                    },
                )
                .size_full(),
            ),
        };
        chart = chart.child(bar.flex_1().min_w_0());
    }
    chart
}
