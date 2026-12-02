//! Cooperative lock for SMN/PCI register access.
//!
//! `ioctl_read_smn` drives the SMN index/data pair through PCI config space,
//! which is shared by every process on the machine. HWiNFO, LibreHardwareMonitor
//! and this crate all contend for it, so each read takes the documented
//! `\BaseNamedObjects\Access_PCI` mutex first. Skipping the lock lets two
//! readers interleave and produce garbage values or a hung bus.

use std::ffi::CString;

use crate::PawnIoError;
use crate::win;

/// The PCI/SMN lock both HWiNFO and LibreHardwareMonitor honour.
///
/// `Global\` resolves to `\BaseNamedObjects\` for a plain user process, which
/// is the name the other tools use.
pub const ACCESS_PCI_NAME: &str = "Global\\Access_PCI";

/// How long to wait for the lock before giving up and reporting the sensor
/// unavailable. Sensors poll once a second, so a short wait keeps the UI live.
pub const DEFAULT_TIMEOUT_MS: u32 = 100;

/// RAII guard over a named mutex.
///
/// The lock is created or opened on first use. If the object cannot be reached
/// at all, [`PciLock::new`] fails and the caller skips SMN reads; a *busy*
/// mutex is reported separately so a stuck owner cannot stall the app.
pub struct PciLock {
    handle: win::SendHandle,
    name: CString,
    timeout_ms: u32,
}

impl PciLock {
    /// Create or open `Global\Access_PCI`.
    pub fn new() -> Result<Self, PawnIoError> {
        Self::named(ACCESS_PCI_NAME, DEFAULT_TIMEOUT_MS)
    }

    /// Create or open an arbitrary mutex name.
    pub fn named(name: &str, timeout_ms: u32) -> Result<Self, PawnIoError> {
        let name = CString::new(name)
            .map_err(|_| PawnIoError::MutexUnavailable { name: name.to_owned(), code: 0 })?;
        let wide = win::wide(name.to_str().unwrap_or_default());

        // SAFETY: the name is NUL-terminated UTF-16; a null security
        // descriptor and a non-signalled, unowned mutex are the defaults.
        let raw = unsafe { win::CreateMutexW(core::ptr::null_mut(), 0, wide.as_ptr()) };
        if raw.is_null() {
            // SAFETY: no invariants; reads the calling thread's last error.
            let code = unsafe { win::GetLastError() };
            return Err(PawnIoError::MutexUnavailable {
                name: name.to_string_lossy().into_owned(),
                code,
            });
        }

        Ok(Self {
            handle: win::SendHandle(raw),
            name,
            timeout_ms,
        })
    }

    /// Wait for the lock, returning an RAII release guard.
    pub fn acquire(&self) -> Result<PciGuard<'_>, PawnIoError> {
        // SAFETY: `handle` is a live mutex handle owned by `self`.
        let r = unsafe { win::WaitForSingleObject(self.handle.0, self.timeout_ms) };
        match r {
            win::WAIT_OBJECT_0 | win::WAIT_ABANDONED => Ok(PciGuard { lock: self }),
            _ => Err(PawnIoError::MutexTimeout {
                name: self.name.to_string_lossy().into_owned(),
                timeout_ms: self.timeout_ms,
            }),
        }
    }
}

impl Drop for PciLock {
    fn drop(&mut self) {
        // SAFETY: `handle` was returned by `CreateMutexW` and is not used after.
        unsafe {
            win::CloseHandle(self.handle.0);
        }
    }
}

/// Held while a PCI/SMN transaction is in flight. Releases on drop.
pub struct PciGuard<'a> {
    lock: &'a PciLock,
}

impl Drop for PciGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: the guard only exists after a successful wait on this handle.
        unsafe {
            win::ReleaseMutex(self.lock.handle.0);
        }
    }
}
