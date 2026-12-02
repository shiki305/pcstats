//! Errors produced by the PawnIO client.

use std::fmt;

/// Everything that can go wrong while talking to PawnIO or Win32.
///
/// The client never panics on a driver failure: a missing driver, a refused
/// IOCTL or a busy PCI mutex all surface as one of these variants so callers
/// can degrade gracefully.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PawnIoError {
    /// `PawnIOLib.dll` could not be located or loaded.
    ///
    /// The usual cause is that PawnIO is not installed; see <https://pawnio.eu>.
    LibraryNotFound(String),
    /// An expected export was missing from `PawnIOLib.dll`.
    SymbolMissing(String),
    /// An exported PawnIO function returned a failing `HRESULT`.
    Hresult {
        /// The PawnIO function that failed, e.g. `pawnio_execute`.
        op: &'static str,
        /// The raw `HRESULT` (`< 0`).
        hr: i32,
    },
    /// A Win32 call failed; `code` is the `GetLastError` value.
    Win32 {
        /// The Win32 export that failed.
        op: &'static str,
        /// The `GetLastError` value.
        code: u32,
    },
    /// The named mutual-exclusion object could not be created or opened.
    MutexUnavailable {
        /// The object name, e.g. `Global\Access_PCI`.
        name: String,
        /// The `GetLastError` value.
        code: u32,
    },
    /// The named mutex exists but was not free within the timeout.
    MutexTimeout {
        /// The object name.
        name: String,
        /// The timeout that elapsed, in milliseconds.
        timeout_ms: u32,
    },
}

impl fmt::Display for PawnIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LibraryNotFound(path) => {
                write!(f, "PawnIOLib.dll not found (looked at {path}); install PawnIO from https://pawnio.eu")
            }
            Self::SymbolMissing(name) => {
                write!(f, "PawnIOLib.dll is missing the export `{name}`")
            }
            Self::Hresult { op, hr } => {
                write!(f, "{op} failed with HRESULT 0x{:08X}", *hr as u32)
            }
            Self::Win32 { op, code } => {
                write!(f, "{op} failed with Win32 error {code}")
            }
            Self::MutexUnavailable { name, code } => {
                write!(f, "could not open mutex {name} (Win32 error {code})")
            }
            Self::MutexTimeout { name, timeout_ms } => {
                write!(f, "mutex {name} was busy for {timeout_ms} ms")
            }
        }
    }
}

impl std::error::Error for PawnIoError {}
