//! The CSV projection of a [`Snapshot`]: one text row per reading.
//!
//! Formatting only — this module never touches the disk. The application owns
//! the file, the size rotation and the on/off switch.

use crate::Snapshot;

/// Column names, in the order [`row`] writes them.
pub const HEADER: &str = "hora;cpu_temp;cpu_clock;cpu_volts;cpu_watts;cpu_uso;gpu_temp;gpu_uso;gpu_watts;ram_uso;vram_uso;limite";

/// One row, `;`-separated, without the trailing newline.
///
/// A sensor that reported nothing leaves its field empty, so a missing reading
/// never becomes a fake zero. Numbers use a decimal comma, which pairs with the
/// `;` separator without needing quotes.
pub fn row(snapshot: &Snapshot, stamp: &str) -> String {
    let cpu = &snapshot.cpu;
    let gpu = snapshot.gpu.as_ref();
    let fields = [
        stamp.to_owned(),
        number(cpu.temperature_c, 0),
        number(cpu.clock_mhz, 0),
        number(cpu.voltage_v, 3),
        number(cpu.power_w, 1),
        number(cpu.usage_percent, 0),
        number(gpu.and_then(|gpu| gpu.temperature_c).map(|value| value as f32), 0),
        number(gpu.and_then(|gpu| gpu.usage_percent).map(|value| value as f32), 0),
        number(gpu.and_then(|gpu| gpu.power_w), 1),
        number(snapshot.ram.map(|ram| ram.used_percent()), 0),
        number(gpu.and_then(|gpu| gpu.vram_percent()), 0),
        cpu.throttle().code().to_owned(),
    ];
    fields.join(";")
}

/// A number with a decimal comma, or an empty field when the sensor is silent.
fn number(value: Option<f32>, places: usize) -> String {
    value.map_or_else(String::new, |value| {
        format!("{value:.places$}").replace('.', ",")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CpuMetrics, GpuMetrics, RamMetrics};

    /// A reading with every sensor reporting.
    fn full() -> Snapshot {
        Snapshot {
            cpu: CpuMetrics {
                temperature_c: Some(61.5),
                clock_mhz: Some(4200.0),
                voltage_v: Some(1.175),
                power_w: Some(48.2),
                usage_percent: Some(37.0),
            },
            gpu: Some(GpuMetrics {
                name: "NVIDIA".to_owned(),
                temperature_c: Some(52),
                usage_percent: Some(21),
                power_w: Some(31.5),
                vram_used_bytes: Some(1024),
                vram_total_bytes: Some(2048),
                ..GpuMetrics::default()
            }),
            ram: Some(RamMetrics {
                used_bytes: 8,
                total_bytes: 16,
            }),
            notes: Vec::new(),
        }
    }

    /// Every column gets a field, and the values land in the documented order.
    #[test]
    fn full_reading_fills_every_column() {
        let text = row(&full(), "2026-12-01 21:18:20");
        assert_eq!(text.split(';').count(), HEADER.split(';').count());
        assert_eq!(
            text,
            "2026-12-01 21:18:20;62;4200;1,175;48,2;37;52;21;31,5;50;50;livre"
        );
    }

    /// Without sensors the fields stay empty instead of reading as zero.
    #[test]
    fn missing_sensors_leave_empty_fields() {
        let stamp = "2026-12-01 21:18:20";
        let text = row(&Snapshot::default(), stamp);
        assert_eq!(text.split(';').count(), HEADER.split(';').count());
        // Ten sensor columns stay empty between the stamp and the state.
        assert_eq!(text, format!("{stamp}{}livre", ";".repeat(11)));
    }

    /// A decimal comma, and nothing at all when the sensor is silent.
    #[test]
    fn decimals_use_a_comma() {
        assert_eq!(number(Some(1.5), 1), "1,5");
        assert_eq!(number(Some(1.175), 3), "1,175");
        assert_eq!(number(None, 1), "");
    }
}
