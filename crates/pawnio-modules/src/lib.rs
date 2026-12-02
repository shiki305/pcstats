//! Official PawnIO modules, embedded at compile time.
//!
//! These are the unmodified `.bin` builds from the `PawnIO.Modules` project,
//! licensed LGPL-2.1. The `COPYING` text and the matching `.p` sources live in
//! `third_party/` next to this crate. See `README` for provenance.

/// `AMDFamily17.bin` — SMN/MSR access for AMD families 0x17 through 0x1A.
///
/// Covers the Ryzen 5 5500 (Cezanne, family `0x19`, model `0x50`) used for
/// development, and every other family the module's own gate accepts.
pub const AMD_FAMILY17: &[u8] = include_bytes!("../modules/AMDFamily17.bin");

/// `RyzenSMU.bin` — SMU mailbox access, used from phase 2 for clock and voltage.
pub const RYZEN_SMU: &[u8] = include_bytes!("../modules/RyzenSMU.bin");
