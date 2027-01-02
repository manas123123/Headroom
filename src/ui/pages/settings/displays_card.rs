use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::CONNECTED_DISPLAYS,
    state::{Action, AppState},
    ui::pages::settings::controls::{set_card, set_card_head, set_row},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_displays_card(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> gpui::Div {
    let ico_disp = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><rect x="2.5" y="3.5" width="15" height="10" rx="1.8" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M7.5 16.5h5M10 13.5v3" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
        hex = t.text >> 8
    );

    set_card(t)
        .flex_1()
        .child(set_card_head(ico_disp, "Displays", None, None, t))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .child(set_row(
                    "Taskbar readout",
                    display_chips("tb", &state.taskbar_displays, t, on_action, true),
                    false,
                    false,
                    t,
                ))
                .child(set_row(
                    "Hot corner",
                    display_chips("hc", &state.hot_displays, t, on_action, false),
                    true,
                    !state.hot_enabled,
                    t,
                )),
        )
}

fn display_chips(
    prefix: &'static str,
    selected: &Option<Vec<u8>>,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    is_taskbar: bool,
) -> AnyElement {
    let is_all = selected.is_none();
    let on_all = on_action.clone();
    let mut row = div().flex().items_center().gap(px(8.)).child(
        chip_btn(format!("{prefix}-all"), "All", is_all, t).on_click(move |_, w, cx| {
            on_all(
                if is_taskbar {
                    Action::SelectAllTaskbarDisplays
                } else {
                    Action::SelectAllHotDisplays
                },
                w,
                cx,
            )
        }),
    );
    for d in CONNECTED_DISPLAYS {
        let active = selected.as_ref().is_some_and(|l| l.contains(&d.id));
        let cb = on_action.clone();
        row = row.child(
            chip_btn(format!("{prefix}-{}", d.id), d.label, active, t).on_click(move |_, w, cx| {
                cb(
                    if is_taskbar {
                        Action::ToggleTaskbarDisplay(d.id)
                    } else {
                        Action::ToggleHotDisplay(d.id)
                    },
                    w,
                    cx,
                )
            }),
        );
    }
    row.into_any_element()
}

fn chip_btn(id: String, label: &'static str, active: bool, t: ShellTokens) -> gpui::Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .h(px(28.))
        .min_w(px(34.))
        .px(px(11.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .cursor_pointer()
        .when(active, |d| {
            d.bg(c(t.accent))
                .border_1()
                .border_color(c(t.accent))
                .text_color(c(t.accent_text))
        })
        .when(!active, |d| {
            d.bg(rgb_a(t.text >> 8, 0.05))
                .border_1()
                .border_color(c(t.stroke))
                .text_color(c(t.text_2))
                .hover(move |s| {
                    s.bg(rgb_a(t.text >> 8, 0.10))
                        .border_color(c(t.stroke_strong))
                        .text_color(c(t.text))
                })
        })
        .child(label)
}
