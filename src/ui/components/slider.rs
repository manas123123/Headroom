use crate::design::{ShellTokens, c, rgb_a};
use gpui::{Div, div, prelude::*, px, relative};

/// Discrete step-clickable Fluent range bar (low CPU/GPU: zero continuous animation loop).
pub fn step_slider(
    id_prefix: &'static str,
    min: u16,
    max: u16,
    value: u16,
    steps: usize,
    t: ShellTokens,
    on_pick: impl Fn(u16, &mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> Div {
    let frac = (f32::from(value.clamp(min, max)) - f32::from(min))
        / (f32::from(max.max(min + 1)) - f32::from(min));
    let mut hits = div().absolute().inset_0().flex();
    let count = steps.max(2);
    for i in 0..count {
        let step_val = min + (((max - min) as usize * i) / (count - 1)) as u16;
        let cb = on_pick.clone();
        hits = hits.child(
            div()
                .id(gpui::ElementId::Name(
                    format!("{id_prefix}-step-{i}").into(),
                ))
                .flex_1()
                .h_full()
                .cursor_pointer()
                .on_click(move |_, w, cx| cb(step_val, w, cx)),
        );
    }

    div()
        .relative()
        .w_full()
        .h(px(22.))
        .flex()
        .items_center()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(5.))
                .rounded_full()
                .bg(rgb_a(t.text >> 8, 0.14))
                .child(
                    div()
                        .h_full()
                        .w(relative(frac.clamp(0.0, 1.0)))
                        .rounded_full()
                        .bg(c(t.accent)),
                ),
        )
        .child(
            div()
                .absolute()
                .left(relative((frac - 0.015).clamp(0.0, 0.97)))
                .size(px(14.))
                .rounded_full()
                .bg(c(t.accent))
                .border_2()
                .border_color(c(t.card)),
        )
        .child(hits)
}
