mod cycles_card;
mod data;
mod kpi_row;
mod share_card;
mod timeline_card;

pub fn clear_cache() {
    data::clear_cache();
    timeline_card::clear_cache();
}

use crate::{
    design::{ShellTokens, c, dur_ms},
    domain::{InsightsRange, Page},
    state::{Action, AppState},
    ui::{
        components::{BtnSize, BtnVariant, f_btn, f_card, page_title, seg_btn, seg_group, subtitle},
        shell::ClosingFlags,
    },
};
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px};

pub fn render_insights(
    state: &AppState,
    t: ShellTokens,
    _closing: &ClosingFlags,
    content_width: f32,
    _scale_factor: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    if state.active_providers().is_empty() {
        let on_browse = on_action.clone();
        return div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(page_title("Insights", t))
            .child(
                f_card(t)
                    .items_center()
                    .py(px(44.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No providers enabled"),
                    )
                    .child(subtitle(
                        "Enable at least one provider to explore usage patterns and cycles.",
                        t,
                    ))
                    .child(
                        f_btn(
                            "ins-browse",
                            "Browse providers",
                            BtnVariant::Accent,
                            BtnSize::Md,
                            t,
                        )
                        .on_click(move |_, w, cx| {
                            on_browse(Action::Navigate(Page::Providers), w, cx)
                        }),
                    ),
            )
            .into_any_element();
    }

    let win = state.ins_window;
    let range = state.ins_range;
    let data = data::cached_insights_data(state);

    let on_w0 = on_action.clone();
    let on_w1 = on_action.clone();
    let on_exp = on_action.clone();
    let mut range_seg = seg_group(t);
    for r in InsightsRange::ALL {
        let on_r = on_action.clone();
        range_seg = range_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("ins-r-{}", r.short_label()).into()),
                r.short_label(),
                range == r,
                t,
            )
            .on_click(move |_, w, cx| on_r(Action::InsightsSetRange(r), w, cx)),
        );
    }

    let header = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Insights", t))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(
                    seg_group(t)
                        .child(seg_btn("ins-w-0", "5h", win == 0, t).on_click(
                            move |_, w, cx| on_w0(Action::InsightsSetWindow(0), w, cx),
                        ))
                        .child(seg_btn("ins-w-1", "Weekly", win == 1, t).on_click(
                            move |_, w, cx| on_w1(Action::InsightsSetWindow(1), w, cx),
                        )),
                )
                .child(range_seg)
                .child(
                    f_btn("ins-export", "Export", BtnVariant::Default, BtnSize::Sm, t)
                        .on_click(move |_, w, cx| on_exp(Action::InsightsExportJson, w, cx)),
                ),
        );

    let kpi_row = kpi_row::render_kpi_row(state, &data, t);
    let hero_card = timeline_card::render_timeline_card(state, &data, t, content_width, on_action);
    let bottom_row = div()
        .flex()
        .gap(px(14.))
        .w_full()
        .h(px(268.))
        .flex_none()
        .child(share_card::render_share_card(&data, t, on_action))
        .child(cycles_card::render_cycles_card(state, &data, t));

    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(header)
        .child(div().child(kpi_row).with_animation(
            gpui::ElementId::Name(format!("ins-kpi-{win}-{range:?}").into()),
            Animation::new(dur_ms(220, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(0.25 + 0.75 * d).mt(px(6. * (1.0 - d))),
        ))
        .child(div().child(hero_card).with_animation(
            gpui::ElementId::Name(format!("ins-hero-{win}-{range:?}").into()),
            Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.1) / 0.9).clamp(0.0, 1.0);
                el.opacity(0.2 + 0.8 * p).mt(px(6. * (1.0 - p)))
            },
        ))
        .child(bottom_row.with_animation(
            gpui::ElementId::Name(format!("ins-bot-{win}-{range:?}").into()),
            Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.18) / 0.82).clamp(0.0, 1.0);
                el.opacity(0.2 + 0.8 * p).mt(px(6. * (1.0 - p)))
            },
        ))
        .into_any_element()
}
