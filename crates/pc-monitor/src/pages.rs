//! The pages the sidebar switches between.
//!
//! Every page is a plain function taking what it needs, so a missing sensor
//! only empties the cards it feeds.

use eframe::egui::{self, Color32, RichText};
use sensor_hub::{CpuMetrics, GpuMetrics, RamMetrics, Snapshot, Throttle};

use crate::history::{self, History};
use crate::hotkey;
use crate::gpupower::{self, PowerAction, PowerUi};
use crate::icons;
use crate::profiles::{self, ProfileAction, ProfilesUi};
use crate::theme;
use crate::undervolt::{self, UndervoltAction, UndervoltUi};
use crate::widgets::{self, Line, Tile};

/// One entry of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Headline numbers.
    Dashboard,
    /// Processor detail, including the static clock and voltage.
    Cpu,
    /// Graphics card detail.
    Gpu,
    /// Saved combinations of clock, voltage and power ceiling.
    Profiles,
    /// System memory.
    Memory,
    /// Graphs of everything recorded so far.
    History,
    /// Overlay behaviour and hotkey.
    Settings,
    /// Where things come from and what is on.
    About,
}

impl Page {
    /// Every page, in sidebar order.
    pub const ALL: [Page; 8] = [
        Page::Dashboard,
        Page::Cpu,
        Page::Gpu,
        Page::Profiles,
        Page::Memory,
        Page::History,
        Page::Settings,
        Page::About,
    ];

    /// Sidebar label.
    pub fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Painel",
            Page::Cpu => "Processador",
            Page::Gpu => "Placa de vídeo",
            Page::Profiles => "Perfis",
            Page::Memory => "Memória",
            Page::History => "Histórico",
            Page::Settings => "Config",
            Page::About => "Sobre",
        }
    }

    /// One-line description under the page title.
    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Dashboard => "Tudo que importa, de relance",
            Page::Cpu => "Temperatura, clock, tensão, potência e undervolt",
            Page::Gpu => "Uso, temperatura e memória de vídeo",
            Page::Profiles => "Combinações salvas de clock, tensão e teto de potência",
            Page::Memory => "Memória do sistema em uso",
            Page::History => "Últimos quatro minutos, segundo a segundo",
            Page::Settings => "Atalho e comportamento do overlay",
            Page::About => "Sensores, permissões e atalhos",
        }
    }

    /// Accent used by the page title and its highlights.
    pub fn accent(self) -> Color32 {
        match self {
            Page::Dashboard => theme::RAM,
            Page::Cpu => theme::CPU,
            Page::Gpu => theme::GPU,
            Page::Profiles => theme::TUNE,
            Page::Memory => theme::RAM,
            Page::History => theme::RAM,
            Page::Settings => theme::TUNE,
            Page::About => theme::MUTED,
        }
    }
}

/// State the pages may read or change besides the sensor snapshot.
pub struct Settings<'a> {
    /// Combination that opens and closes the overlay.
    pub combo: &'a mut hotkey::Combo,
    /// `true` while the next key press becomes the combination.
    pub capturing: &'a mut bool,
    /// Whether the strip refuses to be dragged.
    pub locked: &'a mut bool,
    /// Whether the readings are being written to the CSV file.
    pub logging: &'a mut bool,
    /// `registro.csv · 128 KB`, when the path is known.
    pub log_file: Option<String>,
    /// Whether the system accepted the current combination.
    pub registered: bool,
}

/// What a page asked the app to do. The pages themselves never write to the
/// hardware or to the window; the app applies these afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Apply, keep or drop the static clock and voltage.
    Undervolt(UndervoltAction),
    /// Apply, keep or drop the GPU power ceiling.
    Power(PowerAction),
    /// Save, apply or drop a saved profile.
    Profile(ProfileAction),
    /// Show the folder the CSV file lives in.
    OpenLogFolder,
    /// Put the shipped combination back.
    ResetCombo,
}


