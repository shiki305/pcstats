//! The notification-area icon and the menu behind it.
//!
//! The icon lives on its own thread: that thread owns a hidden window and the
//! message loop that receives the clicks, while the app reads the chosen
//! command from an atomic once per frame. It is the same shape the hotkey
//! thread uses, and it means the UI thread never has to pump the clicks itself.

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

/// `WM_APP + 3` — the message the shell sends for a click on the icon.
const WM_TRAY: u32 = 0x8003;
const WM_CLOSE: u32 = 0x0010;
const WM_DESTROY: u32 = 0x0002;
const WM_NULL: u32 = 0x0000;

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007B;

/// `Shell_NotifyIcon` verbs.
const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;

/// Which parts of the icon data the call should use.
const NIF_MESSAGE: u32 = 0x0001;
const NIF_ICON: u32 = 0x0002;
const NIF_TIP: u32 = 0x0004;

/// `TrackPopupMenu` flags: the menu is dismissable, reports the choice through
/// its return value, and sends no `WM_COMMAND`.
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_NONOTIFY: u32 = 0x0080;
const TPM_RETURNCMD: u32 = 0x0100;

/// `MF_STRING`, the default item type.
const MF_STRING: u32 = 0x0000;

/// The generic application icon; the executable ships none of its own.
const IDI_APPLICATION: usize = 32512;

/// Text shown when the pointer rests on the icon.
const TOOLTIP: &str = "Monitor de hardware";

/// Menu item identifiers.
const MENU_SHOW: usize = 1;
const MENU_TOGGLE: usize = 2;
const MENU_QUIT: usize = 3;

/// What the user asked for from the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Bring the window back.
    Show,
    /// Switch between the window and the strip.
    ToggleOverlay,
    /// Leave for good.
    Quit,
}

impl Command {
    fn code(self) -> u32 {
        match self {
            Self::Show => 1,
            Self::ToggleOverlay => 2,
            Self::Quit => 3,
        }
    }

    fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Show),
            2 => Some(Self::ToggleOverlay),
            3 => Some(Self::Quit),
            _ => None,
        }
    }
}

/// Command waiting to be read by the UI thread; `0` means none.
static COMMAND: AtomicU32 = AtomicU32::new(0);

/// `1` once the shell has accepted the icon.
static AVAILABLE: AtomicU32 = AtomicU32::new(0);

/// The tray window, so the UI thread can ask for the icon's removal.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// The `TaskbarCreated` message id, for an Explorer restart.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// The main window, so a click can bring it back even when the frame loop is
/// not running.
static MAIN: AtomicIsize = AtomicIsize::new(0);

/// The icon in the notification area.
pub struct Tray;

impl Tray {
    /// Adds the icon on its own thread, which owns the message loop.
    ///
    /// `main` is the window the icon brings back: the notification area is
    /// handled on its own thread, so a click has to be able to restore the
    /// window without waiting for the UI thread.
    pub fn spawn(main: isize) -> Self {
        MAIN.store(main, Ordering::Relaxed);
        let _ = std::thread::Builder::new()
            .name("tray".to_owned())
            .spawn(message_loop);
        Self
    }

    /// `true` once the shell holds the icon.
    ///
    /// While it is `false` the close button has to close the app for real: with
    /// no icon to restore it from, hiding the window would strand the user.
    pub fn available(&self) -> bool {
        AVAILABLE.load(Ordering::Relaxed) > 0
    }

    /// The command picked since the last call, if any.
    pub fn command(&self) -> Option<Command> {
        Command::from_code(COMMAND.swap(0, Ordering::Relaxed))
    }
}

impl Drop for Tray {
    /// Asks the tray thread to take the icon down again.
    fn drop(&mut self) {
        let window = WINDOW.load(Ordering::Relaxed);
        if window != 0 {
            unsafe { PostMessageW(window as Hwnd, WM_CLOSE, 0, 0) };
        }
    }
}

type Hwnd = *mut c_void;
type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Hwnd,
    icon: Hwnd,
    cursor: Hwnd,
    background: Hwnd,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    _pad: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point_x: i32,
    point_y: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

/// `NOTIFYICONDATAW` in its `Vista`-and-later form.
#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: Hwnd,
    id: u32,
    flags: u32,
    callback_message: u32,
    icon: Hwnd,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: [u8; 16],
    balloon_icon: Hwnd,
}

