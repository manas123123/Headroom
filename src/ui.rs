use crate::{meters, model::*, theme::*};
use gpui::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, Div, FocusHandle, FontWeight,
    MouseButton, Render, SharedString, Stateful, Window, div, ease_out_quint, point, prelude::*,
    px, quadratic, relative, rgb, rgba,
};
use std::time::Duration;

#[derive(Clone, Copy)]
enum Command {
    Page(Page),
    ShowDesktopSkin,
    Tab(Tab),
    ToggleScenarioPicker,
    Scenario(Scenario),
    Skin(Skin),
    Readout(Readout),
    Defaults,
    ToggleProvider(usize),
    Move(usize, bool),
    Connect(usize),
    FinishConnect(usize),
    BackSetup,
    FirstRun,
    TrayOnly(bool),
    HoverOpen,
    Hot,
    Corner(Corner),
    Delay(u64),
    Display(bool),
    Launch,
    Reduced,
    Refresh(u8),
    Retention(u8),
    RecordHistory,
    AskClear,
    Clear,
    CancelClear,
    History(usize, QuotaWindow),
    Provider(usize),
    Window(QuotaWindow),
    Range(Range),
    Trigger(Source),
    Context(Source),
    Overflow,
    Dismiss,
    Outside,
    RefreshNow,
    Quit,
    Relaunch,
}

