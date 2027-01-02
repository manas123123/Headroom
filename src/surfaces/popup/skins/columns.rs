use crate::{design::rgb_a, providers::COL_OFFSETS};
use gpui::{AnyElement, Bounds, canvas, fill, point, prelude::*, px, rgb, size};

pub(super) fn render(rem: u8, bar_rgb: u32, scale: f32) -> AnyElement {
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
    .h(px(22.0 * scale))
    .into_any_element()
}
