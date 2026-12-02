//! Sends a real static-clock cycle and verifies it through the MSRs.
//!
//! Earlier probes found that `oc-clk` and `oc-volt` come back as
//! `CmdRejectedPrereq`, which points at the SMU wanting manual mode enabled
//! first. This probe tests that order: `enable-oc`, then the clock, then the
//! voltage, a short pause, and `disable-oc`.
//!
//! # Safety
//!
//! Both values written are the ones the CPU is already running, so even if the
//! static mode latches it reproduces the current operating point. The mode is
//! turned off again at the end and the MSR is read before, during and after to
//! show what actually happened. Nothing is persistent: static mode lives in the
//! SMU and disappears on reboot.

use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use oc_probe::{MP1, status_name};
use pawnio::PawnIo;
use sensor_ryzen::RyzenSensors;

/// Clock the CPU is idle at, so the probe writes back the current state.
const CLOCK_MHZ: u32 = 3400;
/// SVI2 code for 1.287 V: `((1550 - 1287) * 4 + 24) / 25`.
const VOLTAGE_CODE: u32 = 43;

/// `enable-oc` on the MP1 mailbox.
const ENABLE_OC: u32 = 0x2F;
/// `oc-clk`.
const OC_CLK: u32 = 0x31;
/// `oc-volt`.
const OC_VOLT: u32 = 0x33;
/// `disable-oc`.
const DISABLE_OC: u32 = 0x30;

fn settle() {
    sleep(Duration::from_millis(700));
}

fn state(sensors: &RyzenSensors) -> String {
    match sensors.clock_and_voltage() {
        Ok((mhz, volts)) => format!("{mhz:.0} MHz @ {volts:.3} V"),
        Err(error) => format!("indisponível ({error})"),
    }
}

fn send(pawnio: &PawnIo, command: u32, value: u32, label: &str) -> Option<u8> {
    match MP1.send(pawnio, command, [value, 0, 0, 0, 0, 0]) {
        Ok(status) => {
            println!(
                "  {label:<26} 0x{status:02X}  {}",
                status_name(status)
            );
            Some(status)
        }
        Err(error) => {
            println!("  {label:<26} erro: {error}");
            None
        }
    }
}

fn main() -> ExitCode {
    let pawnio = match PawnIo::open(pawnio_modules::RYZEN_SMU) {
        Ok(pawnio) => pawnio,
        Err(error) => {
            println!("Nao foi possivel abrir o PawnIO: {error}");
            println!("Execute em um PowerShell de administrador.");
            return ExitCode::FAILURE;
        }
    };
    let sensors = match RyzenSensors::open() {
        Ok(sensors) => sensors,
        Err(error) => {
            println!("Nao foi possivel abrir os sensores da CPU: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("Antes:            {}", state(&sensors));
    println!();
    println!("Sequencia: enable-oc, oc-clk {CLOCK_MHZ} MHz, oc-volt codigo {VOLTAGE_CODE} (1.287 V), disable-oc.");
    println!("O modo fica ativo por cerca de 2 segundos e e desligado no fim.");
    println!();

    let enabled = send(&pawnio, ENABLE_OC, 0, "enable-oc 0x2F");

    let mut clocked = None;
    let mut volted = None;
    if enabled == Some(0x01) {
        clocked = send(&pawnio, OC_CLK, CLOCK_MHZ, "oc-clk 0x31");
        volted = send(&pawnio, OC_VOLT, VOLTAGE_CODE, "oc-volt 0x33");
        settle();
        println!();
        println!("Durante:          {}", state(&sensors));
        println!("                  Tctl {:.1} C", sensors.package_temperature().unwrap_or(f32::NAN));
    }

    println!();
    println!("Desligando o modo estatico.");
    send(&pawnio, DISABLE_OC, 0, "disable-oc 0x30");
    settle();
    println!("Depois:           {}", state(&sensors));
    println!();

    match (enabled, clocked, volted) {
        (Some(0x01), Some(0x01), Some(0x01)) => {
            println!("Resultado: o SMU aceitou a sequencia enable -> clock -> tensao.");
        }
        (Some(0x01), clock, volt) => {
            println!("Resultado: enable-oc passou, mas clock={clock:?} e tensao={volt:?}.");
        }
        (status, _, _) => {
            println!("Resultado: enable-oc devolveu {status:?} — o modo manual nem abriu.");
            println!("Isso costuma significar bloqueio de BIOS/placa para OC via SMU.");
        }
    }

    ExitCode::SUCCESS
}