/// Draw the selected page. The long argument list is the state a page may read
/// or change; grouping it in a struct would only move the same fields around.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    page: Page,
    snapshot: Option<&Snapshot>,
    history: &History,
    undervolt_state: &mut UndervoltUi,
    power_state: &mut PowerUi,
    profiles_state: &mut ProfilesUi,
    settings: &mut Settings<'_>,
    tuning_available: bool,
    power_available: bool,
    elevated: bool,
    notes: &[String],
) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    match page {
        Page::Dashboard => dashboard(ui, snapshot, history, notes),
        Page::Cpu => cpu(
            ui,
            snapshot,
            history,
            undervolt_state,
            tuning_available,
            &mut outcomes,
        ),
        Page::Gpu => gpu(ui, snapshot, history, power_state, power_available, &mut outcomes),
        Page::Profiles => profiles_page(
            ui,
            profiles_state,
            undervolt_state,
            power_state,
            power_available,
            &mut outcomes,
        ),
        Page::Memory => memory(ui, snapshot, history),
        Page::History => graphs(ui, history),
        Page::Settings => settings_page(ui, settings, &mut outcomes),
        Page::About => about(ui, snapshot, elevated, notes, settings),
    }
    outcomes
}

/// The saved profiles: what the two tuning cards are holding right now, and
/// the list the user can apply or delete. Applying only asks; the app runs the
/// same calls as the cards behind it.
fn profiles_page(
    ui: &mut egui::Ui,
    state: &mut ProfilesUi,
    undervolt_state: &UndervoltUi,
    power_state: &PowerUi,
    power_available: bool,
    outcomes: &mut Vec<Outcome>,
) {
    let current = (undervolt_state.clock_mhz, undervolt_state.millivolts);
    let current_watts = power_available.then_some(power_state.watts);
    if let Some(action) = profiles::card(ui, state, current, current_watts) {
        outcomes.push(Outcome::Profile(action));
    }

    ui.add_space(12.0);

    widgets::section(ui, "COMO FUNCIONA", theme::MUTED, None, |ui| {
        widgets::note(
            ui,
            "Salvar guarda o clock e a tensão que estão nos campos da aba Processador e o teto de potência da aba Placa de vídeo.",
        );
        widgets::note(
            ui,
            "Aplicar um perfil liga os dois de uma vez, com a mesma contagem de 15 segundos: sem confirmar, volta ao normal.",
        );
        widgets::note(
            ui,
            "Os perfis ficam em %APPDATA%\\pc-monitor\\profiles.txt e nada é aplicado ao abrir o programa.",
        );
    });
}

