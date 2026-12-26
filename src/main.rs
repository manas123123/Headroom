#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod meters;
mod model;
mod theme;
mod ui;

use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use ui::Preview;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1080.), px(770.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom · Native UI preview");
                cx.new(Preview::new)
            },
        )
        .expect("Could not open the Headroom preview window");
        cx.activate(true);
    });
}
