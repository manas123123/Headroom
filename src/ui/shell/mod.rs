mod dispatch;
mod overlays;
mod sidebar;
mod titlebar;

use crate::{
    design::{FONT_UI, MS_PAGE_ENTER, ShellTokens, c, dur_ms, rgb_a},
    domain::{Page, PopupMode},
    state::{Action, AppState, ToastMessage},
    ui::{
        drag_flip::DragFlipController,
        pages::{
            insights::render_insights, overview::render_overview, providers::render_providers,
            settings::render_settings, studio::render_studio,
        },
    },
};
use gpui::{
    Animation, AnimationExt, Context, Render, Window, div, ease_out_quint, prelude::*, px,
};

#[derive(Clone, Default)]
pub struct ClosingFlags {
    pub src_menu: Option<crate::domain::ProviderId>,
    pub ins_customize: bool,
    pub hot_panel: bool,
    pub alert_panel: bool,
    pub notice: Option<String>,
}

pub type SyncTrayCb = Box<dyn Fn(&AppState, &mut gpui::App) + 'static>;
pub type HideOrQuitCb = Box<dyn Fn(bool, &mut gpui::App) + 'static>;
pub type DesktopPopupCb = Box<dyn Fn(PopupMode, &mut gpui::App) + 'static>;

pub struct HeadroomApp {
    pub state: AppState,
    pub focus_handle: gpui::FocusHandle,
    pub prov_drag: DragFlipController,
    pub studio_drag: DragFlipController,
    pub main_scroll: gpui::ScrollHandle,
    pub popup_closing: bool,
    pub toast_closing: Option<ToastMessage>,
    pub closing: ClosingFlags,
    pub on_sync_tray: Option<SyncTrayCb>,
    pub on_hide_or_quit: Option<HideOrQuitCb>,
    pub on_desktop_popup: Option<DesktopPopupCb>,
}

impl HeadroomApp {
    pub fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        Self {
            state,
            focus_handle: cx.focus_handle(),
            prov_drag: DragFlipController::new(),
            studio_drag: DragFlipController::new(),
            main_scroll: gpui::ScrollHandle::new(),
            popup_closing: false,
            toast_closing: None,
            closing: ClosingFlags::default(),
            on_sync_tray: None,
            on_hide_or_quit: None,
            on_desktop_popup: None,
        }
    }

    pub fn sync_tray_now(&self, cx: &mut gpui::App) {
        if let Some(f) = &self.on_sync_tray {
            f(&self.state, cx);
        }
    }
}

