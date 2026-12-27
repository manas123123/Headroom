use std::{
    error::Error,
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use async_channel::{Receiver, Sender};
use gpui::{
    App, AsyncApp, Bounds, Window, WindowBounds, WindowKind, WindowOptions, point, prelude::*, px,
    size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromRect, SetWindowRgn,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETFOCUS, NIM_SETVERSION,
            NIN_POPUPOPEN, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
            Shell_NotifyIconGetRect, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use windows_sys::w;

use crate::{model::Skin, ui::Preview};

const TRAY_CLASS: *const u16 = w!("Headroom.NotificationArea");
const TRAY_CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
const QUIT_ITEM: usize = 1;
const SETTINGS_ITEM: usize = 2;
const KEY_SELECT: u32 = NIN_SELECT + 1;
const POPUP_HEIGHT: f32 = 272.;

enum Event {
    Activate(POINT),
    Settings,
    Menu(POINT),
    ExplorerStarted,
    Quit,
}

struct Callbacks {
    events: Sender<Event>,
    taskbar_created: u32,
}

struct Tray {
    window: HWND,
    icon: HICON,
    registered: bool,
    // The window procedure borrows this allocation until DestroyWindow returns.
    _callbacks: Box<Callbacks>,
}

impl Tray {
    fn new() -> io::Result<(Self, Receiver<Event>)> {
        let (events, receiver) = async_channel::unbounded();
        // A hidden top-level window can receive Explorer's TaskbarCreated broadcast.
        let window_class = WNDCLASSW {
            hInstance: unsafe { GetModuleHandleW(null()) },
            lpfnWndProc: Some(window_proc),
            lpszClassName: TRAY_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&window_class) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let callbacks = Box::new(Callbacks {
            events,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        });
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                TRAY_CLASS,
                w!("Headroom notification area"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                window_class.hInstance,
                (&*callbacks as *const Callbacks).cast(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut tray = Self {
            window,
            icon: null_mut(),
            registered: false,
            _callbacks: callbacks,
        };
        let logo = include_bytes!("../assets/headroom-tray.png");
        tray.icon = unsafe {
            CreateIconFromResourceEx(logo.as_ptr(), logo.len() as u32, 1, 0x0003_0000, 0, 0, 0)
        };
        if tray.icon.is_null() {
            return Err(io::Error::last_os_error());
        }
        tray.register()?;
        Ok((tray, receiver))
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: ICON_ID,
            ..Default::default()
        }
    }

    fn register(&mut self) -> io::Result<()> {
        let mut data = self.icon_data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY_CALLBACK;
        data.hIcon = self.icon;
        for (slot, letter) in data.szTip.iter_mut().zip("Headroom".encode_utf16()) {
            *slot = letter;
        }
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
            return Err(io::Error::other(
                "Windows could not add the Headroom tray icon.",
            ));
        }
        self.registered = true;
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        if unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) } == 0 {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
            self.registered = false;
            return Err(io::Error::other(
                "Windows could not configure tray icon events.",
            ));
        }
        Ok(())
    }

    fn icon_rect(&self, point: POINT) -> RECT {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.window,
            uID: ICON_ID,
            ..Default::default()
        };
        let mut bounds = RECT::default();
        if unsafe { Shell_NotifyIconGetRect(&id, &mut bounds) } >= 0 && bounds.right > bounds.left {
            bounds
        } else {
            RECT {
                left: point.x,
                top: point.y,
                right: point.x + 1,
                bottom: point.y + 1,
            }
        }
    }

    fn show_menu(&self, point: POINT) -> i32 {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return 0;
        }
        // The Shell gives this process foreground permission for the context-menu callback.
        unsafe {
            AppendMenuW(menu, MF_STRING, SETTINGS_ITEM, w!("Settings"));
            AppendMenuW(menu, MF_STRING, QUIT_ITEM, w!("Quit"));
            SetForegroundWindow(self.window);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            );
            PostMessageW(self.window, WM_NULL, 0, 0);
            DestroyMenu(menu);
            if selected == 0 {
                Shell_NotifyIconW(NIM_SETFOCUS, &self.icon_data());
            }
            selected
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.registered {
                Shell_NotifyIconW(NIM_DELETE, &self.icon_data());
            }
            DestroyWindow(self.window);
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // CreateWindowExW passes a pointer to the Tray-owned callbacks.
        let create = unsafe { &*(lparam as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize) };
    }
    let callbacks =
        unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Callbacks).as_ref() };
    if let Some(callbacks) = callbacks {
        if message == WM_CLOSE {
            let _ = callbacks.events.try_send(Event::Quit);
            return 0;
        }
        if message != 0 && message == callbacks.taskbar_created {
            let _ = callbacks.events.try_send(Event::ExplorerStarted);
            return 0;
        }
        if message == TRAY_CALLBACK && ((lparam as u32) >> 16) == ICON_ID {
            // Version 4 places the event and icon ID in lParam and signed screen coordinates in wParam.
            let mut point = POINT {
                x: wparam as i16 as i32,
                y: (wparam >> 16) as i16 as i32,
            };
            if point.x == -1 && point.y == -1 {
                unsafe { GetCursorPos(&mut point) };
            }
            let event = match lparam as u16 as u32 {
                NIN_POPUPOPEN | KEY_SELECT => Some(Event::Activate(point)),
                WM_LBUTTONDBLCLK => Some(Event::Settings),
                WM_CONTEXTMENU => Some(Event::Menu(point)),
                _ => None,
            };
            if let Some(event) = event {
                let _ = callbacks.events.try_send(event);
            }
            return 0;
        }
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn popup_placement(anchor: RECT) -> io::Result<(RECT, i32)> {
    let monitor = unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let dpi_result =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale = if dpi_result >= 0 && dpi_x > 0 {
        dpi_x as f32 / 96.
    } else {
        1.
    };
    Ok((
        place_in_work_area(anchor, info.rcWork, scale),
        (32.4 * scale).round() as i32,
    ))
}

fn place_in_work_area(anchor: RECT, work: RECT, scale: f32) -> RECT {
    let gap = (8. * scale).round() as i32;
    let width = ((Skin::Inline.width() * scale).round() as i32).min(work.right - work.left);
    let height = ((POPUP_HEIGHT * scale).round() as i32).min(work.bottom - work.top);
    let center_x = anchor.left + (anchor.right - anchor.left) / 2;
    let center_y = anchor.top + (anchor.bottom - anchor.top) / 2;
    let (left, top) = if center_x < work.left {
        (anchor.right + gap, anchor.bottom - height)
    } else if center_x >= work.right {
        (anchor.left - gap - width, anchor.bottom - height)
    } else if center_y < work.top || anchor.top - gap - height < work.top {
        (anchor.right - width, anchor.bottom + gap)
    } else {
        (anchor.right - width, anchor.top - gap - height)
    };
    let left = left.clamp(work.left, work.right - width);
    let top = top.clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn native_handle(window: &Window) -> io::Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| io::Error::other(format!("Unable to get the popup window: {error}")))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(raw) => Ok(raw.hwnd.get() as HWND),
        _ => Err(io::Error::other("The popup has no Windows handle.")),
    }
}

