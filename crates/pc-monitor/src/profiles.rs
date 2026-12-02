//! Saved combinations of clock, voltage and GPU power ceiling.
//!
//! A profile is only a note on disk until the user applies it. Applying runs
//! the same calls as the two cards behind it, so the automatic revert and the
//! "nothing writes on its own" rule are unchanged.

use std::path::PathBuf;

use eframe::egui::{self, RichText, Vec2};

use crate::theme;
use crate::undervolt;
use crate::widgets;

/// One saved combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// What the user calls it.
    pub name: String,
    /// Core clock in MHz.
    pub clock_mhz: u32,
    /// Core voltage in millivolts.
    pub millivolts: u32,
    /// Power ceiling in watts, when the profile also touches the GPU.
    pub watts: Option<u32>,
}

impl Profile {
    /// `4200 MHz · 1,175 V · 65 W`, for the list.
    pub fn summary(&self) -> String {
        let mut text = format!(
            "{} MHz · {} V",
            self.clock_mhz,
            undervolt::volts(self.millivolts)
        );
        if let Some(watts) = self.watts {
            text.push_str(&format!(" · {watts} W"));
        }
        text
    }
}

/// What the card is editing and what it last said.
#[derive(Debug, Default)]
pub struct ProfilesUi {
    /// Saved profiles, loaded from disk at startup.
    pub items: Vec<Profile>,
    /// Name typed for the next save.
    pub name: String,
    /// Last message and whether it reports success.
    pub message: Option<(String, bool)>,
}

/// What the user asked for in the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileAction {
    /// Store the values the two cards are showing right now.
    Save,
    /// Apply the profile at this index.
    Apply(usize),
    /// Drop the profile at this index.
    Delete(usize),
}

/// Where the profiles live: `%APPDATA%\pc-monitor\profiles.txt`.
fn store_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    let mut path = PathBuf::from(base);
    path.push("pc-monitor");
    path.push("profiles.txt");
    Some(path)
}

/// Reads the saved profiles. A missing or unreadable file reads as empty.
pub fn load() -> Vec<Profile> {
    let Some(path) = store_path() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines().filter_map(parse).collect()
}

/// One line: `name|clock MHz|millivolts|watts`, the last field optional.
fn parse(line: &str) -> Option<Profile> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut parts = line.split('|');
    let name = parts.next()?.trim().to_owned();
    let clock_mhz = parts.next()?.trim().parse().ok()?;
    let millivolts = parts.next()?.trim().parse().ok()?;
    let watts = parts.next().and_then(|watts| watts.trim().parse().ok());
    if name.is_empty() || clock_mhz == 0 || millivolts == 0 {
        return None;
    }
    Some(Profile {
        name,
        clock_mhz,
        millivolts,
        watts,
    })
}

/// Writes the list back. A failure leaves the list in memory alone.
pub fn save(items: &[Profile]) {
    let Some(path) = store_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut text = String::from("# nome|clock MHz|tensao mV|watts\n");
    for profile in items {
        let name = profile.name.replace('|', "-");
        text.push_str(&name);
        text.push('|');
        text.push_str(&profile.clock_mhz.to_string());
        text.push('|');
        text.push_str(&profile.millivolts.to_string());
        if let Some(watts) = profile.watts {
            text.push('|');
            text.push_str(&watts.to_string());
        }
        text.push('\n');
    }
    let _ = std::fs::write(path, text);
}

/// Stores `profile`, replacing the entry of the same name.
pub fn upsert(items: &mut Vec<Profile>, profile: Profile) {
    match items
        .iter()
        .position(|saved| saved.name.eq_ignore_ascii_case(&profile.name))
    {
        Some(index) => items[index] = profile,
        None => items.push(profile),
    }
}

/// Drops the profile at `index`, if there is one.
pub fn remove(items: &mut Vec<Profile>, index: usize) {
    if index < items.len() {
        items.remove(index);
    }
}

/// Draws the card. `current` is the clock and voltage the CPU card is holding,
/// and `current_watts` the ceiling the GPU card is holding, so *Salvar atual*
/// stores exactly what is on screen.
pub fn card(
    ui: &mut egui::Ui,
    state: &mut ProfilesUi,
    current: (u32, u32),
    current_watts: Option<u32>,
) -> Option<ProfileAction> {
    let mut action = None;
    let count = match state.items.len() {
        0 => "nenhum salvo".to_owned(),
        1 => "1 salvo".to_owned(),
        saved => format!("{saved} salvos"),
    };

    widgets::section(
        ui,
        "PERFIS",
        theme::TUNE,
        Some((count.as_str(), theme::MUTED)),
        |ui| {
        ui.label(
            RichText::new(format!(
                "Agora: {} MHz · {} V{}",
                current.0,
                undervolt::volts(current.1),
                match current_watts {
                    Some(watts) => format!(" · {watts} W"),
                    None => String::new(),
                }
            ))
            .size(11.5)
            .color(theme::MUTED),
        );

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Nome").size(12.5).color(theme::MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut state.name)
                    .hint_text("Equilibrado")
                    .desired_width(200.0),
            );
            let save = egui::Button::new(
                RichText::new("Salvar atual")
                    .size(13.0)
                    .color(theme::BACKGROUND)
                    .strong(),
            )
            .fill(theme::TUNE)
            .min_size(Vec2::new(130.0, 30.0))
            .corner_radius(egui::CornerRadius::same(8));
            if ui.add(save).clicked() {
                action = Some(ProfileAction::Save);
            }
        });

        if state.items.is_empty() {
            ui.add_space(8.0);
            widgets::note(
                ui,
                "Nenhum perfil ainda. Ajuste o clock e a tensão na aba Processador e o teto de potência na aba Placa de vídeo, depois salve aqui.",
            );
        } else {
            ui.add_space(10.0);
            for (index, profile) in state.items.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&profile.name).size(13.0).color(theme::TEXT),
                        );
                        ui.label(
                            RichText::new(profile.summary())
                                .size(11.5)
                                .color(theme::FAINT),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Apagar").clicked() {
                            action = Some(ProfileAction::Delete(index));
                        }
                        if ui.small_button("Aplicar").clicked() {
                            action = Some(ProfileAction::Apply(index));
                        }
                    });
                });
                ui.add_space(6.0);
            }
        }

        if let Some((text, success)) = &state.message {
            ui.add_space(6.0);
            ui.label(
                RichText::new(text)
                    .size(12.0)
                    .color(if *success { theme::GPU } else { theme::CPU }),
            );
        }
    });

    action
}
