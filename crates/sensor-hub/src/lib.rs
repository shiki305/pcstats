//! Collects every sensor into one [`Snapshot`].
//!
//! The [`Sampler`] owns the live handles (PawnIO, PDH, NVML) and must stay on a
//! single thread: PDH queries and NVML handles are not thread-affine, so the
//! app spawns one sampler thread and receives plain data through a channel.
//!
//! Every metric is optional. A sensor that is missing, unsupported or refused
//! (PawnIO needs an elevated client) becomes `None` and a note, while the rest
//! of the snapshot keeps working.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub mod csv;

use sensor_cpu_use::CpuUsage;
use sensor_memory::memory;
use sensor_nvml::GpuSensors;
use sensor_ryzen::{PackagePower, RyzenSensors};

/// How often the sampler thread takes a reading by default.
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(1);

/// CPU readings. `None` means that particular metric is unavailable.
#[derive(Debug, Clone, Default)]
pub struct CpuMetrics {
    /// Package temperature (`Tctl`/`Tdie`) in degrees Celsius.
    pub temperature_c: Option<f32>,
    /// Effective core clock in MHz.
    pub clock_mhz: Option<f32>,
    /// Core voltage in volts.
    pub voltage_v: Option<f32>,
    /// Package power in watts.
    pub power_w: Option<f32>,
    /// Processor utility, in percent.
    pub usage_percent: Option<f32>,
}

/// Temperature at or above which the package counts as thermally limited, °C.
pub const THERMAL_C: f32 = 90.0;
/// Temperature below which a low clock cannot be blamed on heat, °C.
pub const COOL_C: f32 = 80.0;
/// Clock below which a busy, cool package counts as held back, MHz.
pub const PACKAGE_CLOCK_MHZ: f32 = 3600.0;
/// Load above which a low clock counts as unexpected, percent.
pub const BUSY_PERCENT: f32 = 50.0;

/// What is holding the processor back, if anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Throttle {
    /// Nothing: the clock is what the machine wants to run.
    #[default]
    Free,
    /// The package is at or above its thermal limit.
    Thermal,
    /// The clock is low under load while the package is cool, so the ceiling is
    /// power, current or the platform, not temperature.
    Limited,
}

impl Throttle {
    /// Stable, accent-free token for the CSV log.
    pub fn code(self) -> &'static str {
        match self {
            Throttle::Free => "livre",
            Throttle::Thermal => "termico",
            Throttle::Limited => "limite",
        }
    }
}

impl CpuMetrics {
    /// Classifies the reading as free, thermally limited, or limited by
    /// something other than heat.
    ///
    /// Every rule needs the two values it compares, so a machine that does not
    /// report one of them never produces a warning about it.
    pub fn throttle(&self) -> Throttle {
        if self.temperature_c.is_some_and(|value| value >= THERMAL_C) {
            return Throttle::Thermal;
        }
        let clock = self.clock_mhz.unwrap_or(f32::MAX);
        let busy = self.usage_percent.unwrap_or(0.0) > BUSY_PERCENT;
        let cool = self.temperature_c.unwrap_or(0.0) < COOL_C;
        if clock < PACKAGE_CLOCK_MHZ && busy && cool {
            return Throttle::Limited;
        }
        Throttle::Free
    }
}

/// NVIDIA GPU readings.
#[derive(Debug, Clone, Default)]
pub struct GpuMetrics {
    /// Marketing name, e.g. `NVIDIA GeForce RTX 3050`.
    pub name: String,
    /// Core (edge) temperature in degrees Celsius.
    pub temperature_c: Option<u32>,
    /// GPU utilisation, in percent.
    pub usage_percent: Option<u32>,
    /// Memory-controller utilisation, in percent.
    pub memory_usage_percent: Option<u32>,
    /// Graphics clock in MHz.
    pub clock_mhz: Option<u32>,
    /// Board power draw in watts.
    pub power_w: Option<f32>,
    /// Enforced power limit in watts.
    pub power_limit_w: Option<f32>,
    /// Lowest power limit the driver accepts, in watts.
    pub power_limit_min_w: Option<f32>,
    /// Highest power limit the driver accepts, in watts.
    pub power_limit_max_w: Option<f32>,
    /// Limit the driver falls back to on its own, in watts.
    pub power_limit_default_w: Option<f32>,
    /// Fan duty cycle, in percent.
    pub fan_percent: Option<u32>,
    /// Frame buffer in use, in bytes.
    pub vram_used_bytes: Option<u64>,
    /// Frame buffer installed, in bytes.
    pub vram_total_bytes: Option<u64>,
    /// Memory-junction temperature, when the card reports one.
    pub vram_temperature_c: Option<u32>,
}