impl NotifyIconDataW {
    fn new(hwnd: Hwnd, icon: Hwnd) -> Self {
        let mut tip = [0u16; 128];
        for (slot, unit) in tip.iter_mut().zip(TOOLTIP.encode_utf16()) {
            *slot = unit;
        }
        Self {
            cb_size: std::mem::size_of::<Self>() as u32,
            hwnd,
            id: 1,
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            callback_message: WM_TRAY,
            icon,
            tip,
            state: 0,
            state_mask: 0,
            info: [0; 256],
            timeout: 0,
            info_title: [0; 64],
            info_flags: 0,
            guid: [0; 16],
            balloon_icon: std::ptr::null_mut(),
        }
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: Hwnd,
        instance: Hwnd,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn GetMessageW(message: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Msg) -> i32;
    fn DispatchMessageW(message: *const Msg) -> isize;
    fn PostMessageW(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn RegisterWindowMessageW(text: *const u16) -> u32;
    fn LoadIconW(instance: Hwnd, name: *const u16) -> Hwnd;
    fn CreatePopupMenu() -> Hwnd;
    fn AppendMenuW(menu: Hwnd, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: Hwnd) -> i32;
    fn TrackPopupMenu(
        menu: Hwnd,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Hwnd,
        rect: *const c_void,
    ) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hwnd;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
}

unsafe extern "system" fn window_proc(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
    let taskbar_created = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_created != 0 && message == taskbar_created {
        // Explorer restarted and dropped every icon with it; put ours back.
        add_icon(hwnd);
        return 0;
    }
    match message {
        WM_TRAY => {
            // The shell reports the event in `wparam`; some builds put it in
            // `lparam`, so both are accepted.
            let from_wparam = (wparam as u32) & 0xFFFF;
            let event = if is_mouse_message(from_wparam) {
                from_wparam
            } else {
                (lparam as u32) & 0xFFFF
            };
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    // Restoring here keeps the icon working even if the frame
                    // loop happened to be idle.
                    wake_main();
                    publish(Command::Show);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            remove_icon(hwnd);
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// The mouse messages the icon reports, used to tell which field holds the
/// event.
fn is_mouse_message(event: u32) -> bool {
    matches!(
        event,
        WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP | WM_CONTEXTMENU
    )
}

/// Stores the command for the UI thread to pick up on its next frame.
fn publish(command: Command) {
    COMMAND.store(command.code(), Ordering::Relaxed);
}

/// Adds the icon and records whether the shell took it.
fn add_icon(hwnd: Hwnd) -> bool {
    let icon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION as *const u16) };
    let mut data = NotifyIconDataW::new(hwnd, icon);
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &mut data) } != 0;
    AVAILABLE.store(u32::from(added), Ordering::Relaxed);
    added
}

/// Takes the icon down and forgets it.
fn remove_icon(hwnd: Hwnd) {
    let mut data = NotifyIconDataW::new(hwnd, std::ptr::null_mut());
    data.flags = 0;
    unsafe { Shell_NotifyIconW(NIM_DELETE, &mut data) };
    AVAILABLE.store(0, Ordering::Relaxed);
}

/// Opens the context menu at the pointer and publishes whatever it returns.
fn show_menu(hwnd: Hwnd) {
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    let show = wide("Mostrar janela");
    let toggle = wide("Mostrar ou ocultar o overlay");
    let quit = wide("Sair");
    unsafe {
        AppendMenuW(menu, MF_STRING, MENU_SHOW, show.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_TOGGLE, toggle.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
    }

    let mut point = Point { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut point) };
    // Without this the menu can stay on screen after the click: the shell only
    // dismisses it once its owner is the foreground window.
    unsafe { SetForegroundWindow(hwnd) };
    let chosen = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            std::ptr::null(),
        )
    };
    unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
    unsafe { DestroyMenu(menu) };

    match chosen as usize {
        MENU_SHOW => {
            wake_main();
            publish(Command::Show);
        }
        MENU_TOGGLE => {
            wake_main();
            publish(Command::ToggleOverlay);
        }
        MENU_QUIT => {
            // The window has to be on screen for the frame loop to run the
            // revert before the app exits.
            wake_main();
            publish(Command::Quit);
        }
        _ => {}
    }
}

/// Brings the main window back from wherever it is parked.
fn wake_main() {
    let main = MAIN.load(Ordering::Relaxed);
    if main != 0 {
        crate::park::restore(main);
    }
}

fn message_loop() {
    let class_name = wide("pc-monitor-tray");
    let class = WndClassW {
        style: 0,
        wnd_proc: Some(window_proc),
        cls_extra: 0,
        wnd_extra: 0,
        instance: unsafe { GetModuleHandleW(std::ptr::null()) },
        icon: std::ptr::null_mut(),
        cursor: std::ptr::null_mut(),
        background: std::ptr::null_mut(),
        menu_name: std::ptr::null(),
        class_name: class_name.as_ptr(),
    };
    unsafe { RegisterClassW(&class) };

    // A top-level window created without `WS_VISIBLE`: it never shows, but it
    // does receive the icon's callbacks, which a message-only window does not
    // do reliably.
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if window.is_null() {
        return;
    }
    WINDOW.store(window as isize, Ordering::Relaxed);

    // Registered before the icon is added, so no restart is missed.
    let taskbar = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    TASKBAR_CREATED.store(taskbar, Ordering::Relaxed);

    add_icon(window);

    let mut message = Msg {
        hwnd: std::ptr::null_mut(),
        message: 0,
        _pad: 0,
        wparam: 0,
        lparam: 0,
        time: 0,
        point_x: 0,
        point_y: 0,
    };
    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// NUL-terminated UTF-16 for the `...W` APIs.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
