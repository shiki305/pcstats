//! Static clock and voltage for Ryzen desktop CPUs, through the SMU mailbox.
//!
//! This is the phase-2 write path. It is deliberately small: two numbers in,
//! one command sequence out, and a `disable-oc` that always undoes it.
//!
//! # Order matters
//!
//! The documented order (RyzenAdj sets clock, then voltage, then enables) is
//! rejected with `0xFD` on this firmware. Measured on a Ryzen 5 5500 with SMU
//! `0x403d00`, the accepted order is `enable-oc`, then `oc-clk`, then
//! `oc-volt`. Every failure after a successful enable rolls back with
//! `disable-oc`, so the CPU is never left in a half-applied state.
//!
//! # Everything here is volatile
//!
//! The SMU forgets the setting on reboot, and nothing in this crate writes to
//! disk. Dropping a [`Tuning`] while it is enabled sends `disable-oc`, so
//! closing the app also reverts.

use std::cell::Cell;
use std::fmt;

use pawnio::smu::{MP1, STATUS_OK, status_name};
use pawnio::{PawnIo, PawnIoError};

/// `oc-clk` / `per-core-oc-clk` lower bound, in MHz.
pub const MIN_CLOCK_MHZ: u32 = 400;
/// `oc-clk` / `per-core-oc-clk` upper bound, in MHz.
pub const MAX_CLOCK_MHZ: u32 = 8000;
/// Lowest voltage the SVI2 encoding accepts, in mV.
pub const MIN_VOLTAGE_MV: u32 = 512;
/// Highest voltage the SVI2 encoding accepts, in mV.
pub const MAX_VOLTAGE_MV: u32 = 1450;

/// Message id that unlocks static mode. Must come first.
const ENABLE_OC: u32 = 0x2F;
/// Message id that returns the CPU to its normal boost behaviour.
const DISABLE_OC: u32 = 0x30;
/// All-core clock in MHz.
const OC_CLK: u32 = 0x31;
/// SVI2 voltage code.
const OC_VOLT: u32 = 0x33;

/// Encode a voltage in millivolts as the SVI2 code the SMU wants.
///
/// `code = ((1550 - mv) * 4 + 24) / 25`. For example 1175 mV is code 60 and
/// 1287 mV is code 43. Returns `None` outside the range the firmware accepts.
pub fn encode_svi2(millivolts: u32) -> Option<u32> {
    if !(MIN_VOLTAGE_MV..=MAX_VOLTAGE_MV).contains(&millivolts) {
        return None;
    }
    Some(((1550 - millivolts) * 4).div_ceil(25))
}

/// Decode an SVI2 code back into millivolts, for display.
pub fn decode_svi2(code: u32) -> u32 {
    // Inverting the encoder: mv = 1550 - (25 * code - 24) / 4.
    1550 - (25 * code).saturating_sub(24) / 4
}

/// A tuning request the SMU would not accept.
#[derive(Debug)]
pub enum TuneError {
    /// The driver or a register access failed.
    Driver(PawnIoError),
    /// Clock outside [`MIN_CLOCK_MHZ`]..=[`MAX_CLOCK_MHZ`].
    ClockOutOfRange(u32),
    /// Voltage outside [`MIN_VOLTAGE_MV`]..=[`MAX_VOLTAGE_MV`].
    VoltageOutOfRange(u32),
    /// The SMU answered with a non-OK status byte.
    Rejected {
        /// Command that was refused, by name.
        command: &'static str,
        /// The status byte the SMU returned.
        status: u8,
    },
}

impl fmt::Display for TuneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Driver(error) => write!(f, "{error}"),
            Self::ClockOutOfRange(mhz) => write!(
                f,
                "clock fora da faixa: {mhz} MHz (use {MIN_CLOCK_MHZ} a {MAX_CLOCK_MHZ})"
            ),
            Self::VoltageOutOfRange(mv) => write!(
                f,
                "tensão fora da faixa: {mv} mV (use {MIN_VOLTAGE_MV} a {MAX_VOLTAGE_MV})"
            ),
            Self::Rejected { command, status } => {
                write!(f, "{command} recusado: {} (0x{status:02X})", status_name(*status))
            }
        }
    }
}

impl std::error::Error for TuneError {}

impl From<PawnIoError> for TuneError {
    fn from(error: PawnIoError) -> Self {
        Self::Driver(error)
    }
}

/// An open channel to the SMU, able to set and clear static mode.
pub struct Tuning {
    pawnio: PawnIo,
    enabled: Cell<bool>,
}

impl Tuning {
    /// Load the `RyzenSMU` module. Needs an elevated process.
    pub fn open() -> Result<Self, PawnIoError> {
        Ok(Self {
            pawnio: PawnIo::open(pawnio_modules::RYZEN_SMU)?,
            enabled: Cell::new(false),
        })
    }

    /// Whether static mode is currently on.
    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }

    /// Fix every core at `clock_mhz` and `millivolts`.
    ///
    /// On any failure after the SMU has entered static mode, `disable-oc` runs
    /// before the error is returned.
    pub fn apply_static(&self, clock_mhz: u32, millivolts: u32) -> Result<(), TuneError> {
        if !(MIN_CLOCK_MHZ..=MAX_CLOCK_MHZ).contains(&clock_mhz) {
            return Err(TuneError::ClockOutOfRange(clock_mhz));
        }
        let code = encode_svi2(millivolts).ok_or(TuneError::VoltageOutOfRange(millivolts))?;

        self.command(ENABLE_OC, 0, "enable-oc")?;
        self.enabled.set(true);

        if let Err(error) = self
            .command(OC_CLK, clock_mhz, "oc-clk")
            .and_then(|()| self.command(OC_VOLT, code, "oc-volt"))
        {
            // Leave the CPU the way it was found.
            let _ = self.disable();
            return Err(error);
        }
        Ok(())
    }

    /// Return to normal boost behaviour.
    pub fn reset(&self) -> Result<(), TuneError> {
        if !self.enabled.get() {
            return Ok(());
        }
        self.disable()
    }

    fn disable(&self) -> Result<(), TuneError> {
        self.command(DISABLE_OC, 0, "disable-oc")?;
        self.enabled.set(false);
        Ok(())
    }

    fn command(&self, command: u32, value: u32, name: &'static str) -> Result<(), TuneError> {
        let status = MP1.send(&self.pawnio, command, [value, 0, 0, 0, 0, 0])?;
        if status == STATUS_OK {
            Ok(())
        } else {
            Err(TuneError::Rejected { command: name, status })
        }
    }
}

impl Drop for Tuning {
    fn drop(&mut self) {
        // Nothing should outlive the window with static mode still on.
        if self.enabled.get() {
            let _ = self.command(DISABLE_OC, 0, "disable-oc");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svi2_matches_the_canonical_values() {
        // The project's phase-2 test profile: 4200 MHz at 1.175 V is code 60.
        assert_eq!(encode_svi2(1175), Some(60));
        assert_eq!(encode_svi2(1287), Some(43));
        assert_eq!(encode_svi2(1450), Some(16));
    }

    #[test]
    fn svi2_rejects_out_of_range_voltages() {
        assert_eq!(encode_svi2(511), None);
        assert_eq!(encode_svi2(1451), None);
        assert_eq!(encode_svi2(512), Some(167));
    }

    #[test]
    fn svi2_round_trips_within_one_step() {
        for mv in [512, 900, 1175, 1287, 1450] {
            let code = encode_svi2(mv).unwrap();
            let back = decode_svi2(code);
            assert!(back.abs_diff(mv) <= 6, "{mv} -> {code} -> {back}");
        }
    }
}