pub fn hide_popup(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
    }
}

pub fn open_settings(cx: &mut App) -> gpui::Result<()> {
    let bounds = Bounds::centered(None, size(px(900.), px(680.)), cx);
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        |window, cx| {
            window.set_window_title("Headroom Settings");
            cx.new(Preview::new_settings)
        },
    )?;
    let hwnd = window.update(cx, |_, window, _| native_handle(window))??;
    unsafe {
        ShowWindowAsync(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn create_popup(cx: &mut AsyncApp) -> Result<HWND, Box<dyn Error>> {
    let handle = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(Skin::Inline.width()), px(POPUP_HEIGHT)),
                })),
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom Quotas");
                window.on_window_should_close(cx, |window, _| {
                    hide_popup(window);
                    false
                });
                cx.new(|cx| Preview::new_tray_popup(window, cx))
            },
        )
    })??;
    Ok(handle.update(cx, |_, window, _| native_handle(window))??)
}

fn show_popup(hwnd: HWND, anchor: RECT) -> io::Result<()> {
    let (bounds, corner_diameter) = popup_placement(anchor)?;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    unsafe {
        // Move the hidden window first so GPUI can process a monitor DPI change.
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            width,
            height,
            SWP_NOACTIVATE,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let region = CreateRoundRectRgn(
            0,
            0,
            width + 1,
            height + 1,
            corner_diameter,
            corner_diameter,
        );
        if !region.is_null() && SetWindowRgn(hwnd, region, 0) == 0 {
            DeleteObject(region);
        }
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            width,
            height,
            SWP_SHOWWINDOW,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn show_error(error: &dyn Error) {
    let message: Vec<_> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            w!("Headroom"),
            MB_OK | MB_ICONERROR,
        )
    };
}

