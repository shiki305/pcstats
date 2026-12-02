//! Reports which SMU mailbox answers on this machine.
//!
//! Before the app can set a manual clock and voltage it must know which
//! mailbox the firmware on this CPU listens to. PawnIO's `RyzenSMU` module
//! picks one per CPU family; RyzenAdj writes to another one for Cezanne, so
//! this probe sends the harmless SMU test message to each candidate and
//! reports the answer.
//!
//! Run it from an elevated shell. Nothing is changed permanently: the test
//! message only echoes an argument back.

use std::process::ExitCode;

use pawnio::{PawnIo, PawnIoError};

/// CodeName values from the `RyzenSMU` module source.
const CODE_NAMES: [&str; 42] = [
    "Colfax",
    "Renoir",
    "Picasso",
    "Matisse",
    "Threadripper",
    "CastlePeak",
    "RavenRidge",
    "RavenRidge2",
    "SummitRidge",
    "PinnacleRidge",
    "Rembrandt",
    "Vermeer",
    "Vangogh",
    "Cezanne",
    "Milan",
    "Dali",
    "Raphael",
    "GraniteRidge",
    "Naples",
    "FireFlight",
    "Rome",
    "Chagall",
    "Lucienne",
    "Phoenix",
    "Phoenix2",
    "Mendocino",
    "Genoa",
    "StormPeak",
    "DragonRange",
    "Mero",
    "HawkPoint",
    "StrixPoint",
    "StrixHalo",
    "KrackanPoint",
    "KrackanPoint2",
    "Turin",
    "TurinD",
    "Bergamo",
    "ShimadaPeak",
    "Carrizo",
    "BristolRidge",
    "StoneyRidge",
];

/// Mailbox register triples: message, response, argument base.
struct Mailbox {
    label: &'static str,
    message: u32,
    response: u32,
    arguments: u32,
}

const MAILBOXES: [Mailbox; 3] = [
    Mailbox {
        label: "PSMU (o modulo usa este)",
        message: 0x03B1_0A20,
        response: 0x03B1_0A80,
        arguments: 0x03B1_0A88,
    },
    Mailbox {
        label: "MP1 (tabela do modulo)",
        message: 0x03B1_0524,
        response: 0x03B1_0570,
        arguments: 0x03B1_0A40,
    },
    Mailbox {
        label: "MP1 (RyzenAdj no Cezanne)",
        message: 0x03B1_0528,
        response: 0x03B1_0564,
        arguments: 0x03B1_0998,
    },
];

/// SMU test message and its argument.
const SMU_TEST_MESSAGE: u32 = 0x01;
const SMU_TEST_ARGUMENT: u32 = 0x47;
/// Response code the firmware returns when it accepted the message.
const SMU_OK: u32 = 0x01;

fn main() -> ExitCode {
    let pawnio = match PawnIo::open(pawnio_modules::RYZEN_SMU) {
        Ok(handle) => handle,
        Err(error) => {
            println!("Nao foi possivel abrir o RyzenSMU: {error}");
            println!("Rode este programa como administrador, com o PawnIO instalado.");
            return ExitCode::FAILURE;
        }
    };

    match PawnIo::driver_version() {
        Ok(version) => println!("PawnIO driver: {version}"),
        Err(error) => println!("Versao do driver indisponivel: {error}"),
    }

    report_code_name(&pawnio);
    report_smu_version(&pawnio);
    report_module_mailbox(&pawnio);

    println!();
    println!("Testando cada mailbox com a mensagem de teste do SMU...");
    for mailbox in &MAILBOXES {
        match test_mailbox(&pawnio, mailbox) {
            Ok(SMU_OK) => println!("  {:<28} respondeu OK", mailbox.label),
            Ok(code) => println!("  {:<28} respondeu 0x{code:02X}", mailbox.label),
            Err(error) => println!("  {:<28} erro: {error}", mailbox.label),
        }
    }

    println!();
    println!("Nada foi alterado: a mensagem de teste so devolve o argumento.");
    ExitCode::SUCCESS
}

fn report_code_name(pawnio: &PawnIo) {
    match pawnio.execute(c"ioctl_get_code_name", &[], 1) {
        Ok(out) => {
            let id = out[0] as i32;
            let name = usize::try_from(id)
                .ok()
                .and_then(|index| CODE_NAMES.get(index))
                .copied()
                .unwrap_or("desconhecido");
            println!("CPU reconhecida: {name} (indice {id})");
        }
        Err(error) => println!("Nome da CPU indisponivel: {error}"),
    }
}

fn report_smu_version(pawnio: &PawnIo) {
    match pawnio.execute(c"ioctl_get_smu_version", &[], 1) {
        Ok(out) => println!("Versao do firmware SMU: {:#x}", out[0]),
        Err(error) => println!("Versao do SMU indisponivel: {error}"),
    }
}

/// Sends the test message through the module, which picks its own mailbox.
fn report_module_mailbox(pawnio: &PawnIo) {
    let args = [u64::from(SMU_TEST_ARGUMENT), 0, 0, 0, 0, 0];
    match pawnio.smu_send(SMU_TEST_MESSAGE, args) {
        Ok(reply) => println!(
            "Mailbox do modulo: OK (arg0 = {:#x}, esperado {:#x})",
            reply[0], SMU_TEST_ARGUMENT
        ),
        Err(error) => println!("Mailbox do modulo: {error}"),
    }
}

/// Writes the test message straight into one mailbox and waits for a reply.
fn test_mailbox(pawnio: &PawnIo, mailbox: &Mailbox) -> Result<u32, PawnIoError> {
    // A command may still be in flight: wait for the response to clear.
    for _ in 0..8192 {
        if pawnio.smu_read(mailbox.response)? != 0 {
            break;
        }
    }
    pawnio.smu_write(mailbox.response, 0)?;

    for slot in 0..6 {
        pawnio.smu_write(mailbox.arguments + 4 * slot, 0)?;
    }
    pawnio.smu_write(mailbox.arguments, SMU_TEST_ARGUMENT)?;
    pawnio.smu_write(mailbox.message, SMU_TEST_MESSAGE)?;

    for _ in 0..200_000 {
        let response = pawnio.smu_read(mailbox.response)?;
        if response != 0 {
            let echoed = pawnio.smu_read(mailbox.arguments)?;
            if echoed != SMU_TEST_ARGUMENT && response == SMU_OK {
                println!(
                    "  aviso: {} respondeu OK mas devolveu {:#x}",
                    mailbox.label, echoed
                );
            }
            return Ok(response);
        }
    }
    Ok(0)
}