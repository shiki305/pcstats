//! The GPU power-limit card and the driver calls behind it.
//!
//! Like the undervolt card, the drawing part only reports what the user asked
//! for; the NVML write happens in [`crate::main`], and the automatic revert
//! only ever puts the factory limit back.

use std::time::Instant;

use eframe::egui::{self, RichText, Vec2};
use sensor_nvml::GpuSensors;

use crate::theme;
use crate::widgets;

/// The limit the user is editing.
#[derive(Debug)]
pub struct PowerUi {
    /// Requested limit, in whole watts.
    pub watts: u32,
    /// The limit this app put in force, when it overrides the factory one.
    pub applied: Option<u32>,
    /// When the automatic revert fires, if the user has not confirmed.
    pub revert_at: Option<Instant>,
    /// Last message and whether it reports success.
    pub message: Option<(String, bool)>,
}

impl Default for PowerUi {
    fn default() -> Self {
        Self {
            watts: 70,
            applied: None,
            revert_at: None,
            message: None,
        }
    }
}

/// What the user asked for in the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    /// Hold the board at this many watts.
    Apply {
        /// Power ceiling in watts.
        watts: u32,
    },
    /// Cancel the pending automatic revert and keep the limit.
    Keep,
    /// Put the factory limit back.
    Reset,
}

/// A second NVML handle, for the writes.
///
/// The sampler thread owns its own handle; NVML is happy with both, and this
/// one lives on the UI thread so a click reaches the driver immediately.
pub struct GpuPower {
    device: Option<GpuSensors>,
    default_watts: Option<u32>,
}

impl GpuPower {
    /// Bind to the first NVIDIA GPU, remembering the limit it ships with.
    pub fn open() -> Self {
        let device = GpuSensors::open(0).ok();
        let default_watts = device
            .as_ref()
            .and_then(|device| device.power_limit_default().ok())
            .map(|milliwatts| milliwatts / 1000);
        Self {
            device,
            default_watts,
        }
    }

    /// Whether a card answered at all.
    pub fn available(&self) -> bool {
        self.device.is_some()
    }

    /// The limit the card falls back to on its own, in watts.
    pub fn default_watts(&self) -> Option<u32> {
        self.default_watts
    }

    /// Ask the driver for a new ceiling.
    pub fn set_watts(&self, watts: u32) -> Result<(), String> {
        let Some(device) = self.device.as_ref() else {
            return Err("GPU NVIDIA indisponível.".to_owned());
        };
        device
            .set_power_limit(watts.saturating_mul(1000))
            .map_err(|error| format!("o driver recusou: {error}"))
    }

    /// Put the factory ceiling back.
    pub fn restore(&self) -> Result<(), String> {
        match self.default_watts {
            Some(watts) => self.set_watts(watts),
            None => Err("o driver não informou o limite de fábrica.".to_owned()),
        }
    }
}

/// Draws the card. `range` is what the driver accepts, in watts, and
/// `enforced_w` is the ceiling in force right now, so the effect of an apply is
/// visible next to the request.
pub fn card(
    ui: &mut egui::Ui,
    state: &mut PowerUi,
    range: Option<(f32, f32)>,
    enforced_w: Option<f32>,
    available: bool,
) -> Option<PowerAction> {
    let mut action = None;
    let right = state.revert_at.map(|_| ("revertendo", theme::CPU));

    widgets::section(ui, "LIMITE DE POTÊNCIA", theme::GPU, right, |ui| {
        ui.label(RichText::new("TETO ATUAL").size(11.0).color(theme::FAINT));
        let shown = enforced_w.map(|watts| watts.round() as u32);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                RichText::new(match shown {
                    Some(watts) => format!("{watts}"),
                    None => "--".to_owned(),
                })
                .size(30.0)
                .strong()
                .color(if state.applied.is_some() {
                    theme::GPU
                } else {
                    theme::MUTED
                }),
            );
            ui.label(RichText::new("W").size(12.0).color(theme::MUTED));
        });
        let caption = match (state.applied, shown) {
            (Some(watts), _) => format!("você fixou em {watts} W"),
            (None, Some(_)) => "limite de fábrica do driver".to_owned(),
            (None, None) => "o driver não informou o limite".to_owned(),
        };
        ui.label(RichText::new(caption).size(11.0).color(theme::FAINT));

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        // A range with a single value means the driver will not move the
        // ceiling at all, which is common on low-power cards.
        let adjustable = range
            .map(|(min, max)| max - min >= 1.0)
            .unwrap_or(false);
        let bounds = range.map(|(min, max)| {
            let low = min.round().max(1.0) as u32;
            let high = max.round().max(1.0) as u32;
            (low.min(high), high)
        });

        ui.add_enabled_ui(available && adjustable, |ui| {
            if let Some((low, high)) = bounds {
                state.watts = state.watts.clamp(low, high);
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Teto").size(12.5).color(theme::MUTED));
                let mut drag = egui::DragValue::new(&mut state.watts).speed(1.0).suffix(" W");
                if let Some((low, high)) = bounds {
                    drag = drag.range(low..=high);
                }
                ui.add(drag);
                ui.add_space(12.0);
                if let Some((low, high)) = bounds {
                    ui.label(
                        RichText::new(format!("o driver aceita de {low} a {high} W"))
                            .size(11.5)
                            .color(theme::FAINT),
                    );
                }
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let apply = egui::Button::new(
                    RichText::new("Aplicar")
                        .size(13.0)
                        .color(theme::BACKGROUND)
                        .strong(),
                )
                .fill(theme::GPU)
                .min_size(Vec2::new(120.0, 30.0))
                .corner_radius(egui::CornerRadius::same(8));
                if ui.add(apply).clicked() {
                    action = Some(PowerAction::Apply { watts: state.watts });
                }

                let keep = egui::Button::new("Manter")
                    .min_size(Vec2::new(100.0, 30.0))
                    .corner_radius(egui::CornerRadius::same(8));
                if ui.add_enabled(state.revert_at.is_some(), keep).clicked() {
                    action = Some(PowerAction::Keep);
                }

                let can_reset = state.applied.is_some() || state.revert_at.is_some();
                let reset = egui::Button::new("Restaurar")
                    .min_size(Vec2::new(100.0, 30.0))
                    .corner_radius(egui::CornerRadius::same(8));
                if ui.add_enabled(can_reset, reset).clicked() {
                    action = Some(PowerAction::Reset);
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
        });

        if !available {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Nenhuma GPU NVIDIA respondeu ao driver.")
                    .size(11.5)
                    .color(theme::FAINT),
            );
        } else if !adjustable {
            ui.add_space(8.0);
            widgets::note(
                ui,
                "Este driver não deixa alterar o limite de potência da placa.",
            );
            ui.add_space(4.0);
            if let Some((_, default_watts)) = bounds {
                ui.label(
                    RichText::new(format!("Limite de fábrica: {default_watts} W"))
                        .size(11.5)
                        .color(theme::FAINT),
                );
            }
        } else {
            ui.add_space(8.0);
            widgets::note(ui, "O limite não sobrevive a um reinício. Use Restaurar para voltar agora.");
        }
    });

    action
}