impl GpuMetrics {
    /// Frame-buffer use as a percentage, when both figures are known.
    pub fn vram_percent(&self) -> Option<f32> {
        match (self.vram_used_bytes, self.vram_total_bytes) {
            (Some(used), Some(total)) if total > 0 => {
                Some(used as f32 / total as f32 * 100.0)
            }
            _ => None,
        }
    }
}

/// Physical-memory readings.
#[derive(Debug, Clone, Copy)]
pub struct RamMetrics {
    /// Memory in use, in bytes.
    pub used_bytes: u64,
    /// Installed memory, in bytes.
    pub total_bytes: u64,
}

impl RamMetrics {
    /// Memory in use as a percentage.
    pub fn used_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            self.used_bytes as f32 / self.total_bytes as f32 * 100.0
        }
    }
}

/// One reading of everything the app can see.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// CPU metrics.
    pub cpu: CpuMetrics,
    /// GPU metrics, when an NVIDIA card is present.
    pub gpu: Option<GpuMetrics>,
    /// Memory metrics.
    pub ram: Option<RamMetrics>,
    /// Human-readable remarks about anything unavailable, deduplicated.
    pub notes: Vec<String>,
}

/// Owns the sensor handles and produces [`Snapshot`]s.
pub struct Sampler {
    ryzen: Option<RyzenSensors>,
    power: Option<PackagePower>,
    cpu_usage: Option<CpuUsage>,
    gpu: Option<GpuSensors>,
    notes: Vec<String>,
}

impl Sampler {
    /// Open every sensor, recording a note for each one that fails.
    pub fn new() -> Self {
        let mut notes = Vec::new();

        let ryzen = match RyzenSensors::open() {
            Ok(sensors) => Some(sensors),
            Err(error) => {
                notes.push(cpu_register_note(&error));
                None
            }
        };

        let power = ryzen
            .as_ref()
            .and_then(|sensors| sensors.energy_unit_joules().ok())
            .map(PackagePower::new);

        let cpu_usage = match CpuUsage::new() {
            Ok(counter) => Some(counter),
            Err(error) => {
                notes.push(format!("Uso de CPU indisponível: {error}"));
                None
            }
        };

        let gpu = match GpuSensors::open(0) {
            Ok(device) => Some(device),
            Err(error) => {
                notes.push(format!("GPU NVIDIA indisponível: {error}"));
                None
            }
        };

        Self {
            ryzen,
            power,
            cpu_usage,
            gpu,
            notes,
        }
    }

