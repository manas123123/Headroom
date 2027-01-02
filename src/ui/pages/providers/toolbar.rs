use crate::{
    design::{ShellTokens, c},
    domain::ProviderFilter,
    state::{Action, AppState},
    ui::components::{seg_btn, seg_group, subtitle},
};
use gpui::{AnyElement, div, prelude::*, px};

pub(super) fn render_toolbar(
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

    let on_sf = on_action.clone();
    let on_sclear = on_action.clone();
    let search_focused = state.prov_search_focused;
    let search_text = if state.prov_query.is_empty() {
        if search_focused {
            "Type to filter…".to_string()
        } else {
            "Search providers…".to_string()
        }
    } else if search_focused {
        format!("{}|", state.prov_query)
    } else {
        state.prov_query.clone()
    };

    let search_box = div()
        .id("prov-search")
        .min_w(px(190.))
        .h(px(30.))
        .px(px(10.))
        .rounded(px(6.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(if search_focused { t.accent } else { t.stroke }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(c(if state.prov_query.is_empty() {
            t.text_3
        } else {
            t.text
        }))
        .cursor_pointer()
        .hover(move |s| {
            s.border_color(c(if search_focused {
                t.accent
            } else {
                t.stroke_strong
            }))
        })
        .on_click(move |_, w, cx| on_sf(Action::SetProviderSearchFocused(!search_focused), w, cx))
        .child(search_text)
        .when(!state.prov_query.is_empty(), |d| {
            d.child(
                div()
                    .id("prov-search-clear")
                    .text_color(c(t.text_3))
                    .cursor_pointer()
                    .on_click(move |_, w, cx| on_sclear(Action::ClearProviderSearch, w, cx))
                    .child("✕"),
            )
        });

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
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(search_box)
                .child(filter_bar),
        )
        .into_any_element()
}
