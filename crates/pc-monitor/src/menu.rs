//! Native Windows context menu for the overlay strip.
//!
//! The overlay window is only ~28 px tall, so an egui menu drawn inside it is
//! clipped away. This asks the shell for the real menu instead: it renders like
//! every other right-click menu, can extend past the window, and dismisses the
//! way Windows menus do.

use std::ffi::c_void;

use crate::overlay::Action;

type Hwnd = *mut c_void;
type Hmenu = *mut c_void;
type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

const CLASS_NAME: &str = "pc-monitor-menu";

const MF_STRING: u32 = 0x0000_0000;
const TPM_RETURNCMD: u32 = 0x0000_0100;
const TPM_NONOTIFY: u32 = 0x0000_0080;
const TPM_RIGHTBUTTON: u32 = 0x0000_0002;
const WM_NULL: u32 = 0x0000_0000;
const WS_POPUP: u32 = 0x8000_0000;

const ID_LOCK: usize = 1;
const ID_SHOW: usize = 2;

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct WindowClassW {
    style: u32,
    window_proc: Option<WndProc>,
    class_extra: i32,
    window_extra: i32,
    instance: Hwnd,
    icon: Hwnd,
    cursor: Hwnd,
    background: Hwnd,
    menu_name: *const u16,
    class_name: *const u16,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetCursorPos(point: *mut Point) -> i32;
    fn CreatePopupMenu() -> Hmenu;
    fn AppendMenuW(menu: Hmenu, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenuEx(
        menu: Hmenu,
        flags: u32,
        x: i32,
        y: i32,
        window: Hwnd,
        params: *const c_void,
    ) -> i32;
    fn DestroyMenu(menu: Hmenu) -> i32;
    fn DestroyWindow(window: Hwnd) -> i32;
    fn SetForegroundWindow(window: Hwnd) -> i32;
    fn PostMessageW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
    fn RegisterClassW(class: *const WindowClassW) -> u16;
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
    fn DefWindowProcW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hwnd;
}

/// Show the menu at the mouse and return what the user picked.
///
/// `locked` only selects the label of the lock entry. `None` means the user
/// dismissed the menu or the menu could not be created.
pub fn show(locked: bool) -> Option<Action> {
    unsafe { show_unsafe(locked) }
}

unsafe fn show_unsafe(locked: bool) -> Option<Action> {
    let mut point = Point::default();
    if unsafe { GetCursorPos(&mut point) } == 0 {
        return None;
    }

    let owner = unsafe { owner_window() }?;
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        unsafe { DestroyWindow(owner) };
        return None;
    }

    let lock_label = wide(if locked {
        "Destravar posição"
    } else {
        "Travar posição"
    });
    let show_label = wide("Voltar à janela");
    unsafe {
        AppendMenuW(menu, MF_STRING, ID_LOCK, lock_label.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_SHOW, show_label.as_ptr());
        // Without foreground ownership the menu stays up until the mouse moves
        // back into this process; the trailing WM_NULL dismisses it properly.
        SetForegroundWindow(owner);
    }

    let chosen = unsafe {
        TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            owner,
            std::ptr::null(),
        )
    };

    unsafe {
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        DestroyWindow(owner);
    }

    match chosen as usize {
        ID_LOCK => Some(Action::ToggleLock),
        ID_SHOW => Some(Action::ShowWindow),
        _ => None,
    }
}

/// Create the invisible owner window the menu attaches to.
///
/// The menu needs an owning window for foreground and dismissal handling; a
/// one-pixel hidden popup is enough and never shows on screen.
unsafe fn owner_window() -> Option<Hwnd> {
    let class = wide(CLASS_NAME);
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_struct = WindowClassW {
        style: 0,
        window_proc: Some(window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: std::ptr::null_mut(),
        cursor: std::ptr::null_mut(),
        background: std::ptr::null_mut(),
        menu_name: std::ptr::null(),
        class_name: class.as_ptr(),
    };
    // Fails with "class already exists" after the first call; that is fine.
    unsafe { RegisterClassW(&class_struct) };

    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        )
    };
    if window.is_null() { None } else { Some(window) }
}

unsafe extern "system" fn window_proc(
    window: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}