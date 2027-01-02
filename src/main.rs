#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod analytics;
mod auth;
mod backend;
mod design;
mod domain;
mod providers;
mod state;
mod storage;
mod surfaces;
#[cfg(windows)]
mod tray;
mod ui;

use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use state::AppState;
use ui::HeadroomApp;

fn main() {
    #[cfg(windows)]
    if !std::env::args_os().skip(1).any(|arg| arg == "--preview") {
        Application::new().run(tray::run);
        return;
    }

    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(920.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1280.), px(920.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Headroom".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom");
                #[cfg(windows)]
                {
                    tray::set_window_icon(window);
                    tray::install_frame_pacer(window);
                    tray::enable_window_backdrop(window);
                }
                cx.new(|cx| HeadroomApp::new(AppState::new(), cx))
            },
        )
        .expect("Could not open the Headroom window");
        cx.activate(true);
    });
}
