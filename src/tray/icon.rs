use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use async_channel::{Receiver, Sender};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETFOCUS, NIM_SETVERSION,
            NIN_POPUPOPEN, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
            Shell_NotifyIconGetRect, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use windows_sys::w;

use crate::domain::Page;

use super::Event;

pub(super) const TRAY_CLASS: *const u16 = w!("Headroom.NotificationArea");
const TRAY_CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
pub(super) const QUIT_ITEM: usize = 1;
pub(super) const SETTINGS_ITEM: usize = 2;
pub(super) const OPEN_ITEM: usize = 3;
const KEY_SELECT: u32 = NIN_SELECT + 1;

pub(super) struct Callbacks {
    pub(super) events: Sender<Event>,
    taskbar_created: u32,
}

pub(super) struct Tray {
    window: HWND,
    icon: HICON,
    pub(super) registered: bool,
    // The window procedure borrows this allocation until DestroyWindow returns.
    pub(super) callbacks: Box<Callbacks>,
}

impl Tray {
    pub(super) fn new() -> io::Result<(Self, Receiver<Event>)> {
        let (events, receiver) = async_channel::unbounded();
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
            callbacks,
        };
        let logo = include_bytes!("../../assets/headroom-tray.png");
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

    pub(super) fn register(&mut self) -> io::Result<()> {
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

    pub(super) fn icon_rect(&self, point: POINT) -> RECT {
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

    pub(super) fn show_menu(&self, point: POINT) -> i32 {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return 0;
        }
        unsafe {
            AppendMenuW(menu, MF_STRING, OPEN_ITEM, w!("Open Headroom"));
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
            let mut point = POINT {
                x: wparam as i16 as i32,
                y: (wparam >> 16) as i16 as i32,
            };
            if point.x == -1 && point.y == -1 {
                unsafe { GetCursorPos(&mut point) };
            }
            let event = match lparam as u16 as u32 {
                NIN_POPUPOPEN | KEY_SELECT => Some(Event::Activate(point)),
                WM_LBUTTONDBLCLK => Some(Event::Open(Page::Overview)),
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
