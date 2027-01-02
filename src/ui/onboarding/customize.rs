use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::{SkinId, ThemeId},
    state::{Action, AppState},
    surfaces::popup::{PopupOpts, render_popup},
    ui::components::{seg_btn, seg_group, toggle_switch},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_customize(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut th_group = seg_group(t);
    for (tid, lbl) in [
        (ThemeId::Obs, "Obsidian"),
        (ThemeId::Mono, "Mono"),
        (ThemeId::Nord, "Nord"),
        (ThemeId::Paper, "Paper"),
    ] {
        let cb = on_action.clone();
        th_group = th_group.child(
            seg_btn(
                gpui::ElementId::Name(format!("ob-th-{lbl}").into()),
                lbl,
                state.theme_id == tid,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetTheme(tid), w, cx)),
        );
    }

    let mut sk_group = seg_group(t);
    for (sid, lbl) in [
        (SkinId::Inline, "Classic"),
        (SkinId::Dots, "Dots"),
        (SkinId::Lines, "Lines"),
        (SkinId::NumeralsCompact, "Type"),
    ] {
        let cb = on_action.clone();
        sk_group = sk_group.child(
            seg_btn(
                gpui::ElementId::Name(format!("ob-sk-{lbl}").into()),
                lbl,
                state.skin == sid,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetSkin(sid), w, cx)),
        );
    }

    let on_hot = on_action.clone();
    let controls = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text_2))
                        .child("Theme"),
                )
                .child(th_group),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text_2))
                        .child("Popup skin"),
                )
                .child(sk_group),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(8.))
                .border_t_1()
                .border_color(c(t.stroke))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(c(t.text))
                        .child("Enable hot-corner popup"),
                )
                .child(
                    toggle_switch("ob-hot", state.hot_enabled, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_hot(Action::ToggleHotCorner, w, cx)),
                ),
        );

    let preview = div()
        .w(px(270.))
        .flex_none()
        .p(px(14.))
        .rounded(px(12.))
        .bg(rgb_a(0x000000, 0.25))
        .border_1()
        .border_color(c(t.stroke))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(render_popup(
            state,
            PopupOpts {
                skin: state.skin,
                live: false,
                interactive: false,
                fillets: None,
                external_fillets: false,
                scaled: true,
                id_prefix: "ob-prev",
                max_width: Some(242.),
                fill_window: false,
                scale_override: Some(0.82),
                theme_override: None,
                page_override: None,
                drag: None,
            },
            on_action.clone(),
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child("Make it yours"),
        )
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(18.))
                .child(controls)
                .child(preview),
        )
        .into_any_element()
}
