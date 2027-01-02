mod bento_cards;
mod heatmap_card;
mod kpi_strip;

pub use heatmap_card::clear_cache;

use crate::{
    design::{ShellTokens, c},
    domain::Page,
    state::{Action, AppState},
    ui::components::{BtnSize, BtnVariant, f_btn, f_card, page_title, subtitle},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub fn render_overview(
    state: &AppState,
    t: ShellTokens,
    content_width: f32,
    _scale_factor: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let ids = state.active_providers();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Overview", t));

    let page = div().flex().flex_col().gap(px(16.)).child(header);

    if ids.is_empty() {
        let on_browse = on_action.clone();
        return page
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
                        "Enable at least one provider to track live quotas, resets, and history.",
                        t,
                    ))
                    .child(
                        f_btn(
                            "ov-browse",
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

    page.child(kpi_strip::render_kpi_strip(state, ids, t))
        .child(bento_cards::render_bento_row(state, ids, t, on_action))
        .child(heatmap_card::render_heatmap_card(
            state,
            ids,
            t,
            content_width,
            on_action,
        ))
        .into_any_element()
}
