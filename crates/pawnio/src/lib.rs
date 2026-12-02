//! Safe Rust client for the [PawnIO](https://pawnio.eu) signed kernel driver.
//!
//! PawnIO runs small sandboxed modules, written in the Pawn language, inside a
//! Microsoft-signed kernel driver. It is the modern replacement for WinRing0
//! (which Microsoft blocklisted as a vulnerable driver) and is what
//! LibreHardwareMonitor itself uses for register-level access. This crate does
//! only what a sensor reader needs: load a bundled module and call its
//! `ioctl_*` functions.
//!
//! # Trust model
//!
//! [`PawnIo::open`] loads a module blob that then runs with the driver's
//! privileges. Only load blobs you trust. This crate ships none of its own, so
//! a caller wanting the AMD sensor modules can point at a vendored copy of
//! `PawnIO.Modules` (LGPL-2.1).
//!
//! # Failure policy
//!
//! Nothing panics on a driver problem. A missing driver, a refused IOCTL or a
//! busy PCI mutex all come back as [`PawnIoError`], so a caller can mark the
//! sensor unavailable and keep running.

mod error;
mod pci;
pub mod smu;
pub mod win;

use core::ffi::CStr;

pub use error::PawnIoError;
pub use pci::{ACCESS_PCI_NAME, DEFAULT_TIMEOUT_MS, PciGuard, PciLock};

