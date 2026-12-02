//! System-wide hotkey used to enter and leave overlay mode.
//!
//! Overlay mode has no title bar, so the hotkey is the reliable way back: it
//! fires whichever window has focus, game included. The combination is chosen
//! in the app and kept in `%APPDATA%\pc-monitor\hotkey.txt`, so it survives a
//! restart without a settings format.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use eframe::egui;

const WM_HOTKEY: u32 = 0x0312;
/// `WM_APP + 1` — the UI thread asking the hotkey thread to re-register.
const WM_SET_COMBO: u32 = 0x8001;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_NOREPEAT: u32 = 0x4000;
const HOTKEY_ID: i32 = 1;
/// `HWND_MESSAGE` — the window exists only to receive messages.
const HWND_MESSAGE: isize = -3;

/// The key combination the overlay listens for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    /// Left or right Ctrl.
    pub ctrl: bool,
    /// Left or right Alt.
    pub alt: bool,
    /// Left or right Shift.
    pub shift: bool,
    /// Windows virtual-key code, e.g. `0x4F` for `O`.
    pub key: u32,
}

impl Combo {
    /// `Ctrl+Alt+O`, the combination the app ships with.
    pub const DEFAULT: Self = Self {
        ctrl: true,
        alt: true,
        shift: false,
        key: 0x4F,
    };

    /// At least one modifier has to be held: a bare key would swallow typing in
    /// every other program.
    pub fn is_valid(self) -> bool {
        self.ctrl || self.alt || self.shift
    }

    /// Display form, e.g. `Ctrl+Alt+O`.
    pub fn label(self) -> String {
        let mut text = String::new();
        if self.ctrl {
            text.push_str("Ctrl+");
        }
        if self.alt {
            text.push_str("Alt+");
        }
        if self.shift {
            text.push_str("Shift+");
        }
        text.push_str(&key_name(self.key));
        text
    }

    /// Parses the form [`Combo::label`] writes, for the saved file.
    pub fn parse(text: &str) -> Option<Self> {
        let mut combo = Self {
            ctrl: false,
            alt: false,
            shift: false,
            key: 0,
        };
        let mut parts = text.split('+').peekable();
        while let Some(part) = parts.next() {
            let part = part.trim();
            if parts.peek().is_none() {
                combo.key = key_code(part)?;
                break;
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => combo.ctrl = true,
                "alt" => combo.alt = true,
                "shift" => combo.shift = true,
                _ => return None,
            }
        }
        (combo.is_valid() && combo.key != 0).then_some(combo)
    }

    fn modifiers(self) -> u32 {
        let mut value = MOD_NOREPEAT;
        if self.ctrl {
            value |= MOD_CONTROL;
        }
        if self.alt {
            value |= MOD_ALT;
        }
        if self.shift {
            value |= MOD_SHIFT;
        }
        value
    }
}

/// Turns an egui key press into a combination, when the key is one the overlay
/// accepts (letters, digits and function keys).
pub fn combo_from_egui(key: egui::Key, ctrl: bool, alt: bool, shift: bool) -> Option<Combo> {
    let name = format!("{key:?}");
    let code = match name.strip_prefix("Num") {
        Some(digit) => key_code(digit)?,
        None => key_code(&name)?,
    };
    let combo = Combo {
        ctrl,
        alt,
        shift,
        key: code,
    };
    combo.is_valid().then_some(combo)
}

/// Virtual-key code for a key name (`A`, `7`, `F5`).
fn key_code(name: &str) -> Option<u32> {
    let name = name.trim();
    // `F` alone is a letter; `F5` is a function key.
    if let Some(digits) = name.strip_prefix('F').filter(|digits| !digits.is_empty()) {
        let number: u32 = digits.parse().ok()?;
        return (1..=24).contains(&number).then(|| 0x70 + number - 1);
    }
    let mut chars = name.chars();
    let ch = chars.next()?.to_ascii_uppercase();
    if chars.next().is_some() || !ch.is_ascii_alphanumeric() {
        return None;
    }
    Some(ch as u32)
}

