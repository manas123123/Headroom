//! Native declarative shapes and GPUI canvases. All geometry is logical pixels.
use crate::{
    model::{self, COLUMN_OFFSETS, LINE_OFFSETS, Observation, QuotaWindow, Readout, Skin, State},
    theme::*,
};
use gpui::{
    AnyElement, Bounds, Div, FontWeight, PathBuilder, Pixels, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb,
};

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
pub fn square_grid(remaining: u8) -> Div {
    let mut all = col().gap(scaled(1.));
    for r in 0..4 {
        let mut line = row().gap(scaled(1.));
        for c in 0..25 {
            line = line.child(div().size(scaled(3.)).bg(rgb(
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
pub fn hatched(remaining: u8, width: f32) -> AnyElement {
    let f = remaining as f32 / 100.;
    div()
        .relative()
        .w(px(width))
        .h(scaled(14.))
        .rounded(scaled(3.))
        .overflow_hidden()
        .bg(rgb(0x242424))
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let mut p = PathBuilder::stroke(px(0.85));
                    let steps = (width / 3.5).ceil() as usize;
                    for i in 0..=steps + 4 {
                        let x = i as f32 / steps as f32 - 0.2;
                        let x2 = x + 0.15;
                        if x2 < 0. || x > 1. {
                            continue;
                        }
                        let start = x.max(0.);
                        let end = x2.min(1.);
                        let y1 = 1. - (start - x) / 0.15;
                        let y2 = 1. - (end - x) / 0.15;
                        segment(&mut p, b, start, y1, true);
                        segment(&mut p, b, end, y2, false);
                    }
                    stroke(w, p, 0x585858);
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(px(width * f))
                .bg(rgb(TEXT)),
        )
        .into_any_element()
}
pub fn balance(remaining: u8, width: f32) -> Div {
    let f = remaining as f32 / 100.;
    div()
        .relative()
        .w(px(width))
        .h(scaled(15.))
        .border_1()
        .border_color(rgb(0x5a5a5a))
        .rounded_full()
        .child(
            div()
                .absolute()
                .left(px(width / 2.))
                .top(scaled(3.))
                .bottom(scaled(3.))
                .w(px(1.))
                .bg(rgb(0x777777)),
        )
        .child(
            div()
                .absolute()
                .left(px((width * f - 3.6).clamp(0., width - 7.2)))
                .top(scaled(2.5))
                .size(scaled(8.))
                .rounded_full()
                .bg(rgb(TEXT)),
        )
}
pub fn numeral(remaining: u8) -> Div {
    let height = scaled(29.);
    let text = format!("{remaining}%");
    let glyph = |color| {
        row()
            .text_size(scaled(29.))
            .line_height(relative(1.))
            .font(quota_font(FontWeight(650.)))
            .text_color(rgb(color))
            .whitespace_nowrap()
            .children(text.chars().enumerate().map(|(index, character)| {
                div()
                    .flex_none()
                    .ml(if index > 0 {
                        scaled(-29. * 0.06)
                    } else {
                        px(0.)
                    })
                    .child(character.to_string())
            }))
    };
    div()
        .relative()
        .flex_none()
        .h(height)
        .child(glyph(if remaining == 100 { TEXT } else { 0x777777 }))
        .children((0 < remaining && remaining < 100).then(|| {
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(height * (f32::from(remaining) / 100.))
                .overflow_hidden()
                .child(glyph(TEXT).absolute().bottom_0().left_0())
        }))
}
pub fn sparkline(remaining: u8, width: f32) -> AnyElement {
    col()
        .w(px(width))
        .h(scaled(36.))
        .border_b_1()
        .border_color(rgb(TRACK))
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let mut path = PathBuilder::stroke(px(1.35));
                    for (i, offset) in LINE_OFFSETS.iter().enumerate() {
                        let v = remaining.saturating_add(*offset).min(100) as f32;
                        segment(
                            &mut path,
                            b,
                            i as f32 / (LINE_OFFSETS.len() - 1) as f32,
                            0.05 + (100. - v) * 0.009,
                            i == 0,
                        );
                    }
                    stroke(w, path, TEXT);
                },
            )
            .size_full(),
        )
        .into_any_element()
}
pub fn columns(remaining: u8, width: f32) -> Div {
    let height = scaled(24.);
    let mut group = row()
        .items_end()
        .w(px(width))
        .h(height)
        .gap(scaled(2.))
        .border_b_1()
        .border_color(rgb(TRACK));
    let bw = (width - 7. * 1.8) / 8.;
    for (i, off) in COLUMN_OFFSETS.into_iter().enumerate() {
        group = group.child(
            div()
                .w(px(bw))
                .h(height * (remaining.saturating_add(off).min(100) as f32 / 100.))
                .rounded_t(scaled(2.))
                .bg(rgb(if i == 7 { TEXT } else { 0x777777 })),
        );
    }
    group
}
pub fn graphic(skin: Skin, remaining: u8, width: f32) -> AnyElement {
    match skin {
        Skin::Dots => dots(remaining, px(width)).into_any_element(),
        Skin::Numerals | Skin::NumeralsCompact => numeral(remaining).into_any_element(),
        Skin::Hatched => hatched(remaining, width),
        Skin::Balance => balance(remaining, width).into_any_element(),
        Skin::Grid => square_grid(remaining).into_any_element(),
        Skin::Lines => sparkline(remaining, width),
        Skin::Columns => columns(remaining, width).into_any_element(),
        _ => track(Some(remaining), px(2.7))
            .w(px(width))
            .into_any_element(),
    }
}
pub fn history_chart(samples: Vec<Observation>) -> Div {
    let mut chart = row()
        .items_end()
        .w_full()
        .h(px(130.))
        .gap(px(4.))
        .border_b_1()
        .border_color(rgb(0x555555));
    let count = samples.len();
    for (i, item) in samples.into_iter().enumerate() {
        let bar = match item {
            Observation::Reading(v) => col().justify_end().h_full().child(
                div()
                    .h(px(130. * v as f32 / 100.))
                    .w_full()
                    .rounded_t(px(2.))
                    .bg(rgb(if i + 1 == count { TEXT } else { 0x818181 })),
            ),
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
