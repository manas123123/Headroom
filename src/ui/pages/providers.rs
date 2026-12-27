use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::{ConnectionState, ProviderCategory, ProviderFilter, ProviderId},
    providers::registry,
    state::{Action, AppState},
    surfaces::readout::provider_mark,
    ui::components::{
        BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn, f_card, page_title, section_lbl, seg_btn,
        seg_group, subtitle, toggle_switch,
    },
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, relative};

pub fn render_providers(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut filter_bar = seg_group(t);
    for f in ProviderFilter::ALL {
        let cb = on_action.clone();
        filter_bar = filter_bar.child(
            seg_btn(
                gpui::ElementId::Name(format!("pf-{}", f.label()).into()),
                f.label(),
                state.prov_filter == f,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetProviderFilter(f), w, cx)),
        );
    }

    let matches = |id: ProviderId| -> bool {
        let meta = registry::get(id).meta;
        let is_on = state.is_enabled(id);
        match state.prov_filter {
            ProviderFilter::All => true,
            ProviderFilter::Active => is_on,
            ProviderFilter::Available => !is_on,
            ProviderFilter::Coding => meta.category == ProviderCategory::Coding,
            ProviderFilter::Google => meta.category == ProviderCategory::Google,
            ProviderFilter::Api => meta.category == ProviderCategory::Api,
        }
    };

    let enabled: Vec<ProviderId> = state
        .active_providers()
        .iter()
        .copied()
        .filter(|&id| matches(id))
        .collect();
    let available: Vec<ProviderId> = registry::all_ids()
        .into_iter()
        .filter(|&id| !state.is_enabled(id) && matches(id))
        .collect();

    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(page_title("Providers", t))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(subtitle(
                    "Enable providers, pick auth sources, and reorder priority.",
                    t,
                ))
                .child(filter_bar),
        );

    if enabled.is_empty() && available.is_empty() {
        let cb = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(34.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No matching providers"),
                    )
                    .child(
                        f_btn(
                            "pf-reset",
                            "Reset filters",
                            BtnVariant::Default,
                            BtnSize::Sm,
                            t,
                        )
                        .on_click(move |_, w, cx| cb(Action::ResetProviderFilters, w, cx)),
                    ),
            )
            .into_any_element();
    }

    if !enabled.is_empty() {
        page = page.child(section_lbl("Enabled", t));
        let mut grid = div().flex().flex_col().gap(px(12.));
        for pair in enabled.chunks(2) {
            let mut row = div().flex().gap(px(12.)).w_full();
            for &id in pair {
                row = row.child(div().flex_1().min_w_0().child(render_enabled_card(
                    state,
                    id,
                    enabled.len() > 1,
                    t,
                    on_action,
                )));
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }
        page = page.child(grid);
    }

    if !available.is_empty() {
        page = page.child(section_lbl("Available", t));
        let mut grid = div().flex().flex_col().gap(px(10.));
        for chunk in available.chunks(3) {
            let mut row = div().flex().gap(px(10.)).w_full();
            for &id in chunk {
                let meta = registry::get(id).meta;
                let cb = on_action.clone();
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .p(px(14.))
                        .rounded(px(8.))
                        .bg(c(t.card))
                        .border_1()
                        .border_color(c(t.stroke))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .min_w_0()
                                .child(provider_mark(id, 30.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c(t.text))
                                                .truncate()
                                                .child(meta.name),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(c(t.text_3))
                                                .child(meta.category.label()),
                                        ),
                                ),
                        )
                        .child(
                            toggle_switch(
                                gpui::ElementId::Name(format!("ptog-off-{}", id.0).into()),
                                false,
                                t,
                            )
                            .on_click(move |_, w, cx| cb(Action::ToggleProvider(id), w, cx)),
                        ),
                );
            }
            for _ in chunk.len()..3 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }
        page = page.child(grid);
    }

    page.into_any_element()
}

