//! SMU mailbox plumbing, shared by the diagnostic probes and the tuner.
//!
//! The `RyzenSMU` module already knows how to pick a mailbox for the detected
//! CPU, but it always uses the PSMU addresses. On Cezanne the AC/OC commands
//! live in the MP1 mailbox instead, so the raw register form is needed: reach
//! the mailbox directly through [`PawnIo::smu_read`] and [`PawnIo::smu_write`].
//!
//! The protocol is the one the SMU exposes in every family since Zen: write the
//! six arguments, write the command into the message register, then poll the
//! response register until it turns non-zero.

use crate::{PawnIo, PawnIoError};

/// RyzenAdj's mailbox for Cezanne and the other desktop parts.
pub const MP1: Mailbox = Mailbox {
    msg: 0x03B1_0528,
    rsp: 0x03B1_0564,
    args: 0x03B1_0998,
};

/// The mailbox the PawnIO module selects for the same CPUs.
pub const PSMU: Mailbox = Mailbox {
    msg: 0x03B1_0A20,
    rsp: 0x03B1_0A80,
    args: 0x03B1_0A88,
};

/// Nothing wrote to the response register before the poll gave up.
pub const STATUS_NO_REPLY: u8 = 0x00;
/// The SMU ran the command.
pub const STATUS_OK: u8 = 0x01;
/// Another command was in flight.
pub const STATUS_BUSY: u8 = 0xFC;
/// A prerequisite was missing, which is what an out-of-order OC sequence gets.
pub const STATUS_PREREQ: u8 = 0xFD;
/// The firmware does not know this command.
pub const STATUS_UNKNOWN: u8 = 0xFE;
/// The SMU ran the command and failed it.
pub const STATUS_FAILED: u8 = 0xFF;

/// The three registers that make up one SMU mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mailbox {
    /// Message register: write the command id here.
    pub msg: u32,
    /// Response register: non-zero once the SMU has answered.
    pub rsp: u32,
    /// Six consecutive argument registers.
    pub args: u32,
}

impl Mailbox {
    /// Send one command and return the SMU status byte.
    ///
    /// `Ok(0)` means the response register never changed, which is a dead
    /// mailbox rather than a rejection.
    pub fn send(
        &self,
        pawnio: &PawnIo,
        command: u32,
        arguments: [u32; 6],
    ) -> Result<u8, PawnIoError> {
        self.wait_idle(pawnio)?;
        pawnio.smu_write(self.rsp, 0)?;
        for (index, value) in arguments.iter().enumerate() {
            pawnio.smu_write(self.args + 4 * index as u32, *value)?;
        }
        pawnio.smu_write(self.msg, command)?;

        // The SMU answers in well under a millisecond; the loop is only here so
        // a wedged firmware returns instead of hanging the caller forever.
        for _ in 0..200_000 {
            let status = pawnio.smu_read(self.rsp)?;
            if status != 0 {
                return Ok(status as u8);
            }
        }
        Ok(STATUS_NO_REPLY)
    }

    /// Wait for a previous command to finish, so the registers are free.
    fn wait_idle(&self, pawnio: &PawnIo) -> Result<(), PawnIoError> {
        for _ in 0..8192 {
            if pawnio.smu_read(self.rsp)? == 0 {
                break;
            }
        }
        Ok(())
    }
}

/// Human-readable name for a status byte, used in messages and probe output.
pub fn status_name(status: u8) -> &'static str {
    match status {
        STATUS_NO_REPLY => "sem resposta",
        STATUS_OK => "OK",
        STATUS_BUSY => "rejeitado: ocupado",
        STATUS_PREREQ => "rejeitado: pré-requisito",
        STATUS_UNKNOWN => "comando desconhecido",
        STATUS_FAILED => "falhou",
        _ => "código inesperado",
    }
}