/// Overlay behaviour: the hotkey and the lock.
fn settings_page(ui: &mut egui::Ui, settings: &mut Settings<'_>, outcomes: &mut Vec<Outcome>) {
    widgets::section(ui, "ATALHO DO OVERLAY", theme::TUNE, None, |ui| {
        widgets::kv(ui, "Combinação", Some(settings.combo.label()), theme::TEXT);
        widgets::kv(
            ui,
            "Registrado",
            Some(if settings.registered {
                "sim".to_owned()
            } else {
                "ocupado por outro programa".to_owned()
            }),
            if settings.registered {
                theme::GPU
            } else {
                theme::CPU
            },
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let label = if *settings.capturing {
                "Cancelar"
            } else {
                "Trocar atalho"
            };
            if ui.button(label).clicked() {
                *settings.capturing = !*settings.capturing;
            }
            if ui.button("Padrão (Ctrl+Alt+O)").clicked() {
                outcomes.push(Outcome::ResetCombo);
            }
        });
        ui.add_space(6.0);
        if *settings.capturing {
            widgets::note(
                ui,
                "Aperte a combinação agora. Precisa de pelo menos um modificador (Ctrl, Alt ou Shift). Esc cancela.",
            );
        } else {
            widgets::note(ui, "A combinação vale para o sistema todo e fica salva.");
        }
    });

    ui.add_space(12.0);

    widgets::section(ui, "JANELA", theme::RAM, None, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(15.0), egui::Sense::hover());
            icons::paint(
                ui.painter(),
                if *settings.locked { icons::Icon::Lock } else { icons::Icon::Unlock },
                rect,
                theme::TUNE,
            );
            ui.checkbox(settings.locked, "Travar a posição da barra");
        });
        ui.add_space(6.0);
        if settings.registered {
            widgets::note(
                ui,
                "Os botões de mostrar e ocultar o overlay ficam na barra lateral. Arrastar a barra move o overlay; travado, ela fica onde está. O botão direito traz as mesmas opções.",
            );
        } else {
            widgets::note(
                ui,
                "O atalho está ocupado por outro programa: escolha outra combinação para poder usar o overlay.",
            );
        }
    });

    ui.add_space(12.0);

    widgets::section(ui, "SOBRE O OVERLAY", theme::MUTED, None, |ui| {
        widgets::note(
            ui,
            "Nada aqui escreve no hardware: o undervolt continua sendo só o botão Aplicar.",
        );
    });

    ui.add_space(12.0);

    widgets::section(ui, "BANDEJA", theme::GPU, None, |ui| {
        widgets::note(
            ui,
            "O ícone perto do relógio tem as opções Mostrar janela, Mostrar ou ocultar o overlay e Sair.",
        );
        widgets::note(
            ui,
            "Fechar ou minimizar a janela esconde o programa na bandeja, e ele segue lendo os sensores. Só o Sair encerra de verdade, e aí o undervolt e o teto de potência voltam ao normal.",
        );
        widgets::note(
            ui,
            "O atalho do overlay também traz a janela de volta quando ela está na bandeja.",
        );
    });

    ui.add_space(12.0);

    widgets::section(ui, "REGISTRO", theme::RAM, None, |ui| {
        ui.checkbox(settings.logging, "Gravar uma linha por segundo");
        ui.add_space(6.0);
        widgets::kv(ui, "Arquivo", settings.log_file.clone(), theme::MUTED);
        if !*settings.logging {
            widgets::kv(ui, "Estado", Some("parado".to_owned()), theme::FAINT);
        }
        ui.add_space(8.0);
        if ui.button("Abrir pasta").clicked() {
            outcomes.push(Outcome::OpenLogFolder);
        }
        ui.add_space(6.0);
        widgets::note(
            ui,
            "As colunas são hora, temperatura, clock, tensão, potência e uso da CPU, da GPU e da memória, mais o motivo de o processador estar limitado.",
        );
        widgets::note(
            ui,
            "Fica em %APPDATA%\\pc-monitor. Ao passar de 5 MB, o arquivo atual vira registro.antigo.csv e um novo começa; nada é escrito com a chave desligada.",
        );
    });
}


fn live_clock(snapshot: Option<&Snapshot>) -> Option<(f32, f32)> {
    snapshot.and_then(|snapshot| {
        let clock = snapshot.cpu.clock_mhz?;
        let voltage = snapshot.cpu.voltage_v?;
        Some((clock, voltage))
    })
}

