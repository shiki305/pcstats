//! AMD Ryzen sensors, read through PawnIO's `AMDFamily17` module.
//!
//! Covers the package temperature (`Tctl`/`Tdie`) from the `THM_TCON_CUR_TMP`
//! SMN register, plus core clock/voltage and package power from MSRs. The
//! decodes mirror LibreHardwareMonitor's `Amd17Cpu`, the de-facto reference for
//! these registers. The clock/voltage encoding here is the Zen 1-4 form with a
//! 100 MHz bus, which is correct for this project's Cezanne target; Zen 5 uses
//! a different FID field and is not handled.

use std::time::Instant;

use pawnio::PawnIo;

pub use pawnio::PawnIoError;

/// `F17H_M01H_THM_TCON_CUR_TMP` — current-temperature register.
pub const THM_TCON_CUR_TMP: u32 = 0x0005_9800;
/// `MSR_PWR_UNIT` — unit and range for the energy counters.
pub const MSR_PWR_UNIT: u32 = 0xC001_0299;
/// `MSR_PKG_ENERGY_STAT` — package energy counter.
pub const MSR_PKG_ENERGY_STAT: u32 = 0xC001_029B;
/// `MSR_HARDWARE_PSTATE_STATUS` — current P-state (frequency and VID).
pub const MSR_HARDWARE_PSTATE_STATUS: u32 = 0xC001_0293;

/// `F17H_TEMP_RANGE_SEL_MASK` — bit 19 of the temperature register.
const TEMP_RANGE_SEL_MASK: u32 = 0x0008_0000;
/// `F17H_TEMP_TJ_SEL_MASK` — bits 16 through 17 of the temperature register.
const TEMP_TJ_SEL_MASK: u32 = 0x0003_0000;
/// Correction applied when the register reports against the shifted range.
const TEMP_OFFSET_CORRECTION: f32 = -49.0;
/// Core-clock multiplier: `fid / dfs_id * (busClock * 2)` with a 100 MHz bus.
const CLOCK_STEP_MHZ: f32 = 200.0;

/// Decode `THM_TCON_CUR_TMP` into degrees Celsius.
///
/// The count occupies bits 21 and up at 0.125 °C each. When bit 19 is set, or
/// `TJ_SEL` reads `0b11`, the value is against a shifted range and 49 °C must be
/// subtracted. LibreHardwareMonitor applies further per-SKU offsets to a few
/// early parts (1600X/1700X/1800X, some Threadrippers, 2700X); Cezanne needs
/// none, so they are omitted here.
pub fn decode_tctl(raw: u32) -> f32 {
    let offset_flag = raw & TEMP_RANGE_SEL_MASK != 0 || raw & TEMP_TJ_SEL_MASK == TEMP_TJ_SEL_MASK;
    let celsius = (raw >> 21) as f32 * 0.125;
    if offset_flag {
        celsius + TEMP_OFFSET_CORRECTION
    } else {
        celsius
    }
}

/// Energy per counter increment, in joules (`1/2^ESU`).
///
/// The ESU field sits in bits 12:8 of `MSR_PWR_UNIT`; its default value gives
/// roughly 15.3 µJ per increment.
pub fn energy_unit_joules(pwr_unit: u64) -> f32 {
    let esu = ((pwr_unit >> 8) & 0x1F) as i32;
    0.5_f32.powi(esu)
}

/// Difference between two 32-bit energy-counter readings, correct across wrap.
pub fn energy_delta(previous: u32, current: u32) -> u32 {
    if previous <= current {
        current - previous
    } else {
        (u32::MAX - previous).wrapping_add(current).wrapping_add(1)
    }
}

/// Core clock in MHz from `MSR_HARDWARE_PSTATE_STATUS` (Zen 1-4 encoding):
/// `fid / dfs_id * 200`.
pub fn frequency_mhz(pstate: u64) -> f32 {
    let dfs_id = ((pstate >> 8) & 0x3F) as f32;
    let fid = (pstate & 0xFF) as f32;
    if dfs_id == 0.0 {
        0.0
    } else {
        fid / dfs_id * CLOCK_STEP_MHZ
    }
}

/// Core voltage in volts from the VID field of `MSR_HARDWARE_PSTATE_STATUS`:
/// `1.550 - 0.00625 * vid`.
pub fn voltage_volts(pstate: u64) -> f32 {
    let vid = ((pstate >> 14) & 0xFF) as f32;
    1.550 - 0.00625 * vid
}

