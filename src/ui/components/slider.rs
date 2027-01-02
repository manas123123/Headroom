use std::{cell::Cell, rc::Rc};

use crate::design::{ShellTokens, c, rgb_a};
use gpui::{Bounds, Div, MouseButton, Pixels, canvas, div, fill, point, prelude::*, px, size};

/// Continuous draggable Fluent range slider painted in a single canvas (zero edge bleed).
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
    let last_val: Rc<Cell<u16>> = Rc::new(Cell::new(value));
    let last_down = last_val.clone();
    let last_move = last_val;

    let pad_x = 8.0_f32;
    let pick_at = move |x: Pixels, b: Bounds<Pixels>, min: u16, max: u16| -> Option<u16> {
        let usable = (f32::from(b.size.width) - pad_x * 2.0).max(1.0);
        if f32::from(b.size.width) <= pad_x * 2.0 {
            return None;
        }
        let f = (f32::from(x - b.origin.x - px(pad_x)) / usable).clamp(0.0, 1.0);
        Some((f32::from(min) + f * f32::from(max.max(min + 1) - min)).round() as u16)
    };

    let cb_down = on_pick.clone();
    let cb_move = on_pick;
    let track_col = rgb_a(t.text >> 8, 0.16);
    let fill_col = c(t.accent);
    let ring_col = c(t.card);

    div().w_full().h(px(24.)).child(
        div()
            .id(id_prefix)
            .relative()
            .size_full()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |ev, w, cx| {
                if let Some(val) = pick_at(ev.position.x, bounds_down.get(), min, max)
                    && val != last_down.get()
                {
                    last_down.set(val);
                    cb_down(val, w, cx);
                }
            })
            .on_mouse_move(move |ev, w, cx| {
                if ev.pressed_button == Some(MouseButton::Left)
                    && let Some(val) = pick_at(ev.position.x, bounds_move.get(), min, max)
                    && val != last_move.get()
                {
                    last_move.set(val);
                    cb_move(val, w, cx);
                }
            })
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_paint.set(b);
                        b
                    },
                    move |b, _, w, _| {
                        let ox = f32::from(b.origin.x) + pad_x;
                        let usable = (f32::from(b.size.width) - pad_x * 2.0).max(1.0);
                        let cy = f32::from(b.origin.y) + f32::from(b.size.height) * 0.5;
                        let track_h = 5.0_f32;
                        let thumb_x = ox + usable * frac;
                        let outer_r = 8.0_f32;
                        let inner_r = 5.5_f32;

                        // Full inactive track
                        w.paint_quad(
                            fill(
                                Bounds::new(
                                    point(px(ox), px(cy - track_h * 0.5)),
                                    size(px(usable), px(track_h)),
                                ),
                                track_col,
                            )
                            .corner_radii(px(track_h * 0.5)),
                        );
                        // Active fill stopping exactly at thumb center (zero bleed past thumb)
                        let fill_w = (thumb_x - ox).max(0.0);
                        if fill_w > 0.5 {
                            w.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(px(ox), px(cy - track_h * 0.5)),
                                        size(px(fill_w), px(track_h)),
                                    ),
                                    fill_col,
                                )
                                .corner_radii(px(track_h * 0.5)),
                            );
                        }
                        // Outer ring (card color cutout around thumb)
                        w.paint_quad(
                            fill(
                                Bounds::new(
                                    point(px(thumb_x - outer_r), px(cy - outer_r)),
                                    size(px(outer_r * 2.0), px(outer_r * 2.0)),
                                ),
                                ring_col,
                            )
                            .corner_radii(px(outer_r)),
                        );
                        // Inner accent thumb circle
                        w.paint_quad(
                            fill(
                                Bounds::new(
                                    point(px(thumb_x - inner_r), px(cy - inner_r)),
                                    size(px(inner_r * 2.0), px(inner_r * 2.0)),
                                ),
                                fill_col,
                            )
                            .corner_radii(px(inner_r)),
                        );
                    },
                )
                .size_full(),
            ),
    )
}