pub struct Preview {
    s: State,
    full_window: bool,
    tray_popup: bool,
    root_focus: FocusHandle,
    taskbar_focus: FocusHandle,
    tray_focus: FocusHandle,
    hot_focus: FocusHandle,
    overflow_focus: FocusHandle,
    menu_focus: FocusHandle,
    closing: Option<Popup>,
    tip: Option<Source>,
    hovered: Option<Source>,
    inside_popup: bool,
    hover_ticket: u64,
    close_ticket: u64,
    connect_ticket: [u64; 2],
    animation_id: u64,
    initialized: bool,
}
impl Preview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            s: State {
                reduced_motion: system_prefers_reduced_motion(),
                ..State::default()
            },
            tray_popup: false,
            full_window: false,
            root_focus: cx.focus_handle(),
            taskbar_focus: cx.focus_handle(),
            tray_focus: cx.focus_handle(),
            hot_focus: cx.focus_handle(),
            overflow_focus: cx.focus_handle(),
            menu_focus: cx.focus_handle(),
            closing: None,
            tip: None,
            hovered: None,
            inside_popup: false,
            hover_ticket: 0,
            close_ticket: 0,
            connect_ticket: [0; 2],
            animation_id: 0,
            initialized: false,
        }
    }
    #[cfg(windows)]
    pub fn new_tray_popup(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut preview = Self::new(cx);
        preview.tray_popup = true;
        cx.observe_global::<crate::tray::TrayState>(|_, cx| cx.notify())
            .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.dismiss_tray_popup(window, cx);
            }
        })
        .detach();
        preview
    }
    #[cfg(windows)]
    pub fn new_full_window(settings: bool, cx: &mut Context<Self>) -> Self {
        let mut preview = Self::new(cx);
        preview.full_window = true;
        preview.s = cx.global::<crate::tray::TrayState>().0.clone();
        preview.select_full_page(settings, cx);
        preview
    }
    #[cfg(windows)]
    pub fn select_full_page(&mut self, settings: bool, cx: &mut Context<Self>) {
        self.s.open_page(if settings {
            Page::Settings
        } else {
            Page::Desktop
        });
        if settings {
            self.s.tab = Tab::Providers;
        }
        cx.notify();
    }
    #[cfg(windows)]
    fn dismiss_tray_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::tray::hide_popup(window);
        self.s.menu = None;
        self.root_focus.focus(window);
        cx.notify();
    }
    fn source_focus(&self, source: Source) -> &FocusHandle {
        match source {
            Source::Taskbar => &self.taskbar_focus,
            Source::Tray => &self.tray_focus,
            Source::Hot => &self.hot_focus,
        }
    }
    fn invalidate_hover(&mut self) {
        self.hover_ticket += 1;
        self.close_ticket += 1;
        self.tip = None;
        self.hovered = None;
        self.inside_popup = false;
    }
    fn open_popup(&mut self, source: Source, hover: bool) {
        self.closing = None;
        self.close_ticket += 1;
        self.tip = None;
        self.inside_popup = false;
        self.s.panel_open(source, hover);
        self.animation_id += 1;
    }
    fn dismiss(&mut self, restore_focus: Option<&mut Window>, cx: &mut Context<Self>) {
        self.s.menu = None;
        self.tip = None;
        self.hover_ticket += 1;
        if let Some(p) = self.s.popup.take() {
            if let Some(window) = restore_focus {
                self.source_focus(p.source).focus(window);
            }
            if !self.s.reduced_motion {
                self.closing = Some(p);
                self.animation_id += 1;
                self.close_ticket += 1;
                let ticket = self.animation_id;
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(115))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.animation_id == ticket {
                            this.closing = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            } else {
                self.closing = None;
            }
        }
        cx.notify();
    }
    fn hover_trigger(&mut self, source: Source, enter: bool, cx: &mut Context<Self>) {
        if self.s.page != Page::Desktop || !self.s.running {
            return;
        }
        if enter {
            self.hovered = Some(source);
            self.hover_ticket += 1;
            if self.s.popup.is_some_and(|popup| popup.source == source) {
                self.close_ticket += 1;
            }
            let ticket = self.hover_ticket;
            let opens = self.s.can_hover_open(source);
            let delay = if source == Source::Hot {
                self.s.delay_ms
            } else if opens {
                350
            } else {
                500
            };
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.hover_ticket != ticket
                        || this.hovered != Some(source)
                        || this.s.page != Page::Desktop
                    {
                        return;
                    }
                    if opens && this.s.can_hover_open(source) {
                        this.open_popup(source, true);
                    } else if this.s.popup.is_none() && this.s.menu.is_none() {
                        this.tip = Some(source);
                    }
                    cx.notify();
                });
            })
            .detach();
        } else if self.hovered == Some(source) {
            self.hovered = None;
            self.hover_ticket += 1;
            self.tip = None;
            if self.s.popup.is_some_and(|popup| popup.source == source) {
                self.schedule_hover_close(cx);
            }
            cx.notify();
        }
    }
    fn schedule_hover_close(&mut self, cx: &mut Context<Self>) {
        if !self.s.popup.is_some_and(|p| p.hover) {
            return;
        }
        self.close_ticket += 1;
        let ticket = self.close_ticket;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(270))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.close_ticket == ticket
                    && !this.inside_popup
                    && this
                        .s
                        .popup
                        .is_some_and(|p| p.hover && this.hovered != Some(p.source))
                {
                    this.dismiss(None, cx);
                }
            });
        })
        .detach();
    }
    fn check_connection(&mut self, id: usize, cx: &mut Context<Self>) {
        if id > 1 || !self.s.enabled[id] {
            return;
        }
        self.s.connections[id] = Connection::Checking;
        self.connect_ticket[id] += 1;
        let ticket = self.connect_ticket[id];
        let failed = self.s.scenario == Scenario::RetryFailure;
        self.s.revision += 1;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.connect_ticket[id] != ticket || !this.s.enabled[id] {
                    return;
                }
                this.s.connections[id] = if failed {
                    Connection::Error
                } else {
                    Connection::Ready
                };
                this.s.revision += 1;
                this.s.notice = Some(format!(
                    "{}: {} (sample).",
                    PROVIDERS[id].name,
                    if failed { "check failed" } else { "connected" }
                ));
                #[cfg(windows)]
                if this.full_window {
                    cx.set_global(crate::tray::TrayState(this.s.clone()));
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn apply(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        if self.tray_popup && matches!(command, Command::Page(Page::Settings)) {
            self.dismiss_tray_popup(window, cx);
            let _ = crate::tray::open_full_window(true, cx);
            return;
        }
        match command {
            Command::Page(page) => {
                self.invalidate_hover();
                self.closing = None;
                self.s.open_page(page);
                self.root_focus.focus(window);
            }
            Command::ShowDesktopSkin => {
                self.invalidate_hover();
                self.s.open_page(Page::Desktop);
                self.s.running = true;
                self.open_popup(
                    if self.s.tray_only || self.s.providers().is_empty() {
                        Source::Tray
                    } else {
                        Source::Taskbar
                    },
                    false,
                );
                self.root_focus.focus(window);
            }
            Command::Tab(tab) => {
                if self.full_window {
                    self.s.open_page(Page::Settings);
                }
                self.s.tab = tab;
                self.s.confirm_clear = false;
            }
            Command::ToggleScenarioPicker => self.s.scenario_picker = !self.s.scenario_picker,
            Command::Scenario(s) => {
                self.invalidate_hover();
                self.closing = None;
                self.connect_ticket[0] += 1;
                self.connect_ticket[1] += 1;
                self.s.set_scenario(s);
                if self.s.page == Page::Desktop && self.s.running {
                    self.open_popup(
                        if self.s.tray_only || self.s.providers().is_empty() {
                            Source::Tray
                        } else {
                            Source::Taskbar
                        },
                        false,
                    );
                }
            }
            Command::Skin(s) => {
                self.s.skin = s;
                self.s.revision += 1;
            }
            Command::Readout(r) => self.s.readout = r,
            Command::Defaults => {
                self.s.skin = Skin::Inline;
                self.s.readout = Readout::Rings;
                self.s.notice = Some("Default appearance restored.".into());
            }
            Command::ToggleProvider(id) => {
                self.connect_ticket[id] += 1;
                self.s.toggle_provider(id);
                if self.s.enabled[id] && self.s.connections[id] == Connection::Checking {
                    self.s.connections[id] = Connection::SignedOut;
                }
            }
            Command::Move(id, up) => self.s.move_provider(id, up),
            Command::Connect(id) => {
                if id < 2 {
                    match self.s.connection(id) {
                        Connection::Missing | Connection::SignedOut => {
                            self.s.open_page(Page::Setup);
                            self.s.setup_provider = Some(id);
                            self.closing = None;
                            self.invalidate_hover();
                        }
                        Connection::Checking | Connection::Ready => {}
                        _ => self.check_connection(id, cx),
                    }
                }
            }
            Command::FinishConnect(id) => {
                self.s.setup_provider = None;
                self.check_connection(id, cx);
            }
            Command::BackSetup => self.s.setup_provider = None,
            Command::FirstRun => {
                self.s.set_scenario(Scenario::Missing);
                self.s.connections[1] = Connection::SignedOut;
            }
            Command::TrayOnly(v) => {
                self.s.tray_only = v;
                self.s.normalize_selection();
            }
            Command::HoverOpen => self.s.hover_open = !self.s.hover_open,
            Command::Hot => {
                self.s.toggle_hot();
                self.invalidate_hover();
            }
            Command::Corner(c) => self.s.corner = c,
            Command::Delay(d) => self.s.delay_ms = d,
            Command::Display(v) => self.s.second_display = v,
            Command::Launch => self.s.launch = !self.s.launch,
            Command::Reduced => {
                self.s.reduced_motion = !self.s.reduced_motion;
                if self.s.reduced_motion {
                    self.closing = None;
                }
            }
            Command::Refresh(n) => self.s.refresh_minutes = n,
            Command::Retention(n) => self.s.retention_days = n,
            Command::RecordHistory => self.s.record_history = !self.s.record_history,
            Command::AskClear => self.s.confirm_clear = true,
            Command::CancelClear => self.s.confirm_clear = false,
            Command::Clear => self.s.clear_history(),
            Command::History(id, w) => {
                self.s.show_history(id, w);
                self.closing = None;
                self.invalidate_hover();
                self.root_focus.focus(window);
            }
            Command::Provider(id) => {
                self.s.provider = id;
                self.s.revision += 1;
            }
            Command::Window(w) => {
                self.s.window = w;
                self.s.revision += 1;
            }
            Command::Range(r) => {
                self.s.range = r;
                self.s.revision += 1;
            }
            Command::Trigger(source) => {
                self.hover_ticket += 1;
                self.tip = None;
                if self.s.popup.is_some_and(|p| p.source == source && !p.hover) {
                    self.dismiss(Some(window), cx);
                } else {
                    self.open_popup(source, false);
                    self.overflow_focus.focus(window);
                }
            }
            Command::Context(source) => {
                self.invalidate_hover();
                self.s.popup = None;
                self.closing = None;
                self.s.menu = Some(Menu::Trigger(source));
                self.menu_focus.focus(window);
            }
            Command::Overflow => {
                if self.s.menu == Some(Menu::Overflow) {
                    self.s.menu = None;
                    self.overflow_focus.focus(window);
                } else {
                    self.s.menu = Some(Menu::Overflow);
                    if let Some(popup) = &mut self.s.popup {
                        popup.hover = false;
                    }
                    self.menu_focus.focus(window);
                }
            }
            Command::Dismiss => {
                if self.s.scenario_picker {
                    self.s.scenario_picker = false;
                } else if let Some(menu) = self.s.menu.take() {
                    match menu {
                        Menu::Overflow => self.overflow_focus.focus(window),
                        Menu::Trigger(source) => self.source_focus(source).focus(window),
                    }
                } else if self.s.confirm_clear {
                    self.s.confirm_clear = false;
                } else {
                    self.dismiss(Some(window), cx);
                }
            }
            Command::Outside => {
                self.s.scenario_picker = false;
                self.dismiss(None, cx);
            }
            Command::RefreshNow => {
                match self.s.menu.take() {
                    Some(Menu::Overflow) => self.overflow_focus.focus(window),
                    Some(Menu::Trigger(source)) => self.source_focus(source).focus(window),
                    None => {}
                }
                self.s.revision += 1;
                let enabled = self.s.providers();
                for id in enabled.iter().copied().filter(|&id| id < 2) {
                    if matches!(self.s.connection(id), Connection::Error | Connection::Stale) {
                        self.check_connection(id, cx);
                    }
                }
                self.s.notice = Some("Sample refresh requested. No provider was contacted.".into());
            }
            Command::Quit => {
                self.s.running = false;
                self.s.popup = None;
                self.s.menu = None;
                self.closing = None;
                self.invalidate_hover();
            }
            Command::Relaunch => {
                self.s.running = true;
                self.open_popup(
                    if self.s.tray_only || self.s.providers().is_empty() {
                        Source::Tray
                    } else {
                        Source::Taskbar
                    },
                    false,
                );
            }
        }
        #[cfg(windows)]
        if self.full_window {
            cx.set_global(crate::tray::TrayState(self.s.clone()));
        }
        cx.notify();
    }
    fn button(
        &self,
        id: impl Into<SharedString>,
        content: impl IntoElement,
        selected: bool,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id.into())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.))
            .px(px(9.))
            .py(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(rgb(if selected { 0x666666 } else { EDGE }))
            .bg(rgb(if selected { HOVER } else { 0x111111 }))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|s| s.bg(rgb(HOVER)))
            .active(|s| s.bg(rgb(0x303030)))
            .focus(|s| s.border_color(rgb(TEXT)))
            .on_click(cx.listener(move |this, _, window, cx| this.apply(command, window, cx)))
            .on_key_down(
                cx.listener(move |this, e: &gpui::KeyDownEvent, window, cx| {
                    if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        this.apply(command, window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .child(content)
    }
    fn nav(&self, cx: &mut Context<Self>) -> Div {
        let mut nav = row().gap(px(5.)).flex_wrap();
        for page in Page::ALL {
            nav = nav.child(self.button(
                format!("nav-{page:?}"),
                page.label(),
                self.s.page == page,
                Command::Page(page),
                cx,
            ));
        }
        nav
    }
    fn toggle(
        &self,
        id: &str,
        label: &str,
        on: bool,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.button(
            id.to_owned(),
            row()
                .gap(px(6.))
                .child(
                    div()
                        .size(px(13.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgb(if on { TEXT } else { 0x666666 }))
                        .bg(rgb(if on { TEXT } else { SURFACE }))
                        .text_color(rgb(CANVAS))
                        .text_size(px(11.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if on { "✓" } else { "" }),
                )
                .child(label.to_owned()),
            on,
            command,
            cx,
        )
    }
    fn setting(&self, name: &str, detail: &str, controls: impl IntoElement) -> Div {
        row()
            .justify_between()
            .flex_wrap()
            .gap(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(
                col()
                    .flex_1()
                    .gap(px(3.))
                    .child(title(name.to_owned(), 13.))
                    .children((!detail.is_empty()).then(|| muted(detail.to_owned()))),
            )
            .child(controls)
    }
    fn small_text(&self, t: impl Into<gpui::SharedString>) -> Div {
        div()
            .text_size(scaled(11.))
            .line_height(relative(1.45))
            .text_color(rgb(MUTED))
            .child(t.into())
    }
    fn quota_value(&self, quota: Quota, size: f32, unit_size: f32) -> Div {
        let value = row()
            .items_baseline()
            .gap(scaled(3.))
            .flex_none()
            .whitespace_nowrap()
            .text_size(scaled(size))
            .line_height(relative(1.45))
            .font(quota_font(FontWeight::SEMIBOLD));
        if let Some(remaining) = quota.remaining {
            value.child(div().child(format!("{remaining}%"))).child(
                div()
                    .text_size(scaled(unit_size))
                    .text_color(rgb(MUTED))
                    .child("left"),
            )
        } else {
            value.child("— unavailable")
        }
    }
    fn quota_row(
        &self,
        skin: Skin,
        id: usize,
        w: QuotaWindow,
        width: f32,
        prefix: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let q = self.s.quota(id, w);
        let label = self.small_text(w.label());
        let reset = q.reset.map(|r| {
            self.small_text(format!("Resets in {r}"))
                .font(quota_font(FontWeight::NORMAL))
        });
        let bar = || meters::track(q.remaining, scaled(3.));
        let remaining = q.remaining.unwrap_or(0);
        let body = match skin {
            Skin::Inline => col()
                .gap(scaled(3.))
                .child(
                    row()
                        .gap(scaled(8.))
                        .child(label.flex_1().min_w_0())
                        .child(self.quota_value(q, 12., 10.))
                        .children(reset.map(|reset| {
                            reset
                                .min_w(scaled(77.))
                                .flex_none()
                                .text_right()
                                .whitespace_nowrap()
                        })),
                )
                .child(bar()),
            Skin::CompactRows => col()
                .gap(scaled(3.))
                .child(
                    row()
                        .gap(scaled(8.))
                        .child(label.line_height(relative(1.35)).w(scaled(48.)).flex_none())
                        .child(bar().flex_1())
                        .child(
                            row()
                                .min_w(scaled(55.))
                                .flex_none()
                                .justify_end()
                                .child(self.quota_value(q, 12., 10.).line_height(relative(1.35))),
                        ),
                )
                .children(reset.map(|r| row().justify_end().child(r.line_height(relative(1.35))))),
            Skin::QuotaColumns => col()
                .gap(scaled(3.))
                .child(label.line_height(relative(1.35)))
                .child(self.quota_value(q, 18., 15.).line_height(relative(1.35)))
                .child(bar())
                .children(reset.map(|r| r.line_height(relative(1.35)))),
            Skin::ProviderColumns => col()
                .gap(scaled(3.))
                .child(
                    row()
                        .gap(scaled(8.))
                        .child(label.flex_1().min_w_0().line_height(relative(1.35)))
                        .child(self.quota_value(q, 12., 10.).line_height(relative(1.35))),
                )
                .child(bar())
                .children(reset.map(|r| r.line_height(relative(1.35)))),
            Skin::Dots => col()
                .gap(scaled(3.))
                .child(label)
                .child(
                    col()
                        .gap(scaled(5.))
                        .child(self.quota_value(q, 16., 16.))
                        .children(q.remaining.map(|v| meters::dots(v, px(width)))),
                )
                .children(reset),
            Skin::Numerals | Skin::NumeralsCompact => col()
                .gap(scaled(3.))
                .child(label.line_height(relative(1.35)))
                .child(if let Some(remaining) = q.remaining {
                    row()
                        .items_end()
                        .gap(scaled(3.6))
                        .child(meters::Numeral(remaining))
                        .child(
                            self.small_text("left")
                                .text_size(scaled(10.))
                                .line_height(relative(1.35))
                                .font_weight(FontWeight::MEDIUM),
                        )
                } else {
                    self.quota_value(q, 13., 10.)
                })
                .children(
                    reset.map(|reset| reset.text_size(scaled(10.)).line_height(relative(1.35))),
                ),
            _ => {
                let graphic_visible = q.remaining.is_some()
                    && !(q.unused && matches!(skin, Skin::Lines | Skin::Columns));
                col()
                    .gap(scaled(3.))
                    .child(label.line_height(relative(1.35)))
                    .child(
                        row()
                            .gap(scaled(5.))
                            .children(graphic_visible.then(|| {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(meters::graphic(skin, remaining, None))
                            }))
                            .child(self.quota_value(q, 13., 10.).line_height(relative(1.35))),
                    )
                    .children(
                        reset.map(|reset| reset.text_size(scaled(10.)).line_height(relative(1.35))),
                    )
            }
        };
        if self.tray_popup {
            return body.into_any_element();
        }
        div()
            .id(SharedString::from(format!("{prefix}-quota-{id}-{w:?}")))
            .w_full()
            .rounded(px(3.))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus(|s| s.bg(rgb(0x181818)))
            .hover(|s| s.bg(rgb(0x111111)))
            .on_click(
                cx.listener(move |this, _, win, cx| this.apply(Command::History(id, w), win, cx)),
            )
            .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, win, cx| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    this.apply(Command::History(id, w), win, cx);
                    cx.stop_propagation();
                }
            }))
            .child(body)
            .into_any_element()
    }
    fn provider_card(
        &self,
        skin: Skin,
        id: usize,
        width: f32,
        prefix: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = PROVIDERS[id];
        let connection = self.s.connection(id);
        let available = connection.can_read();
        let mut card = popup_outline(col())
            .gap(scaled(9.))
            .w(px(width))
            .p(scaled(9.))
            .rounded(scaled(14.))
            .bg(rgb(SURFACE))
            .hover(|s| s.border_color(rgb(0x515151)));
        let line_height = relative(if matches!(skin, Skin::Inline | Skin::Dots) {
            1.45
        } else {
            1.35
        });
        let head = title(p.name, 11.7).line_height(line_height);
        card = card.child(if available && !self.tray_popup {
            div()
                .id(SharedString::from(format!("{prefix}-provider-{id}")))
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus(|s| s.bg(rgb(0x181818)))
                .on_click(cx.listener(move |this, _, win, cx| {
                    this.apply(Command::History(id, QuotaWindow::FiveHours), win, cx)
                }))
                .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, win, cx| {
                    if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        this.apply(Command::History(id, QuotaWindow::FiveHours), win, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(head)
                .into_any_element()
        } else {
            head.into_any_element()
        });
        if connection != Connection::Ready {
            let mut status = row()
                .justify_between()
                .gap(scaled(3.))
                .child(self.small_text(connection.label()).flex_1());
            if let Some(action) = connection.action() {
                let mut button = self
                    .button(
                        format!("{prefix}-action-{id}"),
                        if connection == Connection::Stale {
                            "↻"
                        } else {
                            action
                        },
                        false,
                        Command::Connect(id),
                        cx,
                    )
                    .px(scaled(4.))
                    .py(scaled(3.))
                    .text_size(scaled(10.));
                if connection == Connection::Stale {
                    button = button.tooltip(move |_, cx| {
                        cx.new(|_| Tip(format!("Retry {} refresh", PROVIDERS[id].name)))
                            .into()
                    });
                }
                status = status.child(button);
            }
            card = card.child(status);
        }
        if available {
            let inner = width - f32::from(scaled(2. * (9. + 1.)));
            if skin == Skin::QuotaColumns {
                let gap = scaled(12.);
                let half = (inner - f32::from(gap)) / 2.;
                card = card.child(
                    row()
                        .items_start()
                        .gap(gap)
                        .child(div().w(px(half)).child(self.quota_row(
                            skin,
                            id,
                            QuotaWindow::FiveHours,
                            half,
                            prefix,
                            cx,
                        )))
                        .child(div().w(px(half)).child(self.quota_row(
                            skin,
                            id,
                            QuotaWindow::Weekly,
                            half,
                            prefix,
                            cx,
                        ))),
                );
            } else {
                card = card.child(
                    col()
                        .gap(scaled(10.))
                        .child(self.quota_row(skin, id, QuotaWindow::FiveHours, inner, prefix, cx))
                        .child(self.quota_row(skin, id, QuotaWindow::Weekly, inner, prefix, cx)),
                );
            }
            if let Some(credits) = self.s.credits(id) {
                let credits_row = row()
                    .flex_wrap()
                    .child(self.small_text("Resets available").line_height(line_height));
                let credits_row = if matches!(skin, Skin::Inline | Skin::CompactRows) {
                    credits_row.justify_between().gap(scaled(8.))
                } else {
                    credits_row.gap_x(scaled(6.)).gap_y(scaled(3.))
                };
                card = card.child(
                    credits_row.child(
                        title(format!("{credits} left"), 9.9)
                            .font(quota_font(FontWeight::SEMIBOLD))
                            .line_height(line_height),
                    ),
                );
            }
        }
        card
    }
    fn panel(&self, skin: Skin, prefix: &str, interactive: bool, cx: &mut Context<Self>) -> Div {
        let width = skin.width();
        let ids = self.s.providers();
        let p_width = width - f32::from(scaled(2. * (8. + 1.)));
        let mut head = row()
            .justify_between()
            .min_h(scaled(33.))
            .px(scaled(3.))
            .pb(scaled(7.))
            .child(
                row()
                    .gap(scaled(8.))
                    .child(mark(18.))
                    .child(title("Headroom", 11.7).line_height(relative(1.45))),
            );
        if interactive {
            let overflow = self
                .button(
                    "popup-overflow",
                    row()
                        .gap(px(2.))
                        .children((0..3).map(|_| div().size(px(2.4)).bg(rgb(TEXT)).rounded_full())),
                    false,
                    Command::Overflow,
                    cx,
                )
                .track_focus(&self.overflow_focus)
                .size(scaled(26.))
                .p_0()
                .border_color(rgb(SURFACE))
                .bg(rgb(SURFACE));
            head = head.child(if self.tray_popup {
                overflow
            } else {
                overflow.tooltip(|_, cx| cx.new(|_| Tip("More actions".into())).into())
            });
        }
        let mut panel = popup_outline(col())
            .relative()
            .w(px(width))
            .p(scaled(8.))
            .rounded(scaled(18.))
            .bg(rgb(SURFACE))
            .child(head);
        let mut providers = col().gap(scaled(7.));
        if ids.is_empty() {
            providers = providers.child(card().child(muted("No providers enabled.")).child(
                self.button(
                    format!("{prefix}-choose"),
                    "Choose providers",
                    false,
                    Command::Page(Page::Settings),
                    cx,
                ),
            ));
        } else if skin.stacked() || ids.len() == 1 {
            for (i, id) in ids.into_iter().enumerate() {
                let mut c = self.provider_card(skin, id, p_width, prefix, cx);
                if self.tray_popup {
                    c = c.w_full();
                }
                providers =
                    providers.child(self.card_motion(c, id, i, interactive && !self.tray_popup));
            }
        } else {
            let half = (p_width - f32::from(scaled(7.))) / 2.;
            for (r, pair) in ids.chunks(2).enumerate() {
                let mut line = div().flex().gap(scaled(7.));
                for (i, &id) in pair.iter().enumerate() {
                    let c = self.provider_card(skin, id, half, prefix, cx);
                    line = line.child(self.card_motion(c, id, r * 2 + i, interactive));
                }
                providers = providers.child(line);
            }
        }
        panel = panel.child(providers);
        if interactive && self.s.menu == Some(Menu::Overflow) {
            panel = panel.child(
                self.menu(true, cx)
                    .absolute()
                    .top(px(29.))
                    .right(px(7.))
                    .occlude(),
            );
        }
        panel
    }
    fn card_motion(&self, card: Div, id: usize, index: usize, active: bool) -> AnyElement {
        if self.s.reduced_motion || !active {
            return card.into_any_element();
        }
        let total = 150 + 20 * index as u64;
        let wait = (20 * index as u64) as f32 / total as f32;
        let ease_out = ease_out_quint();
        card.with_animation(
            SharedString::from(format!(
                "card-{id}-{}-{}",
                self.animation_id, self.s.revision
            )),
            Animation::new(Duration::from_millis(total)),
            move |el, t| {
                let progress = ease_out(((t - wait) / (1. - wait)).clamp(0., 1.));
                el.relative()
                    .top(scaled(3. * (1. - progress)))
                    .opacity(0.5 + 0.5 * progress)
            },
        )
        .into_any_element()
    }
    fn menu(&self, overflow: bool, cx: &mut Context<Self>) -> Div {
        let mut menu = col()
            .w(px(142.))
            .gap(px(2.))
            .p(px(4.))
            .bg(rgb(0x111111))
            .border_1()
            .border_color(rgb(EDGE))
            .rounded(px(10.))
            .shadow_lg();
        menu = menu.child(
            self.button(
                "menu-settings",
                "Settings",
                false,
                Command::Page(Page::Settings),
                cx,
            )
            .track_focus(&self.menu_focus)
            .justify_start(),
        );
        let refresh = self.button(
            "menu-refresh",
            "Refresh now",
            false,
            Command::RefreshNow,
            cx,
        );
        menu = menu.child(refresh.justify_start());
        if !overflow {
            menu = menu.child(
                self.button("menu-quit", "Quit", false, Command::Quit, cx)
                    .justify_start(),
            );
        }
        menu
    }
    fn trigger(&self, source: Source, cx: &mut Context<Self>) -> Stateful<Div> {
        let icon = if source == Source::Tray && !self.s.tray_only {
            mark(18.)
        } else {
            meters::readout(&self.s, self.s.readout, TASKBAR)
        };
        let label = if source == Source::Tray {
            "Headroom system tray"
        } else {
            "Headroom taskbar readout"
        };
        self.button(
            format!("trigger-{source:?}"),
            icon,
            self.s.popup.is_some_and(|p| p.source == source),
            Command::Trigger(source),
            cx,
        )
        .track_focus(self.source_focus(source))
        .h(px(34.))
        .min_w(px(34.))
        .p(px(4.))
        .bg(rgb(TASKBAR))
        .border_color(rgb(TASKBAR))
        .on_hover(cx.listener(move |this, enter, _, cx| this.hover_trigger(source, *enter, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, win, cx| {
                win.prevent_default();
                this.apply(Command::Context(source), win, cx);
            }),
        )
        .debug_selector(move || label.into())
    }
    fn anchor(&self, el: Div, source: Source, extra: f32) -> Div {
        let corner = self.s.anchor(source);
        let mut result = el.absolute();
        result = if corner.right() {
            result.right(px(10.))
        } else {
            result.left(px(10.))
        };
        if corner.top() {
            result.top(px(32. + extra))
        } else {
            result.bottom(px(if source == Source::Hot {
                68. + extra
            } else {
                48. + extra
            }))
        }
    }
    fn desktop(&self, cx: &mut Context<Self>) -> Div {
        let mut view = col().flex_1().min_h_0().gap(px(8.));
        let mut controls = row()
            .flex_wrap()
            .gap(px(8.))
            .child(muted("Sample scenario"))
            .child(self.button(
                "scenario-picker",
                format!("{}  ▾", self.s.scenario.label()),
                self.s.scenario_picker,
                Command::ToggleScenarioPicker,
                cx,
            ));
        if self.s.running {
            controls = controls
                .child(self.button(
                    "hot-preview",
                    if self.s.hot {
                        "Disable Hot Corner"
                    } else {
                        "Enable Hot Corner"
                    },
                    self.s.hot,
                    Command::Hot,
                    cx,
                ))
                .child(muted(if self.s.hot {
                    "Hover or click the chosen corner"
                } else {
                    "Click readout · right-click for actions"
                }));
        } else {
            controls = controls.child(self.button(
                "relaunch",
                "Relaunch preview",
                false,
                Command::Relaunch,
                cx,
            ));
        }
        view = view.child(controls);
        if self.s.scenario_picker {
            let mut list = row()
                .flex_wrap()
                .gap(px(5.))
                .p(px(8.))
                .border_1()
                .border_color(rgb(EDGE))
                .rounded(px(8.));
            for scenario in Scenario::ALL {
                list = list.child(self.button(
                    format!("scenario-{scenario:?}"),
                    scenario.label(),
                    scenario == self.s.scenario,
                    Command::Scenario(scenario),
                    cx,
                ));
            }
            view = view.child(list);
        }
        let mut desktop = div()
            .relative()
            .flex_1()
            .min_h(px(400.))
            .w_full()
            .rounded(px(18.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(0x080808))
            .overflow_hidden();
        // A native, simulated desktop, not the system desktop or Explorer.
        desktop = desktop.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom(px(44.))
                .id("wallpaper")
                .on_click(cx.listener(|this, _, win, cx| this.apply(Command::Outside, win, cx))),
        );
        let mut taskbar = row()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(44.))
            .px(px(10.))
            .border_t_1()
            .border_color(rgb(0x303944))
            .bg(rgb(TASKBAR))
            .justify_between();
        taskbar = taskbar
            .child(
                if self.s.running && !self.s.tray_only && !self.s.providers().is_empty() {
                    self.trigger(Source::Taskbar, cx).into_any_element()
                } else {
                    div().into_any_element()
                },
            )
            .child(if self.s.running {
                self.trigger(Source::Tray, cx).into_any_element()
            } else {
                div().into_any_element()
            });
        desktop = desktop.child(taskbar);
        if self.s.hot && self.s.running {
            let c = self.s.corner;
            let mut target = self
                .button(
                    "hot-corner-target",
                    "Hot Corner",
                    false,
                    Command::Trigger(Source::Hot),
                    cx,
                )
                .track_focus(&self.hot_focus)
                .occlude()
                .absolute()
                .text_size(px(10.))
                .px(px(6.))
                .py(px(3.))
                .border_color(rgb(0x686868))
                .on_hover(
                    cx.listener(|this, enter, _, cx| this.hover_trigger(Source::Hot, *enter, cx)),
                );
            target = if c.right() {
                target.right(px(5.))
            } else {
                target.left(px(5.))
            };
            target = if c.top() {
                target.top(px(4.))
            } else {
                target.bottom(px(46.))
            };
            desktop = desktop.child(target);
        }
        if let Some(source) = self.tip {
            let mut tip = col()
                .gap(px(2.))
                .p(px(8.))
                .rounded(px(7.))
                .bg(rgb(0x131313))
                .border_1()
                .border_color(rgb(0x3a3a3a));
            for id in self.s.providers() {
                let v = |w| {
                    self.s
                        .quota(id, w)
                        .remaining
                        .map(|v| format!("{v}%"))
                        .unwrap_or_else(|| "unavailable".into())
                };
                tip = tip.child(self.small_text(format!(
                    "{} · 5h {}, weekly {}{}",
                    PROVIDERS[id].name,
                    v(QuotaWindow::FiveHours),
                    v(QuotaWindow::Weekly),
                    if self.s.connection(id) == Connection::Stale {
                        " · stale"
                    } else {
                        ""
                    }
                )));
            }
            if self.s.providers().is_empty() {
                tip = tip.child(self.small_text("No providers enabled"));
            }
            desktop = desktop.child(self.anchor(tip, source, 0.));
        }
        if let Some(p) = self.s.popup.or(self.closing) {
            let closing = self.s.popup.is_none();
            let corner = self.s.anchor(p.source);
            let panel = self.panel(self.s.skin, "popup", !closing, cx);
            let layer = self.anchor(
                col()
                    .max_h(relative(0.8))
                    .rounded(scaled(18.))
                    .shadow(vec![BoxShadow {
                        color: rgba(0x00000099).into(),
                        offset: point(px(0.), scaled(12.)),
                        blur_radius: scaled(32.),
                        spread_radius: px(0.),
                    }])
                    .child(
                        div()
                            .id("popup-surface")
                            .min_h_0()
                            .overflow_y_scroll()
                            .occlude()
                            .on_hover(cx.listener(|this, entered, _, cx| {
                                this.inside_popup = *entered;
                                if *entered {
                                    this.close_ticket += 1;
                                } else {
                                    this.schedule_hover_close(cx);
                                }
                            }))
                            .child(panel),
                    ),
                p.source,
                0.,
            );
            if self.s.reduced_motion {
                desktop = desktop.child(layer);
            } else {
                let id = SharedString::from(format!("popup-motion-{}", self.animation_id));
                let animation = if closing {
                    Animation::new(Duration::from_millis(110)).with_easing(quadratic)
                } else {
                    Animation::new(Duration::from_millis(165)).with_easing(ease_out_quint())
                };
                desktop = desktop.child(layer.with_animation(id, animation, move |layer, t| {
                    let visibility = if closing { 1. - t } else { t };
                    let margin = (1. - visibility) * 6.;
                    let v = layer.opacity(visibility);
                    if corner.top() {
                        v.mt(px(-margin))
                    } else {
                        v.mb(px(-margin))
                    }
                }));
            }
        }
        if let Some(Menu::Trigger(source)) = self.s.menu {
            desktop =
                desktop.child(self.anchor(div().occlude().child(self.menu(false, cx)), source, 0.));
        }
        view.child(desktop)
    }
    fn setup(&self, cx: &mut Context<Self>) -> Div {
        let ids: Vec<_> = self
            .s
            .providers()
            .into_iter()
            .filter(|&id| id < 2)
            .collect();
        let mut out = screen().child(
            row()
                .justify_between()
                .child(title("Provider setup", 16.))
                .children((!ids.is_empty()).then(|| {
                    self.button(
                        "first-run",
                        "Preview first run",
                        false,
                        Command::FirstRun,
                        cx,
                    )
                })),
        );
        if ids.is_empty() {
            out = out.child(card().child(muted("No providers enabled.")));
        } else {
            let mut cards = row().items_start().gap(px(8.));
            for id in ids {
                let connection = self.s.connection(id);
                let mut c = card().flex_1().child(
                    row()
                        .justify_between()
                        .child(title(PROVIDERS[id].name, 13.))
                        .child(muted(connection.label())),
                );
                if connection == Connection::Ready {
                    c = c.child(muted("Existing sign-in detected in this sample."));
                } else if let Some(action) = connection.action() {
                    c = c.child(self.button(
                        format!("setup-{id}"),
                        action,
                        false,
                        Command::Connect(id),
                        cx,
                    ));
                }
                cards = cards.child(c);
            }
            out = out.child(cards);
        }
        if let Some(id) = self.s.setup_provider {
            let install = self.s.connection(id) == Connection::Missing;
            out=out.child(card().child(title(format!("{} {}",if install{"Install"}else{"Connect"},PROVIDERS[id].name),14.))
            .child(muted(if install{"Install the provider's coding client, then return here to recheck. This is a simulation."}else{"Sign in through your coding client, then return to check the connection. No real sign-in is performed."}))
            .child(row().gap(px(6.)).child(self.button("setup-return",if install{"Simulate install and recheck"}else{"Simulate returning from sign-in"},true,Command::FinishConnect(id),cx)).child(self.button("setup-back","Back",false,Command::BackSetup,cx))));
        }
        out.child(
            row()
                .justify_between()
                .child(self.button(
                    "setup-desktop",
                    "Back to desktop",
                    false,
                    Command::Page(Page::Desktop),
                    cx,
                ))
                .child(self.button(
                    "setup-manage",
                    "Choose providers",
                    false,
                    Command::Page(Page::Settings),
                    cx,
                )),
        )
    }
    fn history(&self, cx: &mut Context<Self>) -> Div {
        let ids = self.s.providers();
        let mut out = screen().child(title("Usage history", 16.));
        if ids.is_empty() {
            return out.child(
                card()
                    .child(muted("Enable a provider to see its history."))
                    .child(self.button(
                        "history-choose",
                        "Choose providers",
                        false,
                        Command::Page(Page::Settings),
                        cx,
                    )),
            );
        }
        let mut provider_choices = row().gap(px(5.)).flex_wrap();
        for id in ids {
            provider_choices = provider_choices.child(self.button(
                format!("history-provider-{id}"),
                PROVIDERS[id].name,
                self.s.provider == id,
                Command::Provider(id),
                cx,
            ));
        }
        let mut windows = row().gap(px(5.));
        for w in QuotaWindow::ALL {
            windows = windows.child(self.button(
                format!("history-window-{w:?}"),
                w.label(),
                self.s.window == w,
                Command::Window(w),
                cx,
            ));
        }
        let mut ranges = row().gap(px(5.));
        for range in Range::ALL {
            ranges = ranges.child(self.button(
                format!("history-range-{range:?}"),
                range.label(),
                self.s.range == range,
                Command::Range(range),
                cx,
            ));
        }
        out = out.child(
            row()
                .flex_wrap()
                .gap(px(12.))
                .child(provider_choices)
                .child(windows)
                .child(ranges),
        );
        let mut chart = card().child(
            row()
                .justify_between()
                .child(title("Quota remaining", 13.))
                .children((!self.s.history_empty()).then(|| {
                    title(
                        format!(
                            "{}% left",
                            self.s
                                .quota(self.s.provider, self.s.window)
                                .remaining
                                .unwrap_or(0)
                        ),
                        13.,
                    )
                })),
        );
        if self.s.history_empty() {
            chart = chart.child(
                div()
                    .p(px(9.))
                    .rounded(px(7.))
                    .bg(rgb(0x131313))
                    .child(muted("No recorded quota readings for this selection yet.")),
            );
        } else {
            let remaining = self
                .s
                .quota(self.s.provider, self.s.window)
                .remaining
                .unwrap_or(0);
            chart = chart.child(meters::history_chart(
                history(self.s.range, remaining),
                (!self.s.reduced_motion).then_some(self.s.revision),
            ));
            chart=chart.child(row().justify_between().child(muted(self.s.range.start())).child(muted("Now"))).child(muted("Sample snapshots · dashed lines mark resets · striped gaps mark missing readings."));
        }
        out.child(chart)
    }
    fn settings(&self, cx: &mut Context<Self>) -> Div {
        let mut tabs = row().flex_wrap().gap(px(5.));
        for tab in Tab::ALL {
            tabs = tabs.child(self.button(
                format!("settings-{tab:?}"),
                tab.label(),
                self.s.tab == tab,
                Command::Tab(tab),
                cx,
            ));
        }
        let mut out = if self.full_window {
            card().w_full()
        } else {
            screen().child(title("Settings", 16.)).child(tabs)
        };
        match self.s.tab {
            Tab::Providers => {
                for (position, id) in self.s.order.into_iter().enumerate() {
                    let enabled = self.s.enabled[id];
                    let connection = self.s.connection(id);
                    let mut controls = row().flex_wrap().gap(px(5.)).child(self.toggle(
                        &format!("enable-{id}"),
                        "Enabled",
                        enabled,
                        Command::ToggleProvider(id),
                        cx,
                    ));
                    if enabled {
                        if let Some(action) = connection.action() {
                            controls = controls.child(self.button(
                                format!("provider-action-{id}"),
                                action,
                                false,
                                Command::Connect(id),
                                cx,
                            ));
                        }
                        if self.s.enabled == [true, true] {
                            controls = controls.child(self.button(
                                format!("reorder-{id}"),
                                if position == 0 {
                                    "Move down"
                                } else {
                                    "Move up"
                                },
                                false,
                                Command::Move(id, position == 1),
                                cx,
                            ));
                        }
                    }
                    out = out.child(self.setting(
                        PROVIDERS[id].name,
                        if enabled { connection.label() } else { "Off" },
                        controls,
                    ));
                }
            }
            Tab::Appearance => {
                let mut readouts = row().flex_wrap().gap(px(6.));
                for r in Readout::ALL {
                    readouts = readouts.child(
                        self.button(
                            format!("appearance-readout-{r:?}"),
                            col()
                                .items_start()
                                .gap(px(8.))
                                .child(r.label())
                                .child(meters::readout(&self.s, r, 0x111111)),
                            self.s.readout == r,
                            Command::Readout(r),
                            cx,
                        )
                        .w(px(142.))
                        .h(px(67.))
                        .justify_start(),
                    );
                }
                let mut skins = row().flex_wrap().gap(px(6.));
                for s in Skin::PICKER {
                    let demo = if s == Skin::Inline {
                        col()
                            .gap(px(3.))
                            .child(title("68% left", 12.))
                            .child(meters::track(Some(68), px(3.)).w(px(62.)))
                            .into_any_element()
                    } else {
                        meters::graphic(s, 68, Some(px(62.))).into_any_element()
                    };
                    skins = skins.child(
                        self.button(
                            format!("appearance-skin-{s:?}"),
                            col().items_start().gap(px(5.)).child(s.label()).child(demo),
                            self.s.skin == s,
                            Command::Skin(s),
                            cx,
                        )
                        .min_w(px(155.))
                        .h(px(78.))
                        .justify_start(),
                    );
                }
                out = out
                    .child(title("Taskbar readout", 13.))
                    .child(readouts)
                    .child(title("Popup skin", 13.))
                    .child(skins)
                    .child(
                        row()
                            .gap(px(6.))
                            .child(self.button(
                                "restore-default",
                                "Restore default",
                                false,
                                Command::Defaults,
                                cx,
                            ))
                            .child(self.button(
                                "appearance-gallery",
                                "Open skin gallery",
                                false,
                                Command::Page(Page::Gallery),
                                cx,
                            )),
                    );
                out = out.child(self.setting(
                    "Motion",
                    "Skip interaction animations for this preview.",
                    self.toggle(
                        "reduce-motion",
                        "Reduced motion",
                        self.s.reduced_motion,
                        Command::Reduced,
                        cx,
                    ),
                ));
            }
            Tab::Placement => {
                out = out
                    .child(
                        self.setting(
                            "Always-on readout",
                            "Placement is simulated; the actual Windows taskbar is unchanged.",
                            row()
                                .gap(px(5.))
                                .child(self.button(
                                    "placement-left",
                                    "Bottom-left taskbar",
                                    !self.s.tray_only,
                                    Command::TrayOnly(false),
                                    cx,
                                ))
                                .child(self.button(
                                    "placement-tray",
                                    "System tray fallback",
                                    self.s.tray_only,
                                    Command::TrayOnly(true),
                                    cx,
                                )),
                        ),
                    )
                    .child(self.setting(
                        "Open popup on hover",
                        "Click to open by default.",
                        self.toggle(
                            "hover-open",
                            "Enabled",
                            self.s.hover_open,
                            Command::HoverOpen,
                            cx,
                        ),
                    ))
                    .child(self.setting(
                        "Hot Corner",
                        "Dwell at the chosen corner to open the quota popup.",
                        self.toggle("hot-enabled", "Enabled", self.s.hot, Command::Hot, cx),
                    ));
                if self.s.hot {
                    let mut corners = row().flex_wrap().gap(px(5.));
                    for c in Corner::ALL {
                        corners = corners.child(self.button(
                            format!("setting-corner-{c:?}"),
                            c.label(),
                            self.s.corner == c,
                            Command::Corner(c),
                            cx,
                        ));
                    }
                    let mut delays = row().gap(px(5.));
                    for ms in [200, 350, 600] {
                        delays = delays.child(self.button(
                            format!("delay-{ms}"),
                            format!("{ms} ms"),
                            self.s.delay_ms == ms,
                            Command::Delay(ms),
                            cx,
                        ));
                    }
                    out = out
                        .child(self.setting("Corner", "", corners))
                        .child(self.setting("Hover delay", "", delays))
                        .child(self.setting(
                            "Try it",
                            "",
                            self.button(
                                "test-hot",
                                "Preview on desktop",
                                false,
                                Command::Page(Page::Desktop),
                                cx,
                            ),
                        ));
                }
                out = out
                    .child(
                        self.setting(
                            "Display",
                            if self.full_window {
                                "Second display uses the first connected non-primary monitor."
                            } else {
                                "Mock display selection only."
                            },
                            row()
                                .gap(px(5.))
                                .child(self.button(
                                    "primary-display",
                                    "Primary display",
                                    !self.s.second_display,
                                    Command::Display(false),
                                    cx,
                                ))
                                .child(self.button(
                                    "second-display",
                                    "Second display (preview)",
                                    self.s.second_display,
                                    Command::Display(true),
                                    cx,
                                )),
                        ),
                    )
                    .child(self.setting(
                        "Launch at sign-in",
                        "Preview only; no OS setting changes.",
                        self.toggle(
                            "launch-at-sign-in",
                            "Enabled",
                            self.s.launch,
                            Command::Launch,
                            cx,
                        ),
                    ));
            }
            Tab::History => {
                let mut refresh = row().gap(px(5.));
                for n in [1, 2, 5] {
                    refresh = refresh.child(self.button(
                        format!("refresh-{n}"),
                        format!("{n} min"),
                        self.s.refresh_minutes == n,
                        Command::Refresh(n),
                        cx,
                    ));
                }
                let mut retention = row().gap(px(5.));
                for n in [7, 30, 90] {
                    retention = retention.child(self.button(
                        format!("retention-{n}"),
                        format!("{n} days"),
                        self.s.retention_days == n,
                        Command::Retention(n),
                        cx,
                    ));
                }
                out=out.child(self.setting("Refresh interval","Preview preference; no recurring work is scheduled.",refresh)).child(self.setting("Local history retention","Proposed preference; final retention is subject to review.",retention)).child(self.setting("Recorded quota","View the seeded sample observations.",self.button("open-history","Open History",false,Command::Page(Page::History),cx)))
                    .child(title("Privacy and data",14.)).child(muted("The intended local records contain provider identifiers and quota observations with observation and reset timestamps. This preview uses only in-memory fixtures."))
                    .child(self.setting("Record usage history","Proposed default, subject to review. The preview will not collect actual data.",self.toggle("record-history","Enabled",self.s.record_history,Command::RecordHistory,cx)))
                    .child(self.setting("Clear local history","Only the current preview's history fixtures will be affected.",self.button("ask-clear","Clear local history",false,Command::AskClear,cx)));
                if self.s.confirm_clear {
                    out=out.child(card().child(title("Clear sample history?",13.)).child(muted("This removes the in-memory observations for this preview scenario.")).child(row().gap(px(6.)).child(self.button("confirm-clear","Clear sample history",true,Command::Clear,cx)).child(self.button("cancel-clear","Cancel",false,Command::CancelClear,cx))));
                }
            }
        }
        out
    }
    fn gallery(&self, cx: &mut Context<Self>) -> Div {
        let mut out = screen().child(
            row()
                .justify_between()
                .child(title("Skin gallery", 16.))
                .child(self.button(
                    "gallery-desktop",
                    "Open selected skin on desktop",
                    false,
                    Command::ShowDesktopSkin,
                    cx,
                )),
        );
        let mut group = row().items_start().flex_wrap().gap(px(14.));
        for skin in Skin::ALL {
            let selected = self.s.skin == skin;
            group = group.child(
                col()
                    .gap(px(6.))
                    .w(px(skin.width()))
                    .child(
                        row().justify_between().child(muted(skin.label())).child(
                            self.button(
                                format!("gallery-use-{skin:?}"),
                                if selected { "Selected" } else { "Use skin" },
                                selected,
                                Command::Skin(skin),
                                cx,
                            )
                            .text_size(px(11.))
                            .py(px(3.)),
                        ),
                    )
                    .child(self.panel(skin, &format!("gallery-{skin:?}"), false, cx)),
            );
        }
        out = out.child(group);
        out
    }
}

struct Tip(String);
impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(6.))
            .rounded(px(7.))
            .bg(rgb(0x131313))
            .border_1()
            .border_color(rgb(0x3a3a3a))
            .text_color(rgb(TEXT))
            .text_size(px(11.))
            .child(self.0.clone())
    }
}

