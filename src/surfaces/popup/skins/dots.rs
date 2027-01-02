use crate::{analytics::dot_fraction, design::rgb_a, domain::PopupTheme};
use gpui::{AnyElement, Bounds, ContentMask, canvas, fill, point, prelude::*, px, rgb, size};

pub(super) fn render(val: u8, theme: PopupTheme, bar_rgb: u32, scale: f32) -> AnyElement {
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
                            Bounds::new(point(px(cx - r), px(cy - r)), size(px(diam), px(diam))),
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
    .h(px(24.0 * scale))
    .into_any_element()
}
