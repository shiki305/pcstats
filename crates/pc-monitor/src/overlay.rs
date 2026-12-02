//! The overlay strip: a thin bar that floats above other windows.
//!
//! It is deliberately terse — a muted label and a monospaced value per sensor,
//! thin rules between groups — so it can sit over a game without covering it.
//!
//! The window is transparent apart from the strip. The strip is the drag handle
//! while unlocked; right-clicking it opens a menu that can lock the position or
//! bring the full window back.

use eframe::egui::{self, Align2, Color32, FontId, Sense, Stroke, Vec2};
use sensor_hub::Snapshot;

use crate::theme;

/// All text shares one size so the strip keeps a single baseline.
const FONT_SIZE: f32 = 13.0;
/// Space between a label and its value.
const LABEL_GAP: f32 = 6.0;
/// Space on each side of a separator.
const ITEM_GAP: f32 = 8.0;
/// Height of the value row.
const ROW_HEIGHT: f32 = 20.0;
/// Horizontal padding inside the strip.
const PAD_X: i8 = 12;
/// Vertical padding inside the strip.
const PAD_Y: i8 = 4;
/// Height of the strip frame itself: the row plus both paddings. The window is
/// sized to this exact value so no unpainted band is left under the strip.
const STRIP_HEIGHT: f32 = ROW_HEIGHT + 2.0 * PAD_Y as f32;

/// What the user picked in the strip's context menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Right click on the strip: open the native Windows menu.
    OpenMenu,
    /// Flip between movable and fixed in place.
    ToggleLock,
    /// Leave the overlay and show the full window again.
    ShowWindow,
}

/// One label/value pair in the strip.
struct Item<'a> {
    label: &'a str,
    value: String,
    color: Color32,
}

/// Draw the strip.
///
/// Returns the window size it needs and, when the user asked for it, the action
/// picked from the menu. The width depends on the rendered text, so the caller
/// resizes the viewport to whatever comes back; the height is fixed, which
/// keeps the window exactly as tall as the strip.
pub fn bar(
    ctx: &egui::Context,
    snapshot: Option<&Snapshot>,
    locked: bool,
) -> (Vec2, Option<Action>) {
    let mut width = 240.0_f32;
    let mut action = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let strip = egui::Frame::default()
                .fill(Color32::from_rgba_unmultiplied(10, 12, 16, 232))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(PAD_X, PAD_Y))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = ITEM_GAP;
                    ui.horizontal(|ui| match snapshot {
                        Some(snapshot) => row(ui, snapshot),
                        None => cell(ui, "", "aguardando", theme::MUTED),
                    });
                });
            width = strip.response.rect.width();

            // The strip takes clicks (for the menu) and drags (for moving the
            // window); locking only stops the drag from moving it.
            let strip = ui.interact(
                ui.max_rect(),
                egui::Id::new("overlay-strip"),
                Sense::click_and_drag(),
            );
            if !locked && strip.dragged() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if strip.secondary_clicked() {
                action = Some(Action::OpenMenu);
            }
        });

    (Vec2::new(width, STRIP_HEIGHT), action)
}

fn row(ui: &mut egui::Ui, snapshot: &Snapshot) {
    let (gpu_usage, gpu_temperature) = match &snapshot.gpu {
        Some(gpu) => (
            gpu.usage_percent.map(|value| value as f32),
            gpu.temperature_c.map(|value| value as f32),
        ),
        None => (None, None),
    };
    let ram_usage = snapshot.ram.map(|ram| ram.used_percent());

    let items = [
        Item {
            label: "CPU:",
            value: percent(snapshot.cpu.usage_percent),
            color: theme::GPU,
        },
        Item {
            label: "",
            value: temperature(snapshot.cpu.temperature_c),
            color: theme::temperature_opt(snapshot.cpu.temperature_c),
        },
        Item {
            label: "GPU:",
            value: percent(gpu_usage),
            color: theme::GPU,
        },
        Item {
            label: "",
            value: temperature(gpu_temperature),
            color: theme::temperature_opt(gpu_temperature),
        },
        Item {
            label: "RAM:",
            value: percent(ram_usage),
            color: theme::RAM,
        },
    ];

    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            separator(ui);
        }
        cell(ui, item.label, &item.value, item.color);
    }
}

/// Draw a label and a right-aligned value, sized to their text.
fn cell(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    let value_width = measure(ui, value);
    let label_width = if label.is_empty() {
        0.0
    } else {
        measure(ui, label) + LABEL_GAP
    };

    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(label_width + value_width, ROW_HEIGHT),
        Sense::hover(),
    );
    let painter = ui.painter();
    if !label.is_empty() {
        painter.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::monospace(FONT_SIZE),
            theme::MUTED,
        );
    }
    painter.text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        value,
        FontId::monospace(FONT_SIZE),
        color,
    );
}

fn separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, ROW_HEIGHT), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0_f32, Color32::from_gray(58)),
    );
}

/// Width of `text` in the strip's font.
fn measure(ui: &egui::Ui, text: &str) -> f32 {
    ui.fonts(|fonts| {
        fonts
            .layout_no_wrap(
                text.to_owned(),
                FontId::monospace(FONT_SIZE),
                Color32::WHITE,
            )
            .size()
            .x
    })
}

fn temperature(value: Option<f32>) -> String {
    match value {
        Some(value) => format!("{value:.0}°C"),
        None => "--".to_owned(),
    }
}

fn percent(value: Option<f32>) -> String {
    match value {
        Some(value) => format!("{value:.1}%"),
        None => "--".to_owned(),
    }
}