impl Preview {
    fn full_desktop_window(&self, cx: &mut Context<Self>) -> Div {
        let active = match self.s.page {
            Page::Desktop => "Usage",
            Page::History => "History",
            Page::Setup => "Providers",
            _ => match self.s.tab {
                Tab::Providers => "Providers",
                Tab::Appearance => "Appearance",
                Tab::Placement => "Desktop",
                Tab::History => "Data & privacy",
            },
        };
        let destinations = [
            ("Usage", Command::Page(Page::Desktop)),
            ("History", Command::Page(Page::History)),
            ("Providers", Command::Tab(Tab::Providers)),
            ("Appearance", Command::Tab(Tab::Appearance)),
            ("Desktop", Command::Tab(Tab::Placement)),
            ("Data & privacy", Command::Tab(Tab::History)),
        ];
        let mut sidebar = col()
            .w(px(183.))
            .flex_none()
            .h_full()
            .p(px(12.))
            .pt(px(19.))
            .border_r_1()
            .border_color(rgb(EDGE))
            .gap(px(4.))
            .child(
                row()
                    .gap(px(9.))
                    .px(px(7.))
                    .mb(px(13.))
                    .child(mark(26.))
                    .child(title("Headroom", 15.)),
            );
        for (index, (label, command)) in destinations.into_iter().enumerate() {
            if index == 2 {
                sidebar = sidebar.child(muted("Settings").px(px(8.)).pt(px(10.)));
            }
            sidebar = sidebar.child(
                self.button(
                    format!("desktop-nav-{index}"),
                    label,
                    active == label,
                    command,
                    cx,
                )
                .justify_start()
                .border_color(rgb(if active == label { EDGE } else { SURFACE }))
                .bg(rgb(if active == label { 0x191919 } else { SURFACE })),
            );
        }
        let description = match active {
            "Usage" => "See how much Codex and Gemini quota you have left.",
            "History" => "Review quota readings and reset times.",
            "Providers" => "Choose which coding providers appear in Headroom.",
            "Appearance" => "Choose how Headroom looks in the popup and the taskbar.",
            "Desktop" => "Choose how you open Headroom from Windows.",
            _ => "Control what Headroom keeps locally.",
        };
        let content = match active {
            "Usage" => self.full_usage(cx),
            "History" => self.history(cx),
            "Appearance" => self.full_appearance(cx),
            "Providers" if self.s.page == Page::Setup => self.setup(cx),
            _ => self.settings(cx),
        };
        let main = col()
            .flex_1()
            .h_full()
            .min_w_0()
            .min_h_0()
            .px(px(28.))
            .py(px(25.))
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(muted("Headroom desktop window"))
                    .child(self.button(
                        "full-sample-state",
                        format!("Sample state  ·  {}  ▾", self.s.scenario.label()),
                        self.s.scenario_picker,
                        Command::ToggleScenarioPicker,
                        cx,
                    )),
            )
            .children(self.s.scenario_picker.then(|| {
                row().flex_wrap().gap(px(5.)).children(
                    [
                        Scenario::Both,
                        Scenario::Unused,
                        Scenario::Stale,
                        Scenario::SignedOut,
                        Scenario::New,
                    ]
                    .into_iter()
                    .map(|sample| {
                        self.button(
                            format!("full-sample-{sample:?}"),
                            sample.label(),
                            self.s.scenario == sample,
                            Command::Scenario(sample),
                            cx,
                        )
                    }),
                )
            }))
            .child(
                col()
                    .gap(px(5.))
                    .child(title(active, 30.))
                    .child(muted(description)),
            )
            .child(content)
            .children(self.s.notice.as_ref().map(|notice| muted(notice.clone())));
        let main = if active == "Appearance" {
            main.id("full-appearance-scroll")
                .overflow_y_scroll()
                .into_any_element()
        } else {
            main.into_any_element()
        };
        row()
            .items_start()
            .size_full()
            .track_focus(&self.root_focus)
            .bg(rgb(SURFACE))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .child(sidebar)
            .child(main)
    }

    fn full_usage(&self, cx: &mut Context<Self>) -> Div {
        let providers = self.s.providers();
        let cards = row().items_start().gap(px(9.)).flex_wrap().children(
            providers
                .iter()
                .map(|&id| self.provider_card(Skin::Inline, id, 320., "usage", cx)),
        );
        let mut page = col().gap(px(14.)).child(cards);
        if let Some(&provider) = providers.first() {
            let quota = self.s.quota(provider, QuotaWindow::FiveHours);
            let mut recent = card().child(
                row()
                    .justify_between()
                    .child(title(
                        format!("Recent history · {}", PROVIDERS[provider].name),
                        14.,
                    ))
                    .child(self.button(
                        "usage-view-history",
                        "View history",
                        false,
                        Command::History(provider, QuotaWindow::FiveHours),
                        cx,
                    )),
            );
            if let Some(remaining) = quota.remaining.filter(|_| !self.s.history_cleared) {
                recent = recent.child(meters::history_chart(history(Range::Week, remaining), None));
            } else {
                recent = recent.child(muted("No recorded quota readings."));
            }
            page = page.child(recent);
        } else {
            page = page.child(card().child(muted("No providers enabled.")));
        }
        page
    }

    fn full_appearance(&self, cx: &mut Context<Self>) -> Div {
        let skins = [
            (Skin::Inline, "Classic"),
            (Skin::Dots, "Dot Grid"),
            (Skin::Numerals, "Big Type"),
            (Skin::NumeralsCompact, "Compact Type"),
            (Skin::Grid, "Pixel Grid"),
            (Skin::Lines, "Trend Line"),
            (Skin::Columns, "Trend Bars"),
            (Skin::Hatched, "Hatched Bar"),
            (Skin::Balance, "Marker Rail"),
        ];
        // Keep the samples comparable even when the user disables a provider.
        let mut sample_state = Self::new(cx);
        sample_state.s.reduced_motion = true;
        sample_state.tray_popup = true;
        let mut gallery = row().flex_wrap().items_start().gap(px(12.));
        for (skin, name) in skins {
            let chosen = self.s.skin == skin;
            let label = if chosen {
                format!("{name}  ✓")
            } else {
                name.to_owned()
            };
            let sample = sample_state.panel(skin, &format!("appearance-{skin:?}"), false, cx);
            gallery = gallery.child(
                card()
                    .flex_none()
                    .w(px(skin.width() + 22.))
                    .child(
                        self.button(
                            format!("appearance-{skin:?}"),
                            label,
                            chosen,
                            Command::Skin(skin),
                            cx,
                        )
                        .justify_start(),
                    )
                    .child(sample),
            );
        }
        let mut readouts = row().flex_wrap().gap(px(12.));
        for (readout, name) in
            Readout::ALL
                .into_iter()
                .zip(["Rings", "Percentages", "Mini Bars", "Tiles"])
        {
            let chosen = self.s.readout == readout;
            let label = if chosen {
                format!("{name}  ✓")
            } else {
                name.to_owned()
            };
            readouts = readouts.child(
                self.button(
                    format!("full-readout-{readout:?}"),
                    col()
                        .items_start()
                        .gap(px(9.))
                        .child(label)
                        .child(meters::readout(&sample_state.s, readout, SURFACE)),
                    chosen,
                    Command::Readout(readout),
                    cx,
                )
                .min_w(px(128.))
                .justify_start(),
            );
        }
        col()
            .gap(px(14.))
            .pb(px(20.))
            .child(
                row()
                    .justify_between()
                    .child(title("Popup skin", 14.))
                    .child(self.button(
                        "full-restore",
                        "Restore defaults",
                        false,
                        Command::Defaults,
                        cx,
                    )),
            )
            .child(gallery)
            .child(title("Taskbar readout", 14.))
            .child(readouts)
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.initialized {
            self.initialized = true;
            self.root_focus.focus(window);
        }
        #[cfg(windows)]
        if self.tray_popup {
            let shared = &cx.global::<crate::tray::TrayState>().0;
            self.s.skin = shared.skin;
            self.s.enabled = shared.enabled;
            self.s.order = shared.order;
            self.s.scenario = shared.scenario;
            self.s.connections = shared.connections;
            return col()
                .size_full()
                .font_family("Segoe UI")
                .text_size(px(13.))
                .text_color(rgb(TEXT))
                .track_focus(&self.root_focus)
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, win, cx| {
                    match event.keystroke.key.as_str() {
                        "escape" => {
                            this.dismiss_tray_popup(win, cx);
                            cx.stop_propagation();
                        }
                        "tab" => {
                            if event.keystroke.modifiers.shift {
                                win.focus_prev();
                            } else {
                                win.focus_next();
                            }
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                }))
                .child(
                    self.panel(self.s.skin, "tray-popup", true, cx)
                        .w_full()
                        .min_h_full(),
                );
        }
        if self.full_window {
            return self.full_desktop_window(cx);
        }
        let head = row()
            .justify_between()
            .child(
                row().gap(px(8.)).child(mark(30.)).child(
                    col()
                        .child(title("Headroom", 18.))
                        .child(muted("Native UI prototype · sample data")),
                ),
            )
            .child(muted("Windows desktop simulation"));
        let nav = self.nav(cx);
        let content = match self.s.page {
            Page::Desktop => self.desktop(cx).into_any_element(),
            Page::Setup => self.setup(cx).into_any_element(),
            Page::History => self.history(cx).into_any_element(),
            Page::Settings => self.settings(cx).into_any_element(),
            Page::Gallery => self.gallery(cx).into_any_element(),
        };
        let mut root = col()
            .size_full()
            .bg(rgb(CANVAS))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .gap(px(10.))
            .p(px(16.))
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, win, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        this.apply(Command::Dismiss, win, cx);
                        cx.stop_propagation();
                    }
                    "tab" => {
                        if event.keystroke.modifiers.shift {
                            win.focus_prev();
                        } else {
                            win.focus_next();
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(head)
            .child(nav);
        if self.s.page == Page::Desktop {
            root = root.child(content);
        } else {
            root = root.child(
                div()
                    .id("screen-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            );
        }
        if let Some(notice) = &self.s.notice {
            root = root.child(
                div()
                    .p(px(8.))
                    .rounded(px(7.))
                    .bg(rgb(0x131313))
                    .child(notice.clone()),
            );
        }
        root
    }
}
