//! Reads the first NVIDIA GPU and prints every metric, so the values can be
//! compared against GPU-Z or the Task Manager. Needs no elevation.

use std::fmt::Display;
use std::process::ExitCode;

use sensor_nvml::GpuSensors;

fn main() -> ExitCode {
    let count = match GpuSensors::device_count() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("NVML init failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("NVML: {count} GPU(s) detected");

    let gpu = match GpuSensors::open(0) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("GPU 0 could not be opened: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("GPU 0: {}", gpu.name());
    println!();

    show("Core temp", gpu.core_temperature().map(|v| format!("{v} C")));
    show(
        "Mem temp",
        gpu.memory_temperature()
            .map(|v| v.map_or_else(|| "not reported".to_owned(), |c| format!("{c} C"))),
    );
    show(
        "Utilization",
        gpu.utilization().map(|(g, m)| format!("gpu {g}% / mem {m}%")),
    );
    show("SM clock", gpu.clock_sm_mhz().map(|v| format!("{v} MHz")));
    show("Mem clock", gpu.clock_memory_mhz().map(|v| format!("{v} MHz")));
    show(
        "Power",
        gpu.power_milliwatts().map(|v| format!("{:.1} W", v as f32 / 1000.0)),
    );
    show(
        "Power limit",
        gpu.power_limit_milliwatts()
            .map(|v| format!("{:.1} W", v as f32 / 1000.0)),
    );
    show(
        "VRAM",
        gpu.memory_bytes()
            .map(|(u, t)| format!("{} / {} MB", u / 1024 / 1024, t / 1024 / 1024)),
    );
    show("Fan", gpu.fan_percent().map(|v| format!("{v} %")));

    ExitCode::SUCCESS
}

fn show<T, E>(label: &str, result: Result<T, E>)
where
    T: Display,
    E: Display,
{
    match result {
        Ok(v) => println!("  {label:<12} {v}"),
        Err(e) => println!("  {label:<12} <unavailable: {e}>"),
    }
}
