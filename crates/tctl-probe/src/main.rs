//! Marco 1 probe: read the Ryzen package temperature once a second.
//!
//! Validate the PawnIO FFI and the `Tctl` decode against HWiNFO running side by
//! side on the same machine. Requires PawnIO installed and an elevated shell,
//! since the driver only accepts an administrator client.
//!
//! On an unsupported CPU the module refuses to load and the probe reports the
//! reason instead of failing hard.

use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

fn main() -> ExitCode {
    match pawnio::PawnIo::driver_version() {
        Ok(version) => println!("PawnIO driver version: {version}"),
        Err(e) => {
            eprintln!("PawnIO driver unavailable: {e}");
            return ExitCode::FAILURE;
        }
    }

    let sensors = match sensor_ryzen::RyzenSensors::open() {
        Ok(sensors) => sensors,
        Err(e) => {
            eprintln!("could not start the AMD sensor module: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("\nSampling Tctl for 5 s - compare against HWiNFO...\n");
    let mut failures = 0u32;
    for _ in 0..5 {
        match sensors.package_temperature() {
            Ok(celsius) => println!("  Tctl/Tdie: {celsius:6.2} C"),
            Err(e) => {
                println!("  read failed: {e}");
                failures += 1;
            }
        }
        sleep(Duration::from_secs(1));
    }

    if failures > 0 {
        eprintln!("\n{failures} of 5 reads failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
