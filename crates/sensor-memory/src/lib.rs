//! Physical-memory usage from `GlobalMemoryStatusEx`.
//!
//! `used = total - available` matches Task Manager's "In use" figure. Page
//! file usage is deliberately ignored.

use std::fmt;

/// `MEMORYSTATUSEX`; `length` must be set to `size_of::<Self>()` before the call.
#[repr(C)]
#[derive(Default)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
}

/// A snapshot of physical memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// Installed physical memory, in bytes.
    pub total_bytes: u64,
    /// Memory currently available to the system, in bytes.
    pub available_bytes: u64,
}

impl Memory {
    /// Bytes in use (`total - available`).
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    /// Fraction of memory in use, 0.0 to 100.0.
    pub fn used_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            self.used_bytes() as f32 / self.total_bytes as f32 * 100.0
        }
    }
}

/// Read the current physical-memory usage.
pub fn memory() -> Result<Memory, MemoryError> {
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        return Err(MemoryError);
    }
    Ok(Memory {
        total_bytes: status.total_phys,
        available_bytes: status.avail_phys,
    })
}

/// `GlobalMemoryStatusEx` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryError;

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GlobalMemoryStatusEx failed")
    }
}

impl std::error::Error for MemoryError {}