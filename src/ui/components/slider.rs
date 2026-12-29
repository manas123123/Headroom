use std::{cell::Cell, rc::Rc};

use crate::design::{ShellTokens, c, rgb_a};
use gpui::{Bounds, Div, MouseButton, Pixels, canvas, div, prelude::*, px, relative};

/// Continuous draggable Fluent range slider (tracks pointer bounds with zero idle timers).
pub fn step_slider(
    id_prefix: &'static str,
    min: u16,
    max: u16,
    value: u16,
    _steps: usize,
    t: ShellTokens,
    on_pick: impl Fn(u16, &mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> Div {
    let span = f32::from(max.max(min + 1) - min);
    let frac = ((f32::from(value.clamp(min, max)) - f32::from(min)) / span).clamp(0.0, 1.0);
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_paint = bounds_cell.clone();
    let bounds_down = bounds_cell.clone();
    let bounds_move = bounds_cell.clone();

    let pick_at = |x: Pixels, b: Bounds<Pixels>, min: u16, max: u16| -> Option<u16> {
        let w = f32::from(b.size.width);
        if w <= 1.0 {
            return None;
        }
        let f = (f32::from(x - b.origin.x) / w).clamp(0.0, 1.0);
        Some((f32::from(min) + f * f32::from(max.max(min + 1) - min)).round() as u16)
    };

    let cb_down = on_pick.clone();
    let cb_move = on_pick;

    div().w_full().h(px(24.)).child(
        div()
            .id(id_prefix)
            .relative()
            .size_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |ev, w, cx| {
                if let Some(val) = pick_at(ev.position.x, bounds_down.get(), min, max) {
                    cb_down(val, w, cx);
                }
            })
            .on_mouse_move(move |ev, w, cx| {
                if ev.pressed_button == Some(MouseButton::Left)
                    && let Some(val) = pick_at(ev.position.x, bounds_move.get(), min, max)
                {
                    cb_move(val, w, cx);
                }
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(5.))
                    .rounded_full()
                    .bg(rgb_a(t.text >> 8, 0.16))
                    .child(
                        div()
                            .h_full()
                            .w(relative(frac))
                            .rounded_full()
                            .bg(c(t.accent)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(relative((frac - 0.022).clamp(0.0, 0.965)))
                    .size(px(14.))
                    .rounded_full()
                    .bg(c(t.accent))
                    .border_2()
                    .border_color(c(t.card)),
            )
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_paint.set(b);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            ),
    )
}
