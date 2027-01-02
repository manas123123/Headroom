use crate::{
    design::{ShellTokens, c, dur_ms, rgb_a},
    providers::registry,
    state::AppState,
    surfaces::readout::provider_mark_for_bg,
    ui::{
        components::f_card,
        pages::insights::data::{InsightsData, TIMELINE_STEPS, format_ago},
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px,
    relative, rgb,
};

pub(super) fn render_cycles_card(
    state: &AppState,
    data: &InsightsData,
    t: ShellTokens,
) -> AnyElement {
    let win = state.ins_window;
    let range = state.ins_range;
    let mut cyc_list = div()
        .id("ins-cyc-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.));

    for (ci, ce) in data.recent_cycles.iter().enumerate() {
        let meta = registry::get(ce.id).meta;
        let when_str = if ce.is_current {
            "Now".to_string()
        } else {
            format_ago(range, 1.0 - ce.end_idx as f32 / TIMELINE_STEPS as f32)
        };
        let bar_col = if ce.hits_zero {
            c(t.err)
        } else if ce.used >= 60 {
            rgb(ce.col)
        } else {
            rgb_a(t.text >> 8, 0.34)
        };
        let (tag_lbl, tag_fg, tag_bg) = if ce.hits_zero {
            ("Hit cap", c(t.err), rgb_a(t.err >> 8, 0.15))
        } else if ce.used >= 65 {
            ("Optimal", c(t.ok), rgb_a(t.ok >> 8, 0.13))
        } else {
            ("Spare", c(t.text_3), rgb_a(t.text >> 8, 0.07))
        };
        cyc_list = cyc_list.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(9.))
                .bg(rgb_a(t.text >> 8, 0.03))
                .border_1()
                .border_color(c(t.stroke))
                .hover(move |s| {
                    s.border_color(c(t.stroke_strong))
                        .bg(rgb_a(t.text >> 8, 0.055))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w(px(128.))
                        .flex_none()
                        .child(provider_mark_for_bg(ce.id, 18., t.is_light()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(meta.short),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(c(t.text_3))
                                        .child(if ce.hits_zero && ce.wait_min > 0 {
                                            format!("{when_str} · {}m wait", ce.wait_min)
                                        } else {
                                            when_str
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.08))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(bar_col)
                                .with_animation(
                                    gpui::ElementId::Name(
                                        format!("ins-cb-{win}-{range:?}-{ci}").into(),
                                    ),
                                    Animation::new(dur_ms(320, state.reduced_motion))
                                        .with_easing(ease_out_quint()),
                                    {
                                        let target = (f32::from(ce.used) / 100.0).max(0.04);
                                        move |el, d| el.w(relative(target * d))
                                    },
                                ),
                        ),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("{}%", ce.used)),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(tag_bg)
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tag_fg)
                        .whitespace_nowrap()
                        .child(tag_lbl),
                ),
        );
    }

    f_card(t)
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Recent Cycles"),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(if data.cap_hits_in_log > 0 {
                            rgb_a(t.err >> 8, 0.13)
                        } else {
                            rgb_a(t.ok >> 8, 0.11)
                        })
                        .text_size(px(10.5))
                        .text_color(c(if data.cap_hits_in_log > 0 {
                            t.err
                        } else {
                            t.ok
                        }))
                        .child(if data.cap_hits_in_log > 0 {
                            format!("{} hit cap", data.cap_hits_in_log)
                        } else {
                            "No cap hits".to_string()
                        }),
                ),
        )
        .child(if data.tl_empty || data.recent_cycles.is_empty() {
            div()
                .flex_1()
                .min_h(px(140.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(c(t.text_3))
                .child("No completed cycles yet.")
                .into_any_element()
        } else {
            cyc_list.into_any_element()
        })
        .into_any_element()
}
