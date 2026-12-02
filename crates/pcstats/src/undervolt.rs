//! The undervolt card: the fields the user edits and the buttons that apply
//! them. The card only reports what the user asked for; the actual SMU writes
//! happen in [`crate::main`] so this module stays free of side effects.

use std::time::Instant;

use eframe::egui::{self, RichText, Stroke, Vec2};

use crate::theme;
use crate::widgets;

/// The clock and voltage the user is editing.
#[derive(Debug)]
pub struct UndervoltUi {
    /// Requested core clock in MHz.
    pub clock_mhz: u32,
    /// Requested core voltage in millivolts.
    pub millivolts: u32,
    /// The pair currently in force, when static mode is on.
    pub applied: Option<(u32, u32)>,
    /// When the automatic revert fires, if the user has not confirmed.
    pub revert_at: Option<Instant>,
    /// Last message and whether it reports success.
    pub message: Option<(String, bool)>,
}

impl Default for UndervoltUi {
    /// Starts on the profile this machine was validated with.
    fn default() -> Self {
        Self {
            clock_mhz: 4200,
            millivolts: 1175,
            applied: None,
            revert_at: None,
            message: None,
        }
    }
}

/// What the user asked for in the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndervoltAction {
    /// Turn static mode on with these values.
    Apply {
        /// Core clock in MHz.
        clock_mhz: u32,
        /// Core voltage in millivolts.
        millivolts: u32,
    },
    /// Cancel the pending automatic revert and keep the current values.
    Keep,
    /// Turn static mode off.
    Reset,
}

/// Quick profiles offered as chips: `(clock MHz, millivolts)`.
const PRESETS: [(u32, u32); 3] = [(4200, 1175), (4000, 1075), (3800, 1000)];

/// `1175` becomes `1,175`.
pub fn volts(millivolts: u32) -> String {
    decimal(millivolts as f32 / 1000.0, 3)
}

fn decimal(value: f32, places: usize) -> String {
    format!("{value:.places$}").replace('.', ",")
}

/// Draws the card. `live` is the current `(MHz, V)` the CPU reports, so the
/// effect of an apply is visible right next to the request.
pub fn card(
    ui: &mut egui::Ui,
    state: &mut UndervoltUi,
    available: bool,
    live: Option<(f32, f32)>,
) -> Option<UndervoltAction> {
    let mut action = None;
    let right = state
        .revert_at
        .map(|_deadline| ("revertendo", theme::CPU));

    widgets::section(ui, "UNDERVOLT", theme::TUNE, right, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("CLOCK ATUAL").size(11.0).color(theme::FAINT));
                let (clock, voltage) = match (state.applied, live) {
                    (Some((clock, _)), _) => (
                        format!("{clock}"),
                        state
                            .applied
                            .map(|(_, millivolts)| volts(millivolts))
                            .unwrap_or_default(),
                    ),
                    (None, Some((clock, voltage))) => (
                        format!("{clock:.0}"),
                        decimal(voltage, 3),
                    ),
                    (None, None) => ("--".to_owned(), "--".to_owned()),
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new(clock).size(30.0).strong().color(
                        if state.applied.is_some() {
                            theme::TUNE
                        } else {
                            theme::MUTED
                        },
                    ));
                    ui.label(RichText::new("MHz").size(12.0).color(theme::MUTED));
                    ui.label(RichText::new(voltage).size(20.0).color(theme::MUTED));
                    ui.label(RichText::new("V").size(12.0).color(theme::MUTED));
                });
                let caption = if state.applied.is_some() {
                    "modo estático ligado"
                } else {
                    "modo dinâmico da BIOS"
                };
                ui.label(RichText::new(caption).size(11.0).color(theme::FAINT));
            });
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        ui.add_enabled_ui(available, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Clock").size(12.5).color(theme::MUTED));
                ui.add(
                    egui::DragValue::new(&mut state.clock_mhz)
                        .range(400..=8000)
                        .speed(25.0)
                        .suffix(" MHz"),
                );
                ui.add_space(12.0);
                ui.label(RichText::new("Tensão").size(12.5).color(theme::MUTED));
                ui.add(
                    egui::DragValue::new(&mut state.millivolts)
                        .range(512..=1450)
                        .speed(6.25)
                        .suffix(" mV"),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("= {} V por núcleo", volts(state.millivolts)))
                        .size(12.0)
                        .color(theme::TEXT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (clock, millivolts) in PRESETS {
                        let selected = state.clock_mhz == clock && state.millivolts == millivolts;
                        let text = RichText::new(format!("{clock} / {}", volts(millivolts)))
                            .size(11.5)
                            .color(if selected { theme::TEXT } else { theme::MUTED });
                        let mut button = egui::Button::new(text)
                            .small()
                            .corner_radius(egui::CornerRadius::same(u8::MAX));
                        if selected {
                            button = button
                                .fill(theme::TUNE.gamma_multiply(0.25))
                                .stroke(Stroke::new(1.0_f32, theme::TUNE.gamma_multiply(0.6)));
                        }
                        if ui.add(button).clicked() {
                            state.clock_mhz = clock;
                            state.millivolts = millivolts;
                        }
                    }
                });
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let apply = egui::Button::new(
                    RichText::new("Aplicar").size(13.0).color(theme::BACKGROUND).strong(),
                )
                .fill(theme::TUNE)
                .min_size(Vec2::new(120.0, 30.0))
                .corner_radius(egui::CornerRadius::same(8));
                if ui.add(apply).clicked() {
                    action = Some(UndervoltAction::Apply {
                        clock_mhz: state.clock_mhz,
                        millivolts: state.millivolts,
                    });
                }

                let can_keep = state.revert_at.is_some();
                let keep = egui::Button::new("Manter")
                    .min_size(Vec2::new(100.0, 30.0))
                    .corner_radius(egui::CornerRadius::same(8));
                if ui.add_enabled(can_keep, keep).clicked() {
                    action = Some(UndervoltAction::Keep);
                }

                let can_reset = state.applied.is_some() || state.revert_at.is_some();
                let reset = egui::Button::new("Restaurar")
                    .min_size(Vec2::new(100.0, 30.0))
                    .corner_radius(egui::CornerRadius::same(8));
                if ui.add_enabled(can_reset, reset).clicked() {
                    action = Some(UndervoltAction::Reset);
                }

                if let Some(deadline) = state.revert_at {
                    let seconds = deadline.saturating_duration_since(Instant::now()).as_secs();
                    ui.label(
                        RichText::new(format!("volta ao normal em {seconds} s"))
                            .size(12.0)
                            .color(theme::CPU),
                    );
                }
            });

            if let Some((text, success)) = &state.message {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(text)
                        .size(12.0)
                        .color(if *success { theme::GPU } else { theme::CPU }),
                );
            }

            if !available {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Precisa de administrador para controlar o clock e a tensão.")
                        .size(11.5)
                        .color(theme::FAINT),
                );
            }
        });
    });

    action
}
