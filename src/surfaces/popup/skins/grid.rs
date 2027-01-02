use crate::{analytics::grid_filled, design::rgb_a, domain::PopupTheme};
use gpui::{AnyElement, Bounds, canvas, fill, point, prelude::*, px, rgb, size};

pub(super) fn render(val: u8, theme: PopupTheme, bar_rgb: u32, scale: f32) -> AnyElement {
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
    .h(px(26.0 * scale))
    .into_any_element()
}