fn dashboard(ui: &mut egui::Ui, snapshot: Option<&Snapshot>, history: &History, notes: &[String]) {
    let cpu = snapshot.map(|snapshot| &snapshot.cpu);
    let gpu = snapshot.and_then(|snapshot| snapshot.gpu.as_ref());
    let ram = snapshot.and_then(|snapshot| snapshot.ram);

    widgets::tiles(
        ui,
        &[
            Tile {
                label: "TEMPERATURA DA CPU",
                value: number_opt(cpu.and_then(|cpu| cpu.temperature_c), 0),
                unit: "°C",
                color: theme::temperature_opt(cpu.and_then(|cpu| cpu.temperature_c)),
                fraction: cpu.and_then(|cpu| cpu.temperature_c).map(|value| value / 100.0),
                spark: Some(&history.cpu_temperature),
            },
            Tile {
                label: "POTÊNCIA DA CPU",
                value: number_opt(cpu.and_then(|cpu| cpu.power_w), 1),
                unit: "W",
                color: theme::power(cpu.and_then(|cpu| cpu.power_w), Some(65.0)),
                fraction: cpu
                    .and_then(|cpu| cpu.power_w)
                    .map(|value| value / 65.0),
                spark: Some(&history.cpu_power),
            },
            Tile {
                label: "TEMPERATURA DA GPU",
                value: number_opt(gpu.and_then(|gpu| gpu.temperature_c).map(|value| value as f32), 0),
                unit: "°C",
                color: theme::temperature_opt(gpu.and_then(|gpu| gpu.temperature_c).map(|value| value as f32)),
                fraction: gpu
                    .and_then(|gpu| gpu.temperature_c)
                    .map(|value| value as f32 / 100.0),
                spark: Some(&history.gpu_temperature),
            },
            Tile {
                label: "USO DA GPU",
                value: number_opt(gpu.and_then(|gpu| gpu.usage_percent).map(|value| value as f32), 0),
                unit: "%",
                color: theme::temperature_opt(gpu.and_then(|gpu| gpu.usage_percent).map(|value| value as f32)),
                fraction: gpu
                    .and_then(|gpu| gpu.usage_percent)
                    .map(|value| value as f32 / 100.0),
                spark: Some(&history.gpu_load),
            },
        ],
    );

    ui.add_space(12.0);

    widgets::section(ui, "PROCESSADOR", theme::CPU, None, |ui| {
        widgets::kv(ui, "Uso", percent(cpu.and_then(|cpu| cpu.usage_percent), 1), theme::CPU);
        widgets::kv(ui, "Clock", clock(cpu.and_then(|cpu| cpu.clock_mhz)), theme::TEXT);
        widgets::kv(ui, "Tensão", voltage(cpu.and_then(|cpu| cpu.voltage_v)), theme::TEXT);
    });

    if let Some(note) = throttle_note(cpu) {
        ui.add_space(10.0);
        widgets::note(ui, &note);
    }

    ui.add_space(12.0);

    widgets::section(ui, "MEMÓRIA", theme::RAM, None, |ui| {
        if let Some(ram) = ram {
            widgets::bar(ui, ram.used_percent() / 100.0, theme::RAM, "");
            ui.add_space(6.0);
            widgets::kv(ui, "Em uso", Some(gigabytes(ram.used_bytes)), theme::TEXT);
            widgets::kv(ui, "Total", Some(gigabytes(ram.total_bytes)), theme::MUTED);
        } else {
            widgets::kv(ui, "Em uso", None, theme::FAINT);
        }
    });

    if !notes.is_empty() {
        ui.add_space(12.0);
        for note in notes {
            widgets::note(ui, note);
        }
    }
}

/// The warning line for a throttle state, when there is something to warn about.
fn throttle_note(cpu: Option<&CpuMetrics>) -> Option<String> {
    let cpu = cpu?;
    match cpu.throttle() {
        Throttle::Free => None,
        Throttle::Thermal => Some(format!(
            "Limite térmico: {} °C. O processador está reduzindo o clock para se proteger.",
            number_opt(cpu.temperature_c, 0)
        )),
        Throttle::Limited => Some(format!(
            "Clock em {} MHz com {} de carga e {} °C: o limite não é a temperatura, e sim potência ou corrente (PPT/TDC/EDC).",
            number_opt(cpu.clock_mhz, 0),
            percent(cpu.usage_percent, 0).unwrap_or_else(|| "--".to_owned()),
            number_opt(cpu.temperature_c, 0)
        )),
    }
}