/// Name for a virtual-key code, matching what [`key_code`] accepts.
fn key_name(key: u32) -> String {
    if let Some(ch) = char::from_u32(key) {
        if ch.is_ascii_alphanumeric() {
            return ch.to_string();
        }
    }
    if (0x70..=0x87).contains(&key) {
        return format!("F{}", key - 0x70 + 1);
    }
    "tecla".to_owned()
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
    fn RegisterHotKey(hwnd: Hwnd, id: i32, modifiers: u32, key: u32) -> i32;
    fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> i32;
    fn PostMessageW(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
    fn GetMessageW(message: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Msg) -> i32;
    fn DispatchMessageW(message: *const Msg) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hwnd;
}

/// Bumped by the window procedure, read by the UI thread.
static PRESSES: AtomicU32 = AtomicU32::new(0);

/// `1` while the system has the current combination registered.
static REGISTERED: AtomicU32 = AtomicU32::new(0);

/// The message-only window, so the UI thread can post to it.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Combination the hotkey thread should switch to.
static PENDING: Mutex<Option<Combo>> = Mutex::new(None);

unsafe extern "system" fn window_proc(
    hwnd: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_HOTKEY => {
            PRESSES.fetch_add(1, Ordering::Relaxed);
            0
        }
        WM_SET_COMBO => {
            let combo = PENDING
                .lock()
                .ok()
                .and_then(|mut slot| slot.take())
                .unwrap_or(Combo::DEFAULT);
            unsafe { register(hwnd, combo) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// Replaces the registration with `combo` and publishes whether it took.
unsafe fn register(hwnd: Hwnd, combo: Combo) {
    unsafe { UnregisterHotKey(hwnd, HOTKEY_ID) };
    let accepted = unsafe { RegisterHotKey(hwnd, HOTKEY_ID, combo.modifiers(), combo.key) } != 0;
    REGISTERED.store(u32::from(accepted), Ordering::Relaxed);
}

/// A registered hotkey, polled once per frame.
pub struct Hotkeys {
    seen: u32,
}

impl Hotkeys {
    /// Registers `combo` on its own thread, which owns the message loop.
    pub fn spawn(combo: Combo) -> Self {
        if let Ok(mut slot) = PENDING.lock() {
            *slot = Some(combo);
        }
        let _ = std::thread::Builder::new()
            .name("hotkey".to_owned())
            .spawn(|| unsafe { message_loop() });
        Self { seen: 0 }
    }

    /// `true` once the system has accepted the combination.
    ///
    /// Callers show this as a warning: while it is `false` another program owns
    /// the combination, and the button that leaves the overlay is the way back.
    pub fn registered(&self) -> bool {
        REGISTERED.load(Ordering::Relaxed) > 0
    }

    /// Asks the hotkey thread for a different combination.
    pub fn set_combo(&self, combo: Combo) {
        if let Ok(mut slot) = PENDING.lock() {
            *slot = Some(combo);
        }
        let window = WINDOW.load(Ordering::Relaxed);
        if window != 0 {
            unsafe { PostMessageW(window as Hwnd, WM_SET_COMBO, 0, 0) };
        }
    }

    /// `true` on the frame the hotkey was pressed.
    pub fn pressed(&mut self) -> bool {
        let now = PRESSES.load(Ordering::Relaxed);
        if now == self.seen {
            return false;
        }
        self.seen = now;
        true
    }
}

unsafe fn message_loop() {
    let class_name = wide("pc-monitor-hotkey");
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
            HWND_MESSAGE as Hwnd,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if window.is_null() {
        return;
    }
    WINDOW.store(window as isize, Ordering::Relaxed);

    let combo = PENDING
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .unwrap_or(Combo::DEFAULT);
    unsafe { register(window, combo) };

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

/// `%APPDATA%\pc-monitor\hotkey.txt`.
fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("pc-monitor").join("hotkey.txt"))
}

/// The saved combination, or the default when nothing usable is saved.
pub fn load() -> Combo {
    config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| Combo::parse(text.trim()))
        .unwrap_or(Combo::DEFAULT)
}

/// Saves the combination. A failure is ignored: the only cost is picking it
/// again after a restart.
pub fn save(combo: Combo) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{}\n", combo.label()));
}

/// NUL-terminated UTF-16 for the `...W` APIs.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