/// Turns successive package-energy readings into average watts.
///
/// The first [`sample`](Self::sample) after construction only records the
/// baseline; watts appear from the second call onward.
#[derive(Debug, Default)]
pub struct PackagePower {
    unit_joules: f32,
    last: Option<(u32, Instant)>,
}

impl PackagePower {
    /// `unit_joules` comes from [`energy_unit_joules`] on `MSR_PWR_UNIT`.
    pub fn new(unit_joules: f32) -> Self {
        Self {
            unit_joules,
            last: None,
        }
    }

    /// Feed a raw counter reading; returns average watts across the interval.
    pub fn sample(&mut self, count: u32, now: Instant) -> Option<f32> {
        let watts = self.last.and_then(|(previous, previous_time)| {
            let seconds = now.duration_since(previous_time).as_secs_f32();
            (seconds > 0.0).then(|| {
                let joules = self.unit_joules * energy_delta(previous, count) as f32;
                joules / seconds
            })
        });
        self.last = Some((count, now));
        watts
    }
}

/// A live connection to the AMD sensor module.
pub struct RyzenSensors {
    pawnio: PawnIo,
}

impl RyzenSensors {
    /// Load `AMDFamily17` into a new PawnIO handle.
    pub fn open() -> Result<Self, PawnIoError> {
        Ok(Self {
            pawnio: PawnIo::open(pawnio_modules::AMD_FAMILY17)?,
        })
    }

    /// Package temperature (`Tctl`/`Tdie`) in degrees Celsius.
    pub fn package_temperature(&self) -> Result<f32, PawnIoError> {
        Ok(decode_tctl(self.pawnio.read_smn(THM_TCON_CUR_TMP)?))
    }

    /// Current core clock (MHz) and voltage (V) from the P-state MSR.
    pub fn clock_and_voltage(&self) -> Result<(f32, f32), PawnIoError> {
        let pstate = self.pawnio.read_msr(MSR_HARDWARE_PSTATE_STATUS)?;
        Ok((frequency_mhz(pstate), voltage_volts(pstate)))
    }

    /// Energy per package counter increment, in joules.
    pub fn energy_unit_joules(&self) -> Result<f32, PawnIoError> {
        Ok(energy_unit_joules(self.pawnio.read_msr(MSR_PWR_UNIT)?))
    }

    /// Low 32 bits of the package energy counter.
    pub fn package_energy_count(&self) -> Result<u32, PawnIoError> {
        Ok(self.pawnio.read_msr(MSR_PKG_ENERGY_STAT)? as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count << 21` with the offset flag clear.
    fn plain(count: u32) -> u32 {
        count << 21
    }

    #[test]
    fn a_plain_count_is_eighth_degree_steps() {
        assert_eq!(decode_tctl(plain(0)), 0.0);
        assert_eq!(decode_tctl(plain(400)), 50.0);
    }

    #[test]
    fn range_select_bit_subtracts_49_degrees() {
        assert_eq!(decode_tctl(plain(400) | 0x0008_0000), 50.0 - 49.0);
    }

    #[test]
    fn tj_sel_three_subtracts_49_degrees() {
        assert_eq!(decode_tctl(plain(400) | 0x0003_0000), 50.0 - 49.0);
    }

    #[test]
    fn lower_bits_do_not_leak_into_the_count() {
        // Bits 16-17 are TJ_SEL and bit 19 is the range flag, so set only the
        // bits below them and the two above that are not flags.
        assert_eq!(decode_tctl(plain(400) | 0x0014_FFFF), 50.0);
    }

    #[test]
    fn energy_delta_is_plain_or_wrapped() {
        assert_eq!(energy_delta(100, 250), 150);
        assert_eq!(energy_delta(0xFFFF_FFFF, 5), 6);
    }

    #[test]
    fn frequency_decodes_fid_over_dfs() {
        // fid = 42, dfs_id = 2 -> 42 / 2 * 200 = 4200 MHz.
        let pstate = (2u64 << 8) | 42;
        assert_eq!(frequency_mhz(pstate), 4200.0);
        assert_eq!(frequency_mhz(0), 0.0);
    }

    #[test]
    fn voltage_decodes_vid() {
        // vid = 60 -> 1.550 - 0.00625 * 60 = 1.175 V.
        let pstate = 60u64 << 14;
        assert!((voltage_volts(pstate) - 1.175).abs() < 1e-6);
    }

    #[test]
    fn energy_unit_is_half_to_the_esu() {
        // esu = 16 -> 1/2^16 J, about 15.26 µJ.
        assert!((energy_unit_joules(16u64 << 8) - 1.0 / 65536.0).abs() < 1e-12);
    }
}