fn cpu(
    ui: &mut egui::Ui,
    snapshot: Option<&Snapshot>,
    history: &History,
    undervolt_state: &mut UndervoltUi,
    tuning_available: bool,
    outcomes: &mut Vec<Outcome>,
) {
    let cpu = snapshot.map(|snapshot| &snapshot.cpu);

    widgets::tiles(
        ui,
        &[
            Tile {
                label: "TEMPERATURA",
                value: number_opt(cpu.and_then(|cpu| cpu.temperature_c), 1),
                unit: "°C",
                color: theme::temperature_opt(cpu.and_then(|cpu| cpu.temperature_c)),
                fraction: cpu.and_then(|cpu| cpu.temperature_c).map(|value| value / 100.0),
                spark: Some(&history.cpu_temperature),
            },
            Tile {
                label: "CLOCK",
                value: number_opt(cpu.and_then(|cpu| cpu.clock_mhz), 0),
                unit: "MHz",
                color: theme::CPU,
                fraction: cpu
                    .and_then(|cpu| cpu.clock_mhz)
                    .map(|value| value / 4500.0),
                spark: None,
            },
            Tile {
                label: "TENSÃO",
                value: number_opt(cpu.and_then(|cpu| cpu.voltage_v), 3),
                unit: "V",
                color: theme::TEXT,
                fraction: None,
                spark: None,
            },
            Tile {
                label: "POTÊNCIA",
                value: number_opt(cpu.and_then(|cpu| cpu.power_w), 1),
                unit: "W",
                color: theme::power(cpu.and_then(|cpu| cpu.power_w), Some(65.0)),
                fraction: cpu.and_then(|cpu| cpu.power_w).map(|value| value / 65.0),
                spark: Some(&history.cpu_power),
            },
        ],
    );

    if let Some(note) = throttle_note(cpu) {
        ui.add_space(10.0);
        widgets::note(ui, &note);
    }

    ui.add_space(12.0);

    if let Some(action) =
        undervolt::card(ui, undervolt_state, tuning_available, live_clock(snapshot))
    {
        outcomes.push(Outcome::Undervolt(action));
    }

    ui.add_space(12.0);

    let caption = window_caption(history);
    widgets::section(
        ui,
        "HISTÓRICO",
        theme::CPU,
        Some((caption.as_str(), theme::FAINT)),
        |ui| {
            let lines = [
                Line {
                    name: "Temperatura °C",
                    color: theme::CPU,
                    values: &history.cpu_temperature,
                },
                Line {
                    name: "Potência W",
                    color: theme::RAM,
                    values: &history.cpu_power,
                },
            ];
            widgets::chart(ui, "cpu-history", 150.0, &lines, "");
            stats_rows(ui, &lines);
        },
    );

    ui.add_space(12.0);

    widgets::section(ui, "USO", theme::CPU, None, |ui| {
        let usage = cpu.and_then(|cpu| cpu.usage_percent);
        widgets::bar(ui, usage.unwrap_or(0.0) / 100.0, theme::load(usage.unwrap_or(0.0)), "");
        ui.add_space(6.0);
        widgets::kv(ui, "Carga atual", percent(usage, 1), theme::load(usage.unwrap_or(0.0)));
    });
}

