//! Keeps the overlay window from being dragged off the monitor it sits on.
//!
//! The egui viewport reports sizes in points and knows nothing about a monitor's
//! origin, so the bounds check is done on the real OS window: the monitor is
//! looked up from the window handle, and the window is pushed back inside its
//! full area when a drag has taken it past an edge.

use std::ffi::c_void;

type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}

impl Default for MonitorInfo {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
        }
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MonitorFromWindow(window: Hwnd, flags: u32) -> Hwnd;
    fn GetMonitorInfoW(monitor: Hwnd, info: *mut MonitorInfo) -> i32;
    fn GetWindowRect(window: Hwnd, rect: *mut Rect) -> i32;
    fn SetWindowPos(
        window: Hwnd,
        insert_after: Hwnd,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

/// Closest monitor when the window straddles two.
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

/// Moves `window` back inside its monitor when it has been pushed past an edge.
///
/// The whole window stays on screen: only its own position changes, never its
/// size. A no-op when the window is already inside, and on a monitor lookup
/// failure, so a drag is never blocked by a missing monitor.
pub fn clamp_to_monitor(window: isize) {
    let handle = window as Hwnd;
    if handle.is_null() {
        return;
    }

    let mut bounds = Rect::default();
    let mut info = MonitorInfo::default();
    unsafe {
        if GetWindowRect(handle, &mut bounds) == 0 {
            return;
        }
        let monitor = MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
    }

    let area = info.monitor;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let x = bounds
        .left
        .clamp(area.left, (area.right - width).max(area.left));
    let y = bounds
        .top
        .clamp(area.top, (area.bottom - height).max(area.top));
    if x == bounds.left && y == bounds.top {
        return;
    }

    unsafe {
        SetWindowPos(
            handle,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
