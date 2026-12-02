//! Minimal `kernel32` / `advapi32` bindings shared by the PawnIO client.
//!
//! Only the handful of exports the driver client needs. Everything here is
//! `extern "system"`; on x64 that calling convention is nominal but kept for
//! correctness and a possible future 32-bit build.

use core::ffi::{CStr, c_void};
use core::mem::size_of;

use crate::PawnIoError;

/// A Win32 `HANDLE`.
pub type Handle = *mut c_void;

/// A `HANDLE` that may cross threads.
///
/// Handles are entries in a process-wide table, so a value produced on one
/// thread is usable on another. Rust blocks that only because the raw pointer
/// is not `Send`; the kernel already serialises the underlying object.
#[derive(Clone, Copy)]
pub struct SendHandle(pub Handle);

// SAFETY: handle values are process-global identifiers, not thread-affine pointers.
unsafe impl Send for SendHandle {}
// SAFETY: as above; concurrent use is serialised by the kernel object.
unsafe impl Sync for SendHandle {}

/// `LSTATUS` success code, returned by the registry functions.
pub const ERROR_SUCCESS: i32 = 0;

pub const SYNCHRONIZE: u32 = 0x0010_0000;
pub const MUTEX_MODIFY_STATE: u32 = 0x0000_0001;

pub const WAIT_OBJECT_0: u32 = 0x0000_0000;
pub const WAIT_ABANDONED: u32 = 0x0000_0080;

pub const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
pub const KEY_READ: u32 = 0x0002_0019;
pub const REG_SZ: u32 = 1;

// SAFETY: these are the documented exports with their real signatures; every
// call site passes arguments of the matching types.
#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetLastError() -> u32;
    pub fn CloseHandle(h: Handle) -> i32;

    pub fn LoadLibraryW(name: *const u16) -> Handle;
    pub fn GetProcAddress(module: Handle, name: *const i8) -> *mut c_void;

    pub fn CreateMutexW(attr: *mut c_void, owner: i32, name: *const u16) -> Handle;
    pub fn WaitForSingleObject(h: Handle, milliseconds: u32) -> u32;
    pub fn ReleaseMutex(h: Handle) -> i32;
}

// SAFETY: documented `advapi32` registry exports with their real signatures.
#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegOpenKeyExW(
        hkey: isize,
        subkey: *const u16,
        options: u32,
        sam: u32,
        out: *mut isize,
    ) -> i32;
    pub fn RegQueryValueExW(
        hkey: isize,
        name: *const u16,
        reserved: *mut u32,
        ty: *mut u32,
        data: *mut u8,
        size: *mut u32,
    ) -> i32;
    pub fn RegCloseKey(hkey: isize) -> i32;
}

/// Encode a Rust string as NUL-terminated UTF-16 for the `...W` APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `LoadLibraryW` by name or full path. Returns the module handle.
pub fn load_library(name: &str) -> Option<Handle> {
    // SAFETY: `wide` guarantees a NUL-terminated buffer for the call.
    let h = unsafe { LoadLibraryW(wide(name).as_ptr()) };
    (!h.is_null()).then_some(h)
}

/// Resolve a library symbol as a function pointer of type `T`.
///
/// # Safety
/// `T` must be the real `unsafe extern "system" fn` signature of `name`.
pub unsafe fn symbol<T>(lib: Handle, name: &CStr) -> Result<T, PawnIoError> {
    const {
        assert!(
            size_of::<T>() == size_of::<*mut c_void>(),
            "generic must be a pointer-sized function pointer"
        );
    }

    // SAFETY: `lib` is a live module handle; `name` is NUL-terminated by `CStr`.
    let p = unsafe { GetProcAddress(lib, name.as_ptr()) };
    if p.is_null() {
        return Err(PawnIoError::SymbolMissing(name.to_string_lossy().into_owned()));
    }

    // SAFETY: `p` is non-null and `T` is a pointer-sized function pointer.
    Ok(unsafe { core::mem::transmute_copy::<*mut c_void, T>(&p) })
}

/// Read a `REG_SZ` string from `HKLM\<subkey>`.
///
/// Returns `None` when the key or value is absent, which is the normal case
/// when PawnIO is not installed.
pub fn read_hklm_string(subkey: &str, value: &str) -> Option<String> {
    // SAFETY: every pointer is valid for its call; buffer lengths come from the
    // live vectors and the size reported by the registry.
    unsafe {
        let subkey_w = wide(subkey);
        let mut hkey: isize = 0;
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return None;
        }

        let name_w = wide(value);
        let mut ty: u32 = 0;
        let mut size: u32 = 0;

        // First call asks only for the byte length.
        let ok = RegQueryValueExW(
            hkey,
            name_w.as_ptr(),
            core::ptr::null_mut(),
            &mut ty,
            core::ptr::null_mut(),
            &mut size,
        ) == ERROR_SUCCESS
            && ty == REG_SZ
            && size >= 2;

        let mut out = None;
        if ok {
            let mut buf = vec![0u8; size as usize];
            if RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                core::ptr::null_mut(),
                &mut ty,
                buf.as_mut_ptr(),
                &mut size,
            ) == ERROR_SUCCESS
            {
                let units: Vec<u16> = buf
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
                out = String::from_utf16(&units[..end]).ok().filter(|s| !s.is_empty());
            }
        }

        RegCloseKey(hkey);
        out
    }
}