// PawnIO exports. Every one returns an `HRESULT` (negative = failure).
type FnOpen = unsafe extern "system" fn(*mut win::Handle) -> i32;
type FnLoad = unsafe extern "system" fn(win::Handle, *const u8, usize) -> i32;
type FnExecute = unsafe extern "system" fn(
    win::Handle,
    *const i8,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> i32;
type FnClose = unsafe extern "system" fn(win::Handle) -> i32;
type FnVersion = unsafe extern "system" fn(*mut u32) -> i32;

/// Registry value the PawnIO installer writes with its install directory.
const INSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO";

/// A loaded PawnIO module, plus the mutex its SMN reads must hold.
pub struct PawnIo {
    handle: win::SendHandle,
    execute: FnExecute,
    close: FnClose,
    pci: PciLock,
    // Kept so the module stays owned by us; never explicitly unloaded.
    _lib: win::SendHandle,
}

impl PawnIo {
    /// Load `PawnIOLib.dll` and install `blob` into a fresh PawnIO handle.
    ///
    /// `blob` is the raw `.bin` produced from a `.p` module, loaded verbatim by
    /// [`pawnio_load`](https://pawnio.eu). Prefer the official builds from
    /// `PawnIO.Modules` releases.
    ///
    /// # Errors
    ///
    /// [`PawnIoError::LibraryNotFound`] when PawnIO is not installed,
    /// [`PawnIoError::Hresult`] when the driver rejects the module, and
    /// [`PawnIoError::MutexUnavailable`] when `Global\Access_PCI` cannot be
    /// created.
    pub fn open(blob: &[u8]) -> Result<Self, PawnIoError> {
        let lib = find_library()?;

        // SAFETY: `lib` is a live module handle and each name is the documented
        // export, so the resolved signatures match the aliases above.
        let (open, load, execute, close) = unsafe {
            (
                win::symbol::<FnOpen>(lib, c"pawnio_open")?,
                win::symbol::<FnLoad>(lib, c"pawnio_load")?,
                win::symbol::<FnExecute>(lib, c"pawnio_execute")?,
                win::symbol::<FnClose>(lib, c"pawnio_close")?,
            )
        };

        let mut raw: win::Handle = core::ptr::null_mut();
        // SAFETY: `open` is `pawnio_open` and `raw` is a valid out-pointer.
        let hr = unsafe { open(&mut raw) };
        if hr < 0 {
            return Err(PawnIoError::Hresult { op: "pawnio_open", hr });
        }
        if raw.is_null() {
            return Err(PawnIoError::Hresult { op: "pawnio_open", hr: -1 });
        }

        // SAFETY: `raw` is a live handle and `blob` is valid for `blob.len()` bytes.
        let hr = unsafe { load(raw, blob.as_ptr(), blob.len()) };
        if hr < 0 {
            // SAFETY: `raw` is live, unshared, and leaked otherwise by the early return.
            unsafe { close(raw) };
            return Err(PawnIoError::Hresult { op: "pawnio_load", hr });
        }

        let pci = match PciLock::new() {
            Ok(pci) => pci,
            Err(e) => {
                // SAFETY: `raw` is live, unshared, and about to be abandoned.
                unsafe { close(raw) };
                return Err(e);
            }
        };

        Ok(Self {
            handle: win::SendHandle(raw),
            execute,
            close,
            pci,
            _lib: win::SendHandle(lib),
        })
    }

    /// Version of the installed PawnIO driver, for diagnostics.
    pub fn driver_version() -> Result<u32, PawnIoError> {
        let lib = find_library()?;
        // SAFETY: `lib` is live and `pawnio_version` has the aliased signature.
        let version = unsafe { win::symbol::<FnVersion>(lib, c"pawnio_version")? };
        let mut value: u32 = 0;
        // SAFETY: `version` is `pawnio_version` and `value` is a valid out-pointer.
        let hr = unsafe { version(&mut value) };
        if hr < 0 {
            return Err(PawnIoError::Hresult { op: "pawnio_version", hr });
        }
        Ok(value)
    }

    /// Call a module function and return its output cells.
    ///
    /// `input` and the returned vector are arrays of `u64`, matching the PawnIO
    /// ABI. `output_len` is the number of cells the function is expected to
    /// write.
    ///
    /// # Errors
    ///
    /// [`PawnIoError::Hresult`] when the driver or module rejects the call, for
    /// example an IOCTL blocked by the module's own allowlist.
    pub fn execute(
        &self,
        function: &CStr,
        input: &[u64],
        output_len: usize,
    ) -> Result<Vec<u64>, PawnIoError> {
        let mut out = vec![0u64; output_len];
        let mut written: usize = 0;

        // SAFETY: `handle` is a live PawnIO handle, `function` is
        // NUL-terminated, and the buffers are valid for the lengths passed.
        let hr = unsafe {
            (self.execute)(
                self.handle.0,
                function.as_ptr(),
                input.as_ptr(),
                input.len(),
                out.as_mut_ptr(),
                out.len(),
                &mut written,
            )
        };

        if hr < 0 {
            return Err(PawnIoError::Hresult { op: "pawnio_execute", hr });
        }
        debug_assert!(
            written <= out.len(),
            "module wrote {written} cells into a {}-cell buffer",
            out.len()
        );
        Ok(out)
    }

    /// Read a 32-bit SMN register through `ioctl_read_smn`.
    ///
    /// Holds `Global\Access_PCI` for the duration so this read cannot interleave
    /// with HWiNFO or LibreHardwareMonitor on the same bus.
    pub fn read_smn(&self, offset: u32) -> Result<u32, PawnIoError> {
        let _pci = self.pci.acquire()?;
        let out = self.execute(c"ioctl_read_smn", &[u64::from(offset)], 1)?;
        Ok(out[0] as u32)
    }

    /// Read a 64-bit MSR through `ioctl_read_msr`.
    ///
    /// The module only permits the MSRs on its read allowlist; anything else
    /// comes back as [`PawnIoError::Hresult`]. MSR access is per-core and does
    /// not touch the PCI bus, so no mutex is involved.
    pub fn read_msr(&self, msr: u32) -> Result<u64, PawnIoError> {
        let out = self.execute(c"ioctl_read_msr", &[u64::from(msr)], 1)?;
        Ok(out[0])
    }

    /// Send one command to the SMU mailbox and return its six reply arguments.
    ///
    /// Only meaningful on a handle loaded with the `RyzenSMU` module, which
    /// picks the mailbox addresses for the detected CPU. A rejected command
    /// comes back as [`PawnIoError::Hresult`] carrying the Windows error.
    pub fn smu_send(&self, command: u32, args: [u64; 6]) -> Result<[u64; 6], PawnIoError> {
        let _pci = self.pci.acquire()?;
        let mut input = Vec::with_capacity(7);
        input.push(u64::from(command));
        input.extend_from_slice(&args);
        let out = self.execute(c"ioctl_send_smu_command", &input, 6)?;
        let mut reply = [0u64; 6];
        for (slot, value) in reply.iter_mut().zip(out) {
            *slot = value;
        }
        Ok(reply)
    }

    /// Read one 32-bit SMN register directly.
    ///
    /// This bypasses the module's family knowledge, so it can reach a mailbox
    /// the module itself does not select.
    pub fn smu_read(&self, address: u32) -> Result<u32, PawnIoError> {
        let _pci = self.pci.acquire()?;
        let out = self.execute(c"ioctl_read_smu_register", &[u64::from(address)], 1)?;
        Ok(out[0] as u32)
    }

    /// Write one 32-bit SMN register directly.
    pub fn smu_write(&self, address: u32, value: u32) -> Result<(), PawnIoError> {
        let _pci = self.pci.acquire()?;
        self.execute(
            c"ioctl_write_smu_register",
            &[u64::from(address), u64::from(value)],
            0,
        )?;
        Ok(())
    }
}

impl Drop for PawnIo {
    fn drop(&mut self) {
        // SAFETY: `handle` came from `pawnio_open` and is closed exactly once.
        unsafe {
            (self.close)(self.handle.0);
        }
    }
}

/// Locate and load `PawnIOLib.dll`.
fn find_library() -> Result<win::Handle, PawnIoError> {
    // 1. The directory the installer recorded — the documented source.
    if let Some(dir) = win::read_hklm_string(INSTALL_KEY, "InstallLocation") {
        let path = format!("{dir}\\PawnIOLib.dll");
        if let Some(h) = win::load_library(&path) {
            return Ok(h);
        }
    }

    // 2. Standard install locations, in case the registry value is missing.
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(var) {
            let path = format!("{base}\\PawnIO\\PawnIOLib.dll");
            if let Some(h) = win::load_library(&path) {
                return Ok(h);
            }
        }
    }

    // 3. Whatever the loader can find on its own search path.
    if let Some(h) = win::load_library("PawnIOLib.dll") {
        return Ok(h);
    }

    Err(PawnIoError::LibraryNotFound(
        r"registry InstallLocation, %ProgramFiles%\PawnIO and PATH".to_owned(),
    ))
}