fn render_enabled_card(
    state: &AppState,
    id: ProviderId,
    can_reorder: bool,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let meta = registry::get(id).meta;
    let conn = state.conn(id);
    let q5 = state.quota(id, 0, false);
    let bar_col = match q5.remaining {
        Some(r) if r <= state.alert_threshold => t.err,
        Some(r) if r <= 35 => t.warn,
        _ => t.accent,
    };
    let tone = match conn {
        ConnectionState::Ready => BadgeTone::Ok,
        ConnectionState::SignedOut | ConnectionState::Stale => BadgeTone::Warn,
        ConnectionState::Error | ConnectionState::Outage => BadgeTone::Err,
        ConnectionState::Checking => BadgeTone::Neutral,
    };

    let on_tog = on_action.clone();
    let on_up = on_action.clone();
    let on_dn = on_action.clone();
    let on_src = on_action.clone();
    let on_guide = on_action.clone();
    let on_dash = on_action.clone();
    let on_act = on_action.clone();
    let menu_open = state.open_src_menu == Some(id);

    let mut foot_right = div().flex().items_center().gap(px(4.)).child(
        f_btn(
            gpui::ElementId::Name(format!("pguide-{}", id.0).into()),
            "Guide",
            BtnVariant::Ghost,
            BtnSize::Sm,
            t,
        )
        .on_click(move |_, w, cx| on_guide(Action::OpenAuthGuide(id), w, cx)),
    );
    if let Some(act_lbl) = conn.action_label() {
        let var = if matches!(conn, ConnectionState::SignedOut | ConnectionState::Error) {
            BtnVariant::Accent
        } else {
            BtnVariant::Default
        };
        foot_right = foot_right.child(
            f_btn(
                gpui::ElementId::Name(format!("pact-{}", id.0).into()),
                act_lbl,
                var,
                BtnSize::Sm,
                t,
            )
            .on_click(move |_, w, cx| on_act(Action::ProviderAction(id), w, cx)),
        );
    }
    foot_right = foot_right.child(
        f_btn(
            gpui::ElementId::Name(format!("pdash-{}", id.0).into()),
            "↗",
            BtnVariant::Ghost,
            BtnSize::Sm,
            t,
        )
        .on_click(move |_, w, cx| on_dash(Action::OpenDashboard(id), w, cx)),
    );

    let mut src_area = div().relative().child(
        f_btn(
            gpui::ElementId::Name(format!("psrc-btn-{}", id.0).into()),
            format!("{} ▾", state.source_label(id)),
            BtnVariant::Default,
            BtnSize::Sm,
            t,
        )
        .on_click(move |_, w, cx| on_src(Action::ToggleSourceMenu(id), w, cx)),
    );
    if menu_open {
        let mut menu = div()
            .absolute()
            .top(px(30.))
            .left_0()
            .min_w(px(148.))
            .p(px(4.))
            .rounded(px(7.))
            .bg(c(t.card))
            .border_1()
            .border_color(c(t.stroke_strong))
            .flex()
            .flex_col()
            .gap(px(1.));
        let cur_idx = state.sources[id.0];
        for (si, &src) in meta.sources.iter().enumerate() {
            let cb = on_action.clone();
            let active = si == cur_idx;
            menu = menu.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("psrc-opt-{}-{si}", id.0).into(),
                    ))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(5.))
                    .text_size(px(11.5))
                    .cursor_pointer()
                    .when(active, |d| d.bg(c(t.accent_soft)).text_color(c(t.text)))
                    .when(!active, |d| d.text_color(c(t.text_2)))
                    .hover(move |s| s.bg(c(t.card_hover)).text_color(c(t.text)))
                    .on_click(move |_, w, cx| cb(Action::PickSource { id, source_idx: si }, w, cx))
                    .child(src)
                    .when(active, |d| {
                        d.child(div().text_color(c(t.accent)).child("✓"))
                    }),
            );
        }
        src_area = src_area.child(menu);
    }

    f_card(t)
        .gap(px(11.))
        .p(px(15.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .min_w_0()
                        .child(provider_mark(id, 30.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(meta.name),
                                )
                                .child(badge_sm(conn.label(), tone, true, t)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when(can_reorder, |d| {
                            d.child(
                                f_btn(
                                    gpui::ElementId::Name(format!("pup-{}", id.0).into()),
                                    "←",
                                    BtnVariant::Ghost,
                                    BtnSize::Sm,
                                    t,
                                )
                                .on_click(move |_, w, cx| {
                                    on_up(Action::MoveProvider { id, delta: -1 }, w, cx)
                                }),
                            )
                            .child(
                                f_btn(
                                    gpui::ElementId::Name(format!("pdn-{}", id.0).into()),
                                    "→",
                                    BtnVariant::Ghost,
                                    BtnSize::Sm,
                                    t,
                                )
                                .on_click(move |_, w, cx| {
                                    on_dn(Action::MoveProvider { id, delta: 1 }, w, cx)
                                }),
                            )
                        })
                        .child(
                            toggle_switch(
                                gpui::ElementId::Name(format!("ptog-on-{}", id.0).into()),
                                true,
                                t,
                            )
                            .on_click(move |_, w, cx| on_tog(Action::ToggleProvider(id), w, cx)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .h(px(6.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.14))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(f32::from(q5.remaining.unwrap_or(0)) / 100.0))
                                .rounded_full()
                                .bg(c(bar_col)),
                        ),
                )
                .child(
                    div()
                        .w(px(34.))
                        .flex()
                        .justify_end()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text_2))
                        .child(q5.fmt_pct(state.show_used)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .pt(px(8.))
                .border_t_1()
                .border_color(c(t.stroke))
                .child(src_area)
                .child(foot_right),
        )
        .into_any_element()
}