    /// Take one reading of every sensor.
    pub fn sample(&mut self) -> Snapshot {
        let now = Instant::now();

        let (temperature_c, clock_mhz, voltage_v) = match self.ryzen.as_ref() {
            Some(sensors) => {
                let temperature = sensors.package_temperature().ok();
                let (clock, voltage) = sensors
                    .clock_and_voltage()
                    .map(|(mhz, volts)| (Some(mhz), Some(volts)))
                    .unwrap_or((None, None));
                (temperature, clock, voltage)
            }
            None => (None, None, None),
        };

        let power_w = match (self.power.as_mut(), self.ryzen.as_ref()) {
            (Some(meter), Some(sensors)) => sensors
                .package_energy_count()
                .ok()
                .and_then(|count| meter.sample(count, now)),
            _ => None,
        };

        // `% Processor Utility` counts work against the nominal frequency, so a
        // clock above nominal overshoots 100%. Task Manager clamps the figure,
        // and so do we, to keep a saturated reading from looking like a fault.
        let usage_percent = self
            .cpu_usage
            .as_ref()
            .and_then(|counter| counter.sample().ok())
            .map(|percent| percent.min(100.0));

        let gpu = self.gpu.as_ref().map(gpu_metrics);

        let ram = memory().ok().map(|m| RamMetrics {
            used_bytes: m.used_bytes(),
            total_bytes: m.total_bytes,
        });

        Snapshot {
            cpu: CpuMetrics {
                temperature_c,
                clock_mhz,
                voltage_v,
                power_w,
                usage_percent,
            },
            gpu,
            ram,
            notes: self.notes.clone(),
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

/// Turn the PawnIO open error into an actionable Portuguese note.
fn cpu_register_note(error: &sensor_ryzen::PawnIoError) -> String {
    match error {
        sensor_ryzen::PawnIoError::Hresult { hr, .. } if *hr as u32 == 0x8007_0005 => {
            "Os sensores da CPU exigem administrador. Abra o programa como administrador.".to_owned()
        }
        sensor_ryzen::PawnIoError::LibraryNotFound(_) => {
            "PawnIO não está instalado. Baixe em pawnio.eu para ver a temperatura da CPU."
                .to_owned()
        }
        _ => format!("Sensores da CPU indisponíveis: {error}"),
    }
}

/// Read every GPU metric that the card reports.
fn gpu_metrics(device: &GpuSensors) -> GpuMetrics {
    let (usage, memory_usage) = match device.utilization() {
        Ok((gpu, memory)) => (Some(gpu), Some(memory)),
        Err(_) => (None, None),
    };
    let (vram_used, vram_total) = match device.memory_bytes() {
        Ok((used, total)) => (Some(used), Some(total)),
        Err(_) => (None, None),
    };
    let (limit_min, limit_max) = match device.power_limit_range() {
        Ok((min, max)) => (
            Some(min as f32 / 1000.0),
            Some(max as f32 / 1000.0),
        ),
        Err(_) => (None, None),
    };

    GpuMetrics {
        name: device.name().to_owned(),
        temperature_c: device.core_temperature().ok(),
        usage_percent: usage,
        memory_usage_percent: memory_usage,
        clock_mhz: device.clock_sm_mhz().ok(),
        power_w: device
            .power_milliwatts()
            .ok()
            .map(|milliwatts| milliwatts as f32 / 1000.0),
        power_limit_w: device
            .power_limit_milliwatts()
            .ok()
            .map(|milliwatts| milliwatts as f32 / 1000.0),
        power_limit_min_w: limit_min,
        power_limit_max_w: limit_max,
        power_limit_default_w: device
            .power_limit_default()
            .ok()
            .map(|milliwatts| milliwatts as f32 / 1000.0),
        fan_percent: device.fan_percent().ok(),
        vram_used_bytes: vram_used,
        vram_total_bytes: vram_total,
        vram_temperature_c: device.memory_temperature().ok().flatten(),
    }
}

/// Start a background thread that samples every `interval` and pushes
/// snapshots into the returned channel.
///
/// If the thread cannot be started the channel disconnects immediately, which
/// the caller can detect with `try_recv` returning `Err(Disconnected)`.
pub fn spawn(interval: Duration) -> Receiver<Snapshot> {
    let (sender, receiver) = mpsc::channel();
    // If the thread cannot start, the closure (and the sender) are dropped,
    // which disconnects the channel; the caller sees no snapshots.
    let _ = std::thread::Builder::new()
        .name("sensor-sampler".to_owned())
        .spawn(move || {
            let mut sampler = Sampler::new();
            loop {
                if sender.send(sampler.sample()).is_err() {
                    break;
                }
                std::thread::sleep(interval);
            }
        });
    receiver
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(temperature_c: Option<f32>, clock_mhz: Option<f32>, usage_percent: Option<f32>) -> CpuMetrics {
        CpuMetrics {
            temperature_c,
            clock_mhz,
            usage_percent,
            ..CpuMetrics::default()
        }
    }

    /// A cool package at full clock is not limited.
    #[test]
    fn free_when_clock_is_high() {
        assert_eq!(cpu(Some(62.0), Some(4200.0), Some(85.0)).throttle(), Throttle::Free);
    }

    /// An idle low clock is normal, not a limitation.
    #[test]
    fn free_when_idle() {
        assert_eq!(cpu(Some(38.0), Some(800.0), Some(3.0)).throttle(), Throttle::Free);
    }

    /// At the thermal limit the answer is temperature, whatever the clock.
    #[test]
    fn thermal_above_limit() {
        assert_eq!(cpu(Some(91.0), Some(3500.0), Some(95.0)).throttle(), Throttle::Thermal);
    }

    /// A low clock under load while cool points away from heat.
    #[test]
    fn limited_when_busy_and_cool() {
        assert_eq!(cpu(Some(72.0), Some(3300.0), Some(90.0)).throttle(), Throttle::Limited);
    }

    /// A missing reading never invents a warning.
    #[test]
    fn free_without_sensors() {
        assert_eq!(cpu(None, None, None).throttle(), Throttle::Free);
        assert_eq!(cpu(Some(70.0), None, Some(90.0)).throttle(), Throttle::Free);
    }
}