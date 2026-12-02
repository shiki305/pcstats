//! Prints every sensor once a second: RAM and CPU usage always, and the CPU
//! temperature, clock, voltage and package power when PawnIO is reachable.
//!
//! CPU usage and RAM work without elevation; the CPU register reads need an
//! elevated process, so run this from an administrator shell for the full set.

use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

use sensor_cpu_use::CpuUsage;
use sensor_memory::memory;
use sensor_ryzen::{PackagePower, RyzenSensors};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

fn main() -> ExitCode {
    let cpu_usage = match CpuUsage::new() {
        Ok(counter) => Some(counter),
        Err(error) => {
            println!("CPU usage unavailable: {error}");
            None
        }
    };

    let ryzen = match RyzenSensors::open() {
        Ok(sensors) => Some(sensors),
        Err(error) => {
            println!("CPU registers unavailable: {error}");
            None
        }
    };

    let mut power = ryzen
        .as_ref()
        .and_then(|sensors| sensors.energy_unit_joules().ok())
        .map(PackagePower::new);

    println!();
    for _ in 0..5 {
        let now = Instant::now();

        let usage = cpu_usage
            .as_ref()
            .and_then(|counter| counter.sample().ok())
            .map(|percent| format!("{percent:5.1}%"))
            .unwrap_or_else(|| "  n/a".to_owned());

        let (temperature, clock, voltage) = match ryzen.as_ref() {
            Some(sensors) => {
                let temperature = sensors
                    .package_temperature()
                    .map(|celsius| format!("{celsius:5.1} C"))
                    .unwrap_or_else(|_| "  n/a  ".to_owned());
                let (clock, voltage) = sensors
                    .clock_and_voltage()
                    .map(|(mhz, volts)| (format!("{mhz:6.0} MHz"), format!("{volts:.3} V")))
                    .unwrap_or_else(|_| ("   n/a".to_owned(), "  n/a".to_owned()));
                (temperature, clock, voltage)
            }
            None => (
                "  n/a  ".to_owned(),
                "   n/a".to_owned(),
                "  n/a".to_owned(),
            ),
        };

        let watts = match (power.as_mut(), ryzen.as_ref()) {
            (Some(meter), Some(sensors)) => sensors
                .package_energy_count()
                .ok()
                .and_then(|count| meter.sample(count, now))
                .map(|w| format!("{w:5.1} W"))
                .unwrap_or_else(|| "  ...  ".to_owned()),
            _ => "  n/a  ".to_owned(),
        };

        let ram = memory()
            .map(|m| {
                format!(
                    "{:4.1} / {:4.1} GB  {:4.0}%",
                    m.used_bytes() as f64 / GIB,
                    m.total_bytes as f64 / GIB,
                    m.used_percent()
                )
            })
            .unwrap_or_else(|_| "n/a".to_owned());

        println!("CPU {temperature}  {clock}  {voltage}  {watts}  load {usage}   RAM {ram}");
        sleep(Duration::from_secs(1));
    }
    println!();

    ExitCode::SUCCESS
}