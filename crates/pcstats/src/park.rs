//! Parking the window in the notification area without stopping the app.
//!
//! The frame loop only runs while the window is visible: Windows delivers no
//! `WM_PAINT` to a hidden one, so `ViewportCommand::Visible(false)` would stop
//! the sensor loop, the CSV and the automatic revert with it. Parking keeps the
//! window visible to the system and moves it off the desktop instead, with the
//! taskbar button taken away.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// `GWL_EXSTYLE`: the extended window style.
const GWL_EXSTYLE: i32 = -20;
/// A tool window has no taskbar button of its own.
const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_SHOWWINDOW: u32 = 0x0040;

const SW_SHOWNORMAL: i32 = 1;
const SW_RESTORE: i32 = 9;

/// Where the parked window goes: outside any monitor layout Windows accepts.
const OFFSCREEN: i32 = -32_000;

/// Last on-screen position, kept so the window comes back where it was.
static LEFT: AtomicI32 = AtomicI32::new(0);
static TOP: AtomicI32 = AtomicI32::new(0);
static WIDTH: AtomicI32 = AtomicI32::new(0);
static HEIGHT: AtomicI32 = AtomicI32::new(0);

/// `true` between [`park`] and [`restore`].
static PARKED: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

type Hwnd = *mut std::ffi::c_void;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn SetWindowPos(
        hwnd: Hwnd,
        after: Hwnd,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn GetWindowLongW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
}

/// Moves the window off the desktop and drops its taskbar button.
pub fn park(hwnd: isize) -> bool {
    if hwnd == 0 || PARKED.swap(true, Ordering::SeqCst) {
        return false;
    }
    let handle = hwnd as Hwnd;
    let mut rect = Rect::default();
    unsafe {
        // A minimised window reports the iconic rectangle, which is off screen
        // already and has no usable size; bring it back before measuring.
        if IsIconic(handle) != 0 {
            ShowWindow(handle, SW_RESTORE);
        }
        if GetWindowRect(handle, &mut rect) != 0 {
            LEFT.store(rect.left, Ordering::Relaxed);
            TOP.store(rect.top, Ordering::Relaxed);
            WIDTH.store(rect.right - rect.left, Ordering::Relaxed);
            HEIGHT.store(rect.bottom - rect.top, Ordering::Relaxed);
        }
        let style = GetWindowLongW(handle, GWL_EXSTYLE);
        SetWindowLongW(handle, GWL_EXSTYLE, style | WS_EX_TOOLWINDOW);
        SetWindowPos(
            handle,
            std::ptr::null_mut(),
            OFFSCREEN,
            OFFSCREEN,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    true
}

/// Brings the window back to where it was and gives it the focus.
pub fn restore(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    let handle = hwnd as Hwnd;
    if !PARKED.swap(false, Ordering::SeqCst) {
        // Already on screen; only make sure it is in front.
        unsafe { SetForegroundWindow(handle) };
        return false;
    }
    let (left, top) = (LEFT.load(Ordering::Relaxed), TOP.load(Ordering::Relaxed));
    let (width, height) = (WIDTH.load(Ordering::Relaxed), HEIGHT.load(Ordering::Relaxed));
    unsafe {
        let style = GetWindowLongW(handle, GWL_EXSTYLE);
        SetWindowLongW(handle, GWL_EXSTYLE, style & !WS_EX_TOOLWINDOW);
        ShowWindow(handle, SW_RESTORE);
        if width > 0 && height > 0 {
            SetWindowPos(
                handle,
                std::ptr::null_mut(),
                left,
                top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        } else {
            ShowWindow(handle, SW_SHOWNORMAL);
        }
        SetForegroundWindow(handle);
    }
    true
}