pub fn run(cx: &mut App) {
    if !unsafe { FindWindowW(TRAY_CLASS, null()) }.is_null() {
        cx.quit();
        return;
    }
    let (mut tray, events) = match Tray::new() {
        Ok(tray) => tray,
        Err(error) => {
            show_error(&error);
            cx.quit();
            return;
        }
    };
    cx.spawn(async move |cx| {
        // GPUI 0.2.2 quits on Windows when its last window is destroyed.
        // Keep the lazily created popup hidden between activations.
        let mut popup: Option<HWND> = None;
        let mut pointer_tracking = None;
        while let Ok(event) = events.recv().await {
            match event {
                Event::Activate(point) => {
                    if popup.is_none() {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Some(window) = popup {
                        if unsafe { IsWindowVisible(window) } == 0 {
                            let anchor = tray.icon_rect(point);
                            let icon_surface = unsafe {
                                WindowFromPoint(POINT {
                                    x: anchor.left + (anchor.right - anchor.left) / 2,
                                    y: anchor.top + (anchor.bottom - anchor.top) / 2,
                                })
                            };
                            if let Err(error) = show_popup(window, anchor) {
                                show_error(&error);
                                continue;
                            }
                            pointer_tracking = Some(cx.spawn(async move |cx| {
                                let mut outside_ticks = 0;
                                while unsafe { IsWindowVisible(window) } != 0 {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(75))
                                        .await;
                                    let mut cursor = POINT::default();
                                    let mut bounds = RECT::default();
                                    if unsafe {
                                        GetCursorPos(&mut cursor) == 0
                                            || GetWindowRect(window, &mut bounds) == 0
                                    } {
                                        break;
                                    }
                                    let contains = |rect: RECT| {
                                        cursor.x >= rect.left
                                            && cursor.x < rect.right
                                            && cursor.y >= rect.top
                                            && cursor.y < rect.bottom
                                    };
                                    let over_icon = contains(anchor)
                                        && unsafe { WindowFromPoint(cursor) } == icon_surface;
                                    if over_icon || contains(bounds) {
                                        outside_ticks = 0;
                                    } else {
                                        outside_ticks += 1;
                                        if outside_ticks == 4 {
                                            unsafe { ShowWindowAsync(window, SW_HIDE) };
                                            break;
                                        }
                                    }
                                }
                            }));
                        }
                    }
                }
                Event::Menu(point) => {
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    }
                    let selected = tray.show_menu(point) as usize;
                    if selected == QUIT_ITEM {
                        break;
                    }
                    if selected == SETTINGS_ITEM {
                        let _ = tray._callbacks.events.try_send(Event::Settings);
                    }
                }
                Event::Settings => {
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    } else {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Ok(Err(error)) = cx.update(open_settings) {
                        show_error(error.as_ref());
                    }
                }
                Event::ExplorerStarted => {
                    tray.registered = false;
                    if let Err(error) = tray.register() {
                        show_error(&error);
                        break;
                    }
                }
                Event::Quit => break,
            }
        }
        drop(pointer_tracking);
        if let Some(window) = popup {
            unsafe { ShowWindow(window, SW_HIDE) };
        }
        drop(tray);
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_above_a_bottom_tray_on_a_scaled_monitor() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let icon = RECT {
            left: -55,
            top: 1048,
            right: -35,
            bottom: 1068,
        };
        let popup = place_in_work_area(icon, work, 1.25);
        assert_eq!(popup.right, icon.right);
        assert_eq!(popup.right - popup.left, 360);
        assert_eq!(popup.bottom, 1038);
    }

    #[test]
    fn positions_below_a_top_tray_and_clamps_horizontal_overhang() {
        let work = RECT {
            left: 0,
            top: 40,
            right: 1280,
            bottom: 800,
        };
        let icon = RECT {
            left: 30,
            top: 8,
            right: 50,
            bottom: 28,
        };
        let popup = place_in_work_area(icon, work, 1.);
        assert_eq!(popup.left, work.left);
        assert_eq!(popup.top, work.top);
    }
}
