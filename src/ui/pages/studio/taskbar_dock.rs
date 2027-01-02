use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::ReadoutId,
    state::{Action, AppState},
    surfaces::readout::render_readout,
    ui::components::zebra_well_bold,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, rgb};

pub(super) fn render_taskbar_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let th = state.active_theme();
    let mut strip = div()
        .id("st-taskbar-strip")
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(12.))
        .overflow_x_scroll()
        .pb(px(4.));
    for rd in ReadoutId::ALL {
        let active = state.readout == rd;
        let cb = on_action.clone();
        strip = strip.child(
            div()
                .id(gpui::ElementId::Name(format!("rd-{}", rd.name()).into()))
                .w(px(276.))
                .h_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(if active { t.accent } else { t.stroke }))
                .shadow(crate::design::card_shadows(t))
                .cursor_pointer()
                .hover(move |s| {
                    s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                })
                .on_click(move |_, w, cx| cb(Action::SetReadout(rd), w, cx))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(rd.name()),
                )
                .child(
                    zebra_well_bold(t)
                        .flex_1()
                        .min_h_0()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .px(px(14.))
                                        .py(px(10.))
                                        .rounded(px(10.))
                                        .bg(rgb(th.bg))
                                        .border_1()
                                        .border_color(c(t.stroke_strong))
                                        .child(render_readout(state, rd, true)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(rgb_a(t.card_solid >> 8, 0.92))
                                .border_1()
                                .border_color(c(t.stroke))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div().flex().items_center().gap(px(6.)).child(
                                        div()
                                            .px(px(6.))
                                            .py(px(2.))
                                            .rounded(px(4.))
                                            .bg(rgb(th.bg))
                                            .child(render_readout(state, rd, true)),
                                    ),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(c(t.text_3))
                                        .child("3:42 PM"),
                                ),
                        ),
                ),
        );
    }
    strip.into_any_element()
}
