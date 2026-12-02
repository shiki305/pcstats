//! Finds which SMU mailbox accepts the static overclock commands.
//!
//! The PawnIO module always talks to the PSMU mailbox, while RyzenAdj drives
//! the MP1 mailbox on Cezanne. Both answered the no-op test message, so the
//! only way to tell them apart is to send a real command and read the status
//! byte back.
//!
//! # What this probe does and does not do
//!
//! It sends `oc-clk` with the clock the CPU is already running (3400 MHz) and
//! `oc-volt` with the SVI2 code for the voltage it is already running. It never
//! sends `enable-oc`, and without that command the SMU does not latch either
//! value into a static operating point. Nothing on the machine changes; the
//! probe only learns whether the command is known and accepted.

use std::process::ExitCode;

use oc_probe::{MP1, PSMU, status_name};
use pawnio::{PawnIo, PawnIoError};

/// The no-op message every mailbox answers.
const TEST: u32 = 0x01;

/// Current P-state, so the probe writes back what the CPU is already using.
const CLOCK_MHZ: u32 = 3400;
/// SVI2 code for 1.287 V: `((1550 - 1287) * 4 + 24) / 25`.
const VOLTAGE_CODE: u32 = 43;

fn report(label: &str, result: Result<u8, PawnIoError>) {
    match result {
        Ok(status) => println!("  {label:<34} 0x{status:02X}  {}", status_name(status)),
        Err(error) => println!("  {label:<34} erro: {error}"),
    }
}

fn main() -> ExitCode {
    let pawnio = match PawnIo::open(pawnio_modules::RYZEN_SMU) {
        Ok(pawnio) => pawnio,
        Err(error) => {
            println!("Nao foi possivel abrir o PawnIO: {error}");
            println!("Execute este programa em um PowerShell de administrador.");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "Enviando oc-clk {} MHz e oc-volt codigo {} (1.287 V).",
        CLOCK_MHZ, VOLTAGE_CODE
    );
    println!("enable-oc NAO e enviado: os valores nao entram em vigor.");
    println!();

    println!("Mailbox MP1 (0x{:07X}):", MP1.msg);
    report(
        "mensagem de teste 0x01",
        MP1.send(&pawnio, TEST, [0x47, 0, 0, 0, 0, 0]),
    );
    report(
        "oc-clk 0x31",
        MP1.send(&pawnio, 0x31, [CLOCK_MHZ, 0, 0, 0, 0, 0]),
    );
    report(
        "oc-volt 0x33",
        MP1.send(&pawnio, 0x33, [VOLTAGE_CODE, 0, 0, 0, 0, 0]),
    );

    println!();
    println!("Mailbox PSMU (0x{:07X}):", PSMU.msg);
    report(
        "mensagem de teste 0x01",
        PSMU.send(&pawnio, TEST, [0x47, 0, 0, 0, 0, 0]),
    );
    report(
        "oc-clk 0x19",
        PSMU.send(&pawnio, 0x19, [CLOCK_MHZ, 0, 0, 0, 0, 0]),
    );
    report(
        "oc-volt 0x1B",
        PSMU.send(&pawnio, 0x1B, [VOLTAGE_CODE, 0, 0, 0, 0, 0]),
    );

    println!();
    println!("Concluido. Nenhum modo estatico foi ativado.");
    ExitCode::SUCCESS
}