fn gpu(
    ui: &mut egui::Ui,
    snapshot: Option<&Snapshot>,
    history: &History,
    power_state: &mut PowerUi,
    power_available: bool,
    outcomes: &mut Vec<Outcome>,
) {
    let gpu: Option<&GpuMetrics> = snapshot.and_then(|snapshot| snapshot.gpu.as_ref());
    let Some(gpu) = gpu else {
        widgets::section(ui, "PLACA DE VÍDEO", theme::GPU, None, |ui| {
            widgets::kv(ui, "Sensor", Some("nenhuma GPU NVIDIA encontrada".to_owned()), theme::FAINT);
        });
        return;
    };

    widgets::section(ui, &gpu.name.to_uppercase(), theme::GPU, None, |ui| {
        widgets::tiles(
            ui,
            &[
                Tile {
                    label: "TEMPERATURA",
                    value: number_opt(gpu.temperature_c.map(|value| value as f32), 0),
                    unit: "°C",
                    color: theme::temperature_opt(gpu.temperature_c.map(|value| value as f32)),
                    fraction: gpu.temperature_c.map(|value| value as f32 / 100.0),
                    spark: Some(&history.gpu_temperature),
                },
                Tile {
                    label: "USO",
                    value: number_opt(gpu.usage_percent.map(|value| value as f32), 0),
                    unit: "%",
                    color: theme::temperature_opt(gpu.usage_percent.map(|value| value as f32)),
                    fraction: gpu.usage_percent.map(|value| value as f32 / 100.0),
                    spark: Some(&history.gpu_load),
                },
                Tile {
                    label: "POTÊNCIA",
                    value: number_opt(gpu.power_w, 1),
                    unit: "W",
                    color: theme::power(gpu.power_w, gpu.power_limit_w),
                    fraction: match (gpu.power_w, gpu.power_limit_w) {
                        (Some(watts), Some(limit)) if limit > 0.0 => Some(watts / limit),
                        _ => None,
                    },
                    spark: Some(&history.gpu_power),
                },
            ],
        );

        ui.add_space(12.0);

        widgets::kv(
            ui,
            "Clock do núcleo",
            gpu.clock_mhz.map(|value| format!("{value} MHz")),
            theme::TEXT,
        );
        widgets::kv(
            ui,
            "Limite de potência",
            gpu.power_limit_w.map(|value| format!("{} W", decimal(value, 1))),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Ventoinha",
            gpu.fan_percent.map(|value| format!("{value} %")),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Memória de vídeo",
            match (gpu.vram_used_bytes, gpu.vram_total_bytes) {
                (Some(used), Some(total)) => Some(format!(
                    "{} / {}",
                    gigabytes(used),
                    gigabytes(total)
                )),
                _ => None,
            },
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Temperatura da VRAM",
            gpu.vram_temperature_c.map(|value| format!("{value} °C")),
            theme::temperature_opt(gpu.vram_temperature_c.map(|value| value as f32)),
        );
    });

    ui.add_space(12.0);

    let range = match (gpu.power_limit_min_w, gpu.power_limit_max_w) {
        (Some(min), Some(max)) => Some((min, max)),
        _ => None,
    };
    if let Some(action) = gpupower::card(
        ui,
        power_state,
        range,
        gpu.power_limit_w,
        power_available,
    ) {
        outcomes.push(Outcome::Power(action));
    }

    ui.add_space(12.0);

    let caption = window_caption(history);
    widgets::section(ui, "HISTÓRICO", theme::GPU, Some((caption.as_str(), theme::FAINT)), |ui| {
        let lines = [
            Line {
                name: "Temperatura °C",
                color: theme::GPU,
                values: &history.gpu_temperature,
            },
            Line {
                name: "Uso %",
                color: theme::RAM,
                values: &history.gpu_load,
            },
        ];
        widgets::chart(ui, "gpu-history", 140.0, &lines, "");
        stats_rows(ui, &lines);
    });
}

fn memory(ui: &mut egui::Ui, snapshot: Option<&Snapshot>, history: &History) {
    let ram: Option<RamMetrics> = snapshot.and_then(|snapshot| snapshot.ram);

    widgets::section(ui, "MEMÓRIA DO SISTEMA", theme::RAM, None, |ui| {
        match ram {
            Some(ram) => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{:.0}", ram.used_percent()))
                            .size(30.0)
                            .strong()
                            .color(theme::load(ram.used_percent())),
                    );
                    ui.label(RichText::new("%").size(12.0).color(theme::MUTED));
                });
                ui.add_space(6.0);
                widgets::bar(ui, ram.used_percent() / 100.0, theme::load(ram.used_percent()), "");
                ui.add_space(10.0);
                widgets::kv(ui, "Em uso", Some(gigabytes(ram.used_bytes)), theme::TEXT);
                widgets::kv(ui, "Total", Some(gigabytes(ram.total_bytes)), theme::MUTED);
            }
            None => widgets::kv(ui, "Em uso", None, theme::FAINT),
        }
    });

    ui.add_space(12.0);

    let caption = window_caption(history);
    widgets::section(ui, "HISTÓRICO", theme::RAM, Some((caption.as_str(), theme::FAINT)), |ui| {
        let lines = [Line {
            name: "Memória em uso %",
            color: theme::RAM,
            values: &history.ram_used,
        }];
        widgets::chart(ui, "ram-history", 150.0, &lines, "");
        stats_rows(ui, &lines);
    });
}

