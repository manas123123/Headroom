use crate::{
    design::{ShellTokens, c},
    domain::{SkinFilter, SkinId},
    state::{Action, AppState},
    surfaces::popup::{PopupOpts, render_popup},
    ui::components::zebra_well_bold,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_skins_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let skins: Vec<SkinId> = SkinId::ALL
        .into_iter()
        .filter(|&s| state.skin_filter == SkinFilter::All || s.category() == state.skin_filter)
        .collect();

    let mut strip = div()
        .id("st-skins-strip")
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(14.))
        .overflow_x_scroll()
        .pb(px(4.));
    for sk in skins {
        let active = state.skin == sk;
        let cb = on_action.clone();
        strip = strip.child(
            div()
                .id(gpui::ElementId::Name(format!("sk-{}", sk.name()).into()))
                .w(px(330.))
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
                .on_click(move |_, w, cx| cb(Action::SetSkin(sk), w, cx))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(sk.name()),
                )
                .child(
                    zebra_well_bold(t)
                        .flex_1()
                        .min_h_0()
                        .p(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(render_popup(
                            state,
                            PopupOpts {
                                skin: sk,
                                live: false,
                                interactive: false,
                                fillets: None,
                                external_fillets: false,
                                scaled: true,
                                id_prefix: "sk-prev",
                                max_width: None,
                                fill_window: false,
                                scale_override: Some(0.80),
                                theme_override: None,
                                page_override: None,
                                drag: None,
                            },
                            on_action.clone(),
                        )),
                ),
        );
    }
    strip.into_any_element()
}
