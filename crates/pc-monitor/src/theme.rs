//! Colours, typography and the theme installation.
//!
//! The window is dark and calm so the numbers carry the colour. Each section
//! owns an accent (CPU red, GPU green, memory blue) and temperature overrides
//! it: the hotter the reading, the more alarming the colour, sliding from green
//! through amber and orange to red instead of snapping between four steps.

use eframe::egui::{self, Color32};

/// Window background.
pub const BACKGROUND: Color32 = Color32::from_rgb(0x0e, 0x10, 0x14);
/// Sidebar and header, a step lighter than the background.
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x17, 0x1d);
/// Cards inside a page.
pub const CARD: Color32 = Color32::from_rgb(0x19, 0x1d, 0x24);
/// Hovered card or list row.
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x21, 0x26, 0x2f);
/// Hairline around cards and dividers.
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x2c, 0x35);
/// Bar and plot backgrounds.
pub const TRACK: Color32 = Color32::from_rgb(0x22, 0x28, 0x31);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xed, 0xf3);
/// Secondary text: labels, units.
pub const MUTED: Color32 = Color32::from_rgb(0x9a, 0xa2, 0xb0);
/// Tertiary text: hints, placeholders, missing readings.
pub const FAINT: Color32 = Color32::from_rgb(0x64, 0x6c, 0x7a);
/// Outline of a control under the pointer, a step above [`BORDER`].
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x3b, 0x44, 0x52);

/// CPU accent (AMD red).
pub const CPU: Color32 = Color32::from_rgb(0xf5, 0x7c, 0x1f);
/// GPU accent.
pub const GPU: Color32 = Color32::from_rgb(0x5f, 0xd0, 0x8a);
/// Memory accent.
pub const RAM: Color32 = Color32::from_rgb(0x62, 0xa8, 0xf0);
/// Undervolt accent.
pub const TUNE: Color32 = Color32::from_rgb(0xb6, 0x8c, 0xf0);

/// The accent the plain controls use, taken from the processor.
pub const ACCENT: Color32 = CPU;

/// How much of the accent sits inside a resting row: enough to tell the pages
/// apart, low enough that the labels stay the loudest thing on screen.
pub const TINT_REST: f32 = 0.05;
/// Accent inside a row under the pointer.
pub const TINT_HOVER: f32 = 0.10;
/// Accent inside the selected row.
pub const TINT_ON: f32 = 0.17;
/// Accent in the outline of a hovered row.
pub const EDGE_HOVER: f32 = 0.25;
/// Accent in the outline of the selected row.
pub const EDGE_ON: f32 = 0.45;

/// Corner radius shared by every button, row and field.
pub const RADIUS: u8 = 8;

/// `accent` mixed into [`PANEL`], the fill a row or button wears.
pub fn tinted(accent: Color32, strength: f32) -> Color32 {
    blend(PANEL, accent, strength)
}

/// Temperature at the top of the comfort band.
const TEMP_OK: f32 = 55.0;
/// Temperature where the reading turns amber.
const TEMP_WARM: f32 = 70.0;
/// Temperature where the reading turns orange.
const TEMP_HOT: f32 = 82.0;
/// Temperature where the reading turns red and stays there.
const TEMP_CRITICAL: f32 = 92.0;

/// Mixes two colours; `t` is clamped to 0..1.
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
    )
}

/// Colour for a temperature, sliding from green to red as it rises.
pub fn temperature(celsius: f32) -> Color32 {
    const OK: Color32 = Color32::from_rgb(0x4a, 0xd6, 0x9a);
    const WARM: Color32 = Color32::from_rgb(0xf2, 0xc0, 0x4d);
    const HOT: Color32 = Color32::from_rgb(0xf2, 0x8f, 0x4b);
    const CRITICAL: Color32 = Color32::from_rgb(0xe0, 0x45, 0x40);

    if celsius < TEMP_OK {
        OK
    } else if celsius < TEMP_WARM {
        blend(OK, WARM, (celsius - TEMP_OK) / (TEMP_WARM - TEMP_OK))
    } else if celsius < TEMP_HOT {
        blend(WARM, HOT, (celsius - TEMP_WARM) / (TEMP_HOT - TEMP_WARM))
    } else if celsius < TEMP_CRITICAL {
        blend(HOT, CRITICAL, (celsius - TEMP_HOT) / (TEMP_CRITICAL - TEMP_HOT))
    } else {
        CRITICAL
    }
}

/// [`temperature`] for an optional reading; missing values stay quiet.
pub fn temperature_opt(celsius: Option<f32>) -> Color32 {
    celsius.map_or(FAINT, temperature)
}

/// Colour for a load or duty percentage.
pub fn load(percent: f32) -> Color32 {
    const LOW: Color32 = Color32::from_rgb(0x6f, 0xb2, 0xf2);
    if percent < 70.0 {
        blend(LOW, Color32::from_rgb(0xf2, 0xc0, 0x4d), percent / 70.0 * 0.6)
    } else if percent < 90.0 {
        blend(
            Color32::from_rgb(0xf2, 0xc0, 0x4d),
            Color32::from_rgb(0xf2, 0x8f, 0x4b),
            (percent - 70.0) / 20.0,
        )
    } else {
        Color32::from_rgb(0xe0, 0x45, 0x40)
    }
}

/// Colour for a power draw against its limit.
pub fn power(watts: Option<f32>, limit: Option<f32>) -> Color32 {
    match (watts, limit) {
        (Some(watts), Some(limit)) if limit > 0.0 => load(watts / limit * 100.0),
        _ => MUTED,
    }
}

/// Installs the window styling: dark visuals, the palette above and the type
/// scale every page uses.
pub fn install(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = TRACK;
    visuals.faint_bg_color = CARD_HOVER;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = CARD;
    visuals.widgets.inactive.weak_bg_fill = CARD;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.bg_fill = blend(CARD_HOVER, ACCENT, 0.18);
    visuals.widgets.active.weak_bg_fill = blend(CARD_HOVER, ACCENT, 0.18);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    // An open popup button keeps the resting look, so a menu does not look
    // pressed while it is only open.
    visuals.widgets.open = visuals.widgets.inactive;

    // Every control shares one corner radius and one hairline, so the window
    // reads as a single set of parts.
    let radius = egui::CornerRadius::same(RADIUS);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.corner_radius = radius;

    visuals.selection.bg_fill = blend(BACKGROUND, ACCENT, 0.35);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.hyperlink_color = RAM;
    visuals.override_text_color = Some(TEXT);
    visuals.window_corner_radius = egui::CornerRadius::same(10);
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.slider_width = 140.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;

    use egui::{FontFamily::Monospace, FontFamily::Proportional, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Heading, FontId::new(17.0, Proportional)),
        (TextStyle::Body, FontId::new(13.5, Proportional)),
        (TextStyle::Button, FontId::new(13.0, Proportional)),
        (TextStyle::Small, FontId::new(11.0, Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, Monospace)),
    ]
    .into();

    ctx.set_style(style);
}