fn graphs(ui: &mut egui::Ui, history: &History) {
    let caption = window_caption(history);

    widgets::section(ui, "TEMPERATURAS", theme::CPU, Some((caption.as_str(), theme::FAINT)), |ui| {
        let lines = [
            Line {
                name: "CPU °C",
                color: theme::CPU,
                values: &history.cpu_temperature,
            },
            Line {
                name: "GPU °C",
                color: theme::GPU,
                values: &history.gpu_temperature,
            },
        ];
        widgets::chart(ui, "history-temperatures", 190.0, &lines, "");
        stats_rows(ui, &lines);
    });

    ui.add_space(12.0);

    widgets::section(ui, "POTÊNCIA", theme::TUNE, Some((caption.as_str(), theme::FAINT)), |ui| {
        let lines = [
            Line {
                name: "CPU W",
                color: theme::CPU,
                values: &history.cpu_power,
            },
            Line {
                name: "GPU W",
                color: theme::GPU,
                values: &history.gpu_power,
            },
        ];
        widgets::chart(ui, "history-power", 170.0, &lines, "");
        stats_rows(ui, &lines);
    });

    ui.add_space(12.0);

    widgets::section(ui, "USO", theme::RAM, Some((caption.as_str(), theme::FAINT)), |ui| {
        let lines = [
            Line {
                name: "CPU %",
                color: theme::CPU,
                values: &history.cpu_load,
            },
            Line {
                name: "GPU %",
                color: theme::GPU,
                values: &history.gpu_load,
            },
            Line {
                name: "Memória %",
                color: theme::RAM,
                values: &history.ram_used,
            },
        ];
        widgets::chart(ui, "history-load", 170.0, &lines, "");
        stats_rows(ui, &lines);
    });
}

/// `1.842 amostras · 31 min`, for the header of a history card.
fn window_caption(history: &History) -> String {
    let samples = history
        .cpu_temperature
        .len()
        .max(history.gpu_temperature.len())
        .max(history.ram_used.len());
    if samples == 0 {
        return "sem leituras".to_owned();
    }
    let minutes = (samples / 60).max(1);
    if minutes >= 60 {
        "1 h".to_owned()
    } else {
        format!("{samples} amostras · {minutes} min")
    }
}