impl Render for HeadroomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(windows)]
        if crate::tray::is_window_hidden_or_minimized(window) {
            return div().into_any_element();
        }
        let t = ShellTokens::for_polarity(self.state.shell);
        let entity = cx.entity();
        let on_action = move |act: Action, w: &mut Window, cx: &mut gpui::App| {
            entity.update(cx, |this, cx| this.dispatch(act, w, cx));
        };

        let collapsed = self.state.sidebar_collapsed;
        let sidebar = sidebar::render_sidebar(&self.state, window, t, &on_action);
        let title_bar = titlebar::render_titlebar(window, t, &on_action);

        let sidebar_w = if collapsed { 58. } else { 204. };
        let viewport_w = f32::from(window.viewport_size().width);
        let viewport_h = f32::from(window.viewport_size().height) - 40.;
        let content_width = (viewport_w - sidebar_w - 64.).clamp(320., 1320.);
        let scale_factor = window.scale_factor();
        let center_page = matches!(
            self.state.page,
            Page::Overview | Page::Insights | Page::Studio | Page::Settings
        );
        let page_el = match self.state.page {
            Page::Overview => {
                render_overview(&self.state, t, content_width, scale_factor, &on_action)
            }
            Page::Insights => render_insights(
                &self.state,
                t,
                &self.closing,
                content_width,
                scale_factor,
                &on_action,
            ),
            Page::Providers => {
                let entity_drop = cx.entity();
                let on_drop_commit = move |_: &mut Window, cx: &mut gpui::App| {
                    entity_drop.update(cx, |this, cx| this.sync_tray_now(cx));
                };
                render_providers(
                    &self.state,
                    t,
                    &self.closing,
                    content_width,
                    &self.prov_drag,
                    &self.main_scroll,
                    &on_action,
                    on_drop_commit,
                )
            }
            Page::Studio => {
                let entity_drop = cx.entity();
                let on_drop_commit = move |_: &mut Window, cx: &mut gpui::App| {
                    entity_drop.update(cx, |this, cx| this.sync_tray_now(cx));
                };
                render_studio(
                    &self.state,
                    t,
                    &self.studio_drag,
                    &self.main_scroll,
                    &on_action,
                    on_drop_commit,
                )
            }
            Page::Settings => render_settings(&self.state, t, &self.closing, &on_action),
        };

        let mut inner = div()
            .w_full()
            .max_w(px(1320.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(16.))
            .when(center_page, |d| {
                d.min_h(px((viewport_h - 44.).max(560.))).justify_center()
            });
        if let Some(notice) = overlays::render_notice(
            &self.state,
            self.closing.notice.as_deref(),
            t,
            &on_action,
        ) {
            inner = inner.child(notice);
        }
        inner = inner.child(
            div().child(page_el).with_animation(
                gpui::ElementId::Name(format!("page-enter-{}", self.state.page.label()).into()),
                Animation::new(dur_ms(MS_PAGE_ENTER, self.state.reduced_motion))
                    .with_easing(ease_out_quint()),
                |el, d| el.opacity(0.25 + 0.75 * d).mt(px(8. * (1.0 - d))),
            ),
        );
        if center_page {
            inner = inner.child(div().h(px(46.)).flex_none());
        }

        let content_pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c(t.layer))
            .rounded_tl(px(10.))
            .border_t_1()
            .border_l_1()
            .border_color(c(t.stroke))
            .flex()
            .flex_col()
            .child(title_bar)
            .child(
                div()
                    .id("main-scroll")
                    .track_scroll(&self.main_scroll)
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(!center_page, |d| d.overflow_y_scroll())
                    .when(center_page, |d| d.overflow_hidden())
                    .px(px(32.))
                    .pt(px(12.))
                    .pb(px(32.))
                    .child(inner),
            );

        let on_key = on_action.clone();
        let prov_drag_key = self.prov_drag.clone();
        let studio_drag_key = self.studio_drag.clone();
        let is_any_card_dragging = (self.state.page == Page::Providers
            && self.prov_drag.is_dragging())
            || (self.state.page == Page::Studio && self.studio_drag.is_dragging());
        let popup_open = self.state.popup_open;
        let src_menu_open = self.state.open_src_menu.is_some();
        let ins_cust_open = self.state.ins_customize_open;
        let modal_open = self.state.active_modal.is_some();
        let rec_hotkey = self.state.recording_hotkey;
        let prov_search = self.state.page == Page::Providers && self.state.prov_search_focused;
        let cur_query = self.state.prov_query.clone();

        let mut root = div()
            .relative()
            .size_full()
            .when(is_any_card_dragging, |d| d.cursor_grabbing())
            .track_focus(&self.focus_handle)
            .on_key_down(move |ev, w, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "escape" {
                    if prov_drag_key.is_dragging() {
                        if let Some(orig) = prov_drag_key.cancel_drag(std::time::Instant::now()) {
                            let restore: Vec<_> =
                                orig.into_iter().map(crate::domain::ProviderId).collect();
                            #[cfg(windows)]
                            crate::tray::mark_drag_active_ms(260);
                            on_key(Action::RestoreProviderOrder(restore), w, cx);
                        }
                    } else if studio_drag_key.is_dragging() {
                        if let Some(orig) = studio_drag_key.cancel_drag(std::time::Instant::now()) {
                            let restore: Vec<_> =
                                orig.into_iter().map(crate::domain::ProviderId).collect();
                            #[cfg(windows)]
                            crate::tray::mark_drag_active_ms(260);
                            on_key(Action::RestoreProviderOrder(restore), w, cx);
                        }
                    } else if rec_hotkey {
                        on_key(Action::CancelRecordHotkey, w, cx);
                    } else if modal_open {
                        on_key(Action::CancelModal, w, cx);
                    } else if popup_open {
                        on_key(Action::ClosePopup, w, cx);
                    } else if src_menu_open {
                        on_key(Action::CloseSourceMenu, w, cx);
                    } else if ins_cust_open {
                        on_key(Action::InsightsToggleCustomize, w, cx);
                    } else if prov_search {
                        on_key(Action::SetProviderSearchFocused(false), w, cx);
                    }
                    return;
                }
                if rec_hotkey && !matches!(key, "control" | "shift" | "alt" | "platform") {
                    let mut parts = Vec::new();
                    if ev.keystroke.modifiers.control {
                        parts.push("Ctrl".to_string());
                    }
                    if ev.keystroke.modifiers.alt {
                        parts.push("Alt".to_string());
                    }
                    if ev.keystroke.modifiers.shift {
                        parts.push("Shift".to_string());
                    }
                    let k = if key.len() == 1 {
                        key.to_ascii_uppercase()
                    } else {
                        let mut chars = key.chars();
                        match chars.next() {
                            Some(f) => f.to_ascii_uppercase().to_string() + chars.as_str(),
                            None => key.to_string(),
                        }
                    };
                    parts.push(k);
                    on_key(Action::SetHotkey(parts.join("+")), w, cx);
                    return;
                }
                if prov_search {
                    if key == "backspace" {
                        let mut q = cur_query.clone();
                        q.pop();
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key == "space" {
                        let mut q = cur_query.clone();
                        q.push(' ');
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key == "enter" {
                        on_key(Action::SetProviderSearchFocused(false), w, cx);
                    } else if let Some(ch) = &ev.keystroke.key_char
                        && !ev.keystroke.modifiers.control
                        && !ev.keystroke.modifiers.alt
                        && !ch.chars().any(|c| c.is_control())
                    {
                        let mut q = cur_query.clone();
                        q.push_str(ch);
                        on_key(Action::SetProviderQuery(q), w, cx);
                    } else if key.len() == 1
                        && !ev.keystroke.modifiers.control
                        && !ev.keystroke.modifiers.alt
                    {
                        let mut q = cur_query.clone();
                        q.push_str(key);
                        on_key(Action::SetProviderQuery(q), w, cx);
                    }
                }
            })
            .bg(c(t.mica))
            .text_color(c(t.text))
            .font_family(FONT_UI)
            .text_size(px(13.5))
            .flex()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(480.))
                    .bg(gpui::linear_gradient(
                        180.0,
                        gpui::linear_color_stop(
                            rgb_a(
                                if t.is_light() { 0x0067c0 } else { 0xffffff },
                                if t.is_light() { 0.055 } else { 0.042 },
                            ),
                            0.0,
                        ),
                        gpui::linear_color_stop(
                            rgb_a(if t.is_light() { 0x0067c0 } else { 0xffffff }, 0.0),
                            1.0,
                        ),
                    )),
            )
            .child(sidebar)
            .child(content_pane);

        // Floating Providers / Studio drag ghost overlay (root-level non-interactive layer)
        if self.state.page == Page::Providers
            && let Some(ghost) = self
                .prov_drag
                .ghost_render_info(std::time::Instant::now(), window.viewport_size())
        {
            root = root.child(crate::ui::pages::providers::render_provider_drag_ghost(
                &self.state,
                ghost,
                t,
            ));
        } else if self.state.page == Page::Studio
            && let Some(ghost) = self
                .studio_drag
                .ghost_render_info(std::time::Instant::now(), window.viewport_size())
        {
            root = root.child(crate::surfaces::popup::render_popup_card_drag_ghost(
                &self.state,
                ghost,
                crate::ui::pages::studio::studio_stage_scale(&self.state),
            ));
        }

        if self.state.popup_open {
            for el in overlays::render_popup_overlay(&self.state, self.popup_closing, &on_action) {
                root = root.child(el);
            }
        }
        if let Some(modal) = self.state.active_modal {
            root = root.child(overlays::render_modal(
                modal,
                self.state.reduced_motion,
                t,
                &on_action,
            ));
        }
        if let Some(toast) = overlays::render_toast(
            &self.state,
            self.toast_closing.as_ref(),
            t,
            &on_action,
        ) {
            root = root.child(toast);
        }
        if self.state.onboarding_open {
            root = root.child(crate::ui::onboarding::render_onboarding(
                &self.state,
                t,
                &on_action,
            ));
        }
        if let Some(handles) = titlebar::render_top_resize_handles(window) {
            root = root.child(handles);
        }

        root.into_any_element()
    }
}
