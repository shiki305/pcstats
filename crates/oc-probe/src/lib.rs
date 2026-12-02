//! Shared SMU mailbox plumbing for the diagnostic probes.
//!
//! The implementation lives in [`pawnio::smu`] so the probes and the tuner use
//! exactly the same protocol code; this module only keeps the old paths
//! working for the binaries in this crate.

pub use pawnio::smu::{MP1, Mailbox, PSMU, status_name};