/// Smallest, mean and largest value of each line, right under its chart.
fn stats_rows(ui: &mut egui::Ui, lines: &[Line<'_>]) {
    let mut wrote = false;
    for line in lines {
        let Some(stats) = history::stats(line.values) else {
            continue;
        };
        if !wrote {
            ui.add_space(6.0);
            wrote = true;
        }
        widgets::kv(
            ui,
            line.name,
            Some(format!(
                "mín {} · média {} · máx {}",
                decimal(stats.min, 1),
                decimal(stats.avg, 1),
                decimal(stats.max, 1)
            )),
            line.color,
        );
    }
}

fn about(
    ui: &mut egui::Ui,
    snapshot: Option<&Snapshot>,
    elevated: bool,
    notes: &[String],
    settings: &Settings<'_>,
) {
    widgets::section(ui, "LEITURAS", theme::MUTED, None, |ui| {
        widgets::kv(
            ui,
            "Temperatura da CPU",
            Some("SMN 0x00059800 · Tctl/Tdie".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Clock, tensão e potência da CPU",
            Some("MSR 0xC0010293 e 0xC001029B".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Uso da CPU",
            Some("PDH · % Processor Utility, até 100%".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "GPU: temperatura, clock, potência, ventoinha",
            Some("NVML, do driver NVIDIA".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "GPU: uso, VRAM e temperatura de memória",
            Some("NVML, quando a placa informa".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Memória do sistema",
            Some("GlobalMemoryStatusEx".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Histórico",
            Some("3.600 amostras, uma por segundo".to_owned()),
            theme::MUTED,
        );
        ui.add_space(6.0);
        widgets::note(
            ui,
            "As leituras de CPU passam pelo driver PawnIO, que só atende um processo administrador. Sem ele, só elas ficam de fora; GPU e memória continuam.",
        );
    });

    ui.add_space(12.0);

    widgets::section(ui, "ESCRITA", theme::TUNE, None, |ui| {
        widgets::kv(
            ui,
            "Clock e tensão da CPU",
            Some("SMU · mailbox MP1, volátil".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Teto de potência da GPU",
            Some("NVML · watts".to_owned()),
            theme::MUTED,
        );
        widgets::kv(
            ui,
            "Passo da tensão",
            Some("6,25 mV, o passo do SVI2".to_owned()),
            theme::MUTED,
        );
        ui.add_space(6.0);
        widgets::note(
            ui,
            "Só o botão Aplicar escreve. Depois dele, um contador de 15 segundos devolve tudo ao padrão, a menos que você clique em Manter.",
        );
        widgets::note(
            ui,
            "Nada vai para SPI flash, EC ou NVRAM: o ajuste vive no SMU/MSR e some no power cycle. Nada é reaplicado ao abrir o programa.",
        );
    });

    ui.add_space(12.0);

    widgets::section(ui, "ARQUIVOS", theme::RAM, None, |ui| {
        widgets::kv(
            ui,
            "Perfis, registro e atalho",
            Some("%APPDATA%\\pc-monitor".to_owned()),
            theme::MUTED,
        );
        if let Some(file) = &settings.log_file {
            widgets::kv(ui, "Registro (CSV)", Some(file.clone()), theme::MUTED);
        }
        ui.add_space(6.0);
        widgets::note(
            ui,
            "O teto de potência da GPU e o undervolt da CPU não são salvos em lugar nenhum: apenas os perfis que você nomear.",
        );
    });

    ui.add_space(12.0);

    widgets::section(ui, "PERMISSÕES", theme::MUTED, None, |ui| {
        widgets::kv(
            ui,
            "Administrador",
            Some(if elevated { "sim".to_owned() } else { "não".to_owned() }),
            if elevated { theme::GPU } else { theme::CPU },
        );
        widgets::kv(
            ui,
            "Atalho do overlay",
            Some(settings.combo.label()),
            if settings.registered { theme::TEXT } else { theme::CPU },
        );
        widgets::kv(
            ui,
            "Bandeja",
            Some("fechar esconde; Sair encerra".to_owned()),
            theme::MUTED,
        );
    });

    if let Some(snapshot) = snapshot {
        if !snapshot.notes.is_empty() {
            ui.add_space(12.0);
            widgets::section(ui, "AVISOS", theme::MUTED, None, |ui| {
                for note in &snapshot.notes {
                    widgets::note(ui, note);
                }
            });
        }
    }
    for note in notes {
        widgets::note(ui, note);
    }
}

fn number_opt(value: Option<f32>, places: usize) -> String {
    value.map_or_else(|| "--".to_owned(), |value| decimal(value, places))
}

fn decimal(value: f32, places: usize) -> String {
    format!("{value:.places$}").replace('.', ",")
}

fn percent(value: Option<f32>, places: usize) -> Option<String> {
    value.map(|value| format!("{} %", decimal(value, places)))
}

fn clock(value: Option<f32>) -> Option<String> {
    value.map(|value| format!("{value:.0} MHz"))
}

fn voltage(value: Option<f32>) -> Option<String> {
    value.map(|value| format!("{} V", decimal(value, 3)))
}

fn gigabytes(bytes: u64) -> String {
    format!("{} GB", decimal(bytes as f32 / (1024.0 * 1024.0 * 1024.0), 1))
}
