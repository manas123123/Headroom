use crate::{
    design::{ShellTokens, c},
    domain::HotPosition,
    state::{Action, AppState},
    ui::components::{seg_btn, seg_group, toggle_switch},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_layout_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_u0 = on_action.clone();
    let on_u1 = on_action.clone();
    let on_c0 = on_action.clone();
    let on_c1 = on_action.clone();
    let on_cred = on_action.clone();
    let on_rm = on_action.clone();

    let mut delay_seg = seg_group(t);
    for ms in [200u32, 350, 600] {
        let cb = on_action.clone();
        delay_seg = delay_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("st-delay-{ms}").into()),
                format!("{ms} ms"),
                state.delay_ms == ms,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetHotDelay(ms), w, cx)),
        );
    }

    let row = |lbl: &'static str, ctrl: AnyElement, border_top: bool| {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(16.))
            .when(border_top, |d| d.border_t_1().border_color(c(t.stroke)))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(t.text_2))
                    .child(lbl),
            )
            .child(ctrl)
    };

    div()
        .flex_1()
        .min_h_0()
        .h_full()
        .flex()
        .gap(px(14.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(interactive_monitor(
                    state.hot_enabled,
                    state.hot_position,
                    t,
                    on_action,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(px(10.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(row(
                    "Quota display",
                    seg_group(t)
                        .child(
                            seg_btn("st-u-0", "Remaining", !state.show_used, t)
                                .on_click(move |_, w, cx| on_u0(Action::SetShowUsed(false), w, cx)),
                        )
                        .child(
                            seg_btn("st-u-1", "Used", state.show_used, t)
                                .on_click(move |_, w, cx| on_u1(Action::SetShowUsed(true), w, cx)),
                        )
                        .into_any_element(),
                    false,
                ))
                .child(row(
                    "Reset time",
                    seg_group(t)
                        .child(
                            seg_btn("st-c-0", "Countdown", !state.show_clock, t).on_click(
                                move |_, w, cx| on_c0(Action::SetShowClock(false), w, cx),
                            ),
                        )
                        .child(
                            seg_btn("st-c-1", "Clock", state.show_clock, t)
                                .on_click(move |_, w, cx| on_c1(Action::SetShowClock(true), w, cx)),
                        )
                        .into_any_element(),
                    true,
                ))
                .child(row("Trigger delay", delay_seg.into_any_element(), true))
                .child(row(
                    "Resets & credits",
                    toggle_switch("st-cred", state.show_credits, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_cred(Action::ToggleCredits, w, cx))
                        .into_any_element(),
                    true,
                ))
                .child(row(
                    "Reduced motion",
                    toggle_switch("st-rm", state.reduced_motion, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_rm(Action::ToggleReducedMotion, w, cx))
                        .into_any_element(),
                    true,
                )),
        )
        .into_any_element()
}

fn interactive_monitor(
    enabled: bool,
    selected: HotPosition,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut mon = div()
        .relative()
        .size_full()
        .rounded(px(10.))
        .bg(c(t.mica))
        .border_1()
        .border_color(c(t.stroke_strong))
        .overflow_hidden()
        .when(!enabled, |d| d.opacity(0.42));

    for pos in HotPosition::ALL {
        let active = selected == pos;
        let cb = on_action.clone();
        let z = div()
            .id(gpui::ElementId::Name(
                format!("mon-zone-{}", pos.short()).into(),
            ))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .border_1()
            .cursor_pointer()
            .when(active, |d| {
                d.bg(c(t.accent))
                    .text_color(c(t.accent_text))
                    .border_color(c(t.accent))
            })
            .when(!active, |d| {
                d.bg(c(t.layer))
                    .text_color(c(t.text_3))
                    .border_color(c(t.stroke_strong))
                    .hover(move |s| s.border_color(c(t.accent)).text_color(c(t.text)))
            })
            .on_click(move |_, w, cx| cb(Action::SetHotPosition(pos), w, cx))
            .child(pos.short());

        let z_el = match pos {
            HotPosition::TopLeft => z
                .absolute()
                .top_0()
                .left_0()
                .w(px(58.))
                .h(px(34.))
                .border_t_0()
                .border_l_0()
                .rounded_tl(px(9.))
                .rounded_br(px(10.))
                .into_any_element(),
            HotPosition::TopCenter => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(z.w(px(90.)).h(px(28.)).border_t_0().rounded_b(px(10.)))
                .into_any_element(),
            HotPosition::TopRight => z
                .absolute()
                .top_0()
                .right_0()
                .w(px(58.))
                .h(px(34.))
                .border_t_0()
                .border_r_0()
                .rounded_tr(px(9.))
                .rounded_bl(px(10.))
                .into_any_element(),
            HotPosition::MiddleLeft => div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .flex()
                .items_center()
                .child(z.w(px(30.)).h(px(68.)).border_l_0().rounded_r(px(10.)))
                .into_any_element(),
            HotPosition::MiddleRight => div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .flex()
                .items_center()
                .child(z.w(px(30.)).h(px(68.)).border_r_0().rounded_l(px(10.)))
                .into_any_element(),
            HotPosition::BottomLeft => z
                .absolute()
                .bottom_0()
                .left_0()
                .w(px(58.))
                .h(px(34.))
                .border_l_0()
                .border_b_0()
                .rounded_bl(px(9.))
                .rounded_tr(px(10.))
                .into_any_element(),
            HotPosition::BottomCenter => div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(z.w(px(90.)).h(px(28.)).border_b_0().rounded_t(px(10.)))
                .into_any_element(),
            HotPosition::BottomRight => z
                .absolute()
                .bottom_0()
                .right_0()
                .w(px(58.))
                .h(px(34.))
                .border_r_0()
                .border_b_0()
                .rounded_br(px(9.))
                .rounded_tl(px(10.))
                .into_any_element(),
        };
        mon = mon.child(z_el);
    }

    mon.into_any_element()
}
