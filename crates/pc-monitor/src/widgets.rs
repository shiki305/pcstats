//! The pieces every page is built from: cards, KPI tiles, bars, key/value rows
//! and the two kinds of graph (a small sparkline inside a tile and a full plot
//! on the history page).

use eframe::egui::{self, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, Vec2};

use crate::theme;

/// A padded card with the standard border and rounding.
pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    // Width is measured outside the frame and the margins are subtracted here.
    // `available_width()` inside the closure already reflects the parent, so
    // using it for the min/max bound made every card a margin too wide and
    // pushed right-aligned text past the window edge.
    const MARGIN: f32 = 14.0;
    // The clip rect is what is actually on screen; `available_width()` can be
    // wider when a child layout has grown its parent, and a card built on that
    // wider value pushes its right-hand text out of the window.
    let outer = ui.available_width().min(ui.clip_rect().width());
    egui::Frame::default()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(MARGIN as i8))
        .show(ui, |ui| {
            let inner = (outer - 2.0 * MARGIN).max(60.0);
            ui.set_min_width(inner);
            ui.set_max_width(inner);
            add(ui);
        });
}

/// A card with a heading row: accent square, title, optional right-hand value.
pub fn section(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    right: Option<(&str, Color32)>,
    add: impl FnOnce(&mut egui::Ui),
) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 14.0), Sense::hover());
            ui.painter().rect_filled(rect, 1.5, accent);
            ui.add_space(2.0);
            ui.label(RichText::new(title).size(12.0).color(theme::MUTED));
            if let Some((text, color)) = right {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(text).size(12.0).color(color));
                });
            }
        });
        ui.add_space(10.0);
        add(ui);
    });
}

/// One headline number with its label, unit and optional bar or sparkline.
pub struct Tile<'a> {
    /// Small caption above the number.
    pub label: &'a str,
    /// The number itself, already formatted.
    pub value: String,
    /// Unit shown next to the number.
    pub unit: &'a str,
    /// Colour of the number, usually the temperature or load colour.
    pub color: Color32,
    /// 0..1 fill of the bar underneath, when the reading has a range.
    pub fraction: Option<f32>,
    /// Recent values drawn as a sparkline behind the bar.
    pub spark: Option<&'a [f32]>,
}

/// Narrowest a tile may get before the row wraps.
const MIN_TILE: f32 = 168.0;

/// Draws the tiles in rows, wrapping when they no longer fit side by side.
pub fn tiles(ui: &mut egui::Ui, tiles: &[Tile<'_>]) {
    if tiles.is_empty() {
        return;
    }
    let spacing = ui.spacing().item_spacing.x;
    // `available_width` can be wider than what is actually on screen: a child
    // layout that grew its parent leaves the parent's rect larger than the
    // window. The clip rect is what the user really sees, so take the smaller.
    let available = ui.available_width().min(ui.clip_rect().width());
    // Never pick a column count that squeezes a tile below `MIN_TILE`, and derive
    // the width from that same space, so a row is never wider than its share.
    let mut columns = (((available + spacing) / (MIN_TILE + spacing)).floor() as usize)
        .clamp(1, tiles.len());
    let mut width;
    loop {
        width = (available - spacing * (columns - 1) as f32) / columns as f32;
        if columns == 1 || width >= MIN_TILE {
            break;
        }
        columns -= 1;
    }
    let width = width.max(80.0);

    for row in tiles.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            for tile in row {
                tile_widget(ui, tile, width);
            }
        });
        ui.add_space(spacing);
    }
}

/// Height of one tile: dial row plus the sparkline strip.
const TILE_HEIGHT: f32 = 78.0;

fn tile_widget(ui: &mut egui::Ui, tile: &Tile<'_>, width: f32) {
    // Painted into a rect of exactly this size. An egui layout lets a tile grow
    // past its share, and everything drawn after it — the next tile included —
    // then lands outside the window instead of wrapping.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(12), theme::CARD);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(12),
        Stroke::new(1.0_f32, theme::BORDER),
        egui::StrokeKind::Inside,
    );

    const MARGIN: f32 = 12.0;
    const DIAL: f32 = 38.0;
    let inner = rect.shrink(MARGIN);
    if inner.width() < 24.0 {
        return;
    }
    let has_spark = matches!(tile.spark, Some(values) if values.len() > 1);
    let text_top = if has_spark { 2.0 } else { 10.0 };

    let mut text_x = inner.left();
    if let Some(fraction) = tile.fraction {
        let dial = egui::Rect::from_center_size(
            egui::pos2(inner.left() + DIAL * 0.5, inner.center().y),
            Vec2::splat(DIAL),
        );
        gauge_in(painter, dial, fraction, tile.color);
        text_x = dial.right() + 8.0;
    }

    let text_width = (inner.right() - text_x).max(10.0);
    let label = fit(
        painter,
        tile.label,
        FontId::proportional(11.0),
        text_width,
    );
    painter.galley(
        egui::pos2(text_x, inner.top() + text_top),
        label,
        theme::FAINT,
    );

    let value = painter.layout_no_wrap(
        tile.value.clone(),
        FontId::proportional(23.0),
        tile.color,
    );
    let value_pos = egui::pos2(text_x, inner.top() + text_top + 18.0);
    let value_size = value.size();
    painter.galley(value_pos, value, tile.color);
    if !tile.unit.is_empty() {
        let unit = painter.layout_no_wrap(
            tile.unit.to_owned(),
            FontId::proportional(11.0),
            theme::MUTED,
        );
        let unit_x = text_x + value_size.x + 4.0;
        if unit_x + unit.size().x <= inner.right() {
            let unit_y = value_pos.y + value_size.y - unit.size().y;
            painter.galley(egui::pos2(unit_x, unit_y), unit, theme::MUTED);
        }
    }

    if let Some(values) = tile.spark {
        if values.len() > 1 {
            let spark = egui::Rect::from_min_size(
                egui::pos2(inner.left(), inner.bottom() - 16.0),
                Vec2::new(inner.width(), 16.0),
            );
            spark_in(painter, spark, values, tile.color);
        }
    }
}

/// Lays out `text`, dropping characters until the galley fits `width`.
fn fit(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut text = text.to_owned();
    loop {
        let galley = painter.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
        if galley.size().x <= width || text.chars().count() <= 3 {
            return galley;
        }
        text.pop();
        text.pop();
        text.push('…');
    }
}

/// A 270° dial: a faint track with the reading drawn over it, like the gauges
/// the Ryzen Master dashboard uses.
fn gauge_in(painter: &egui::Painter, rect: egui::Rect, fraction: f32, color: Color32) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.5 - 2.0;
    if radius <= 0.0 {
        return;
    }
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    const STEPS: usize = 48;
    let point = |step: usize| {
        let angle = start + sweep * step as f32 / STEPS as f32;
        center + Vec2::new(angle.cos(), angle.sin()) * radius
    };
    let track: Vec<egui::Pos2> = (0..=STEPS).map(point).collect();
    painter.add(egui::Shape::line(track, Stroke::new(3.0_f32, theme::TRACK)));

    let filled = fraction.clamp(0.0, 1.0);
    if filled > 0.0 {
        let last = (STEPS as f32 * filled).round() as usize;
        if last > 0 {
            let arc: Vec<egui::Pos2> = (0..=last).map(point).collect();
            painter.add(egui::Shape::line(arc, Stroke::new(3.0_f32, color)));
        }
    }
}

/// A rounded track with a coloured fill, optional centred caption.
pub fn bar(ui: &mut egui::Ui, fraction: f32, color: Color32, caption: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(3), theme::TRACK);
    let fill = width * fraction.clamp(0.0, 1.0);
    if fill > 0.5 {
        let filled = egui::Rect::from_min_size(rect.min, Vec2::new(fill, rect.height()));
        ui.painter()
            .rect_filled(filled, egui::CornerRadius::same(3), color);
    }
    if !caption.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(caption).size(11.0).color(theme::MUTED));
    }
}

/// A label on the left and a monospaced value on the right.
///
/// Both are painted into one full-width row: a right-aligned egui layout grows
/// its parent when the text does not fit, and everything after it (the value
/// included) then lands outside the window.
pub fn kv(ui: &mut egui::Ui, label: &str, value: Option<String>, color: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        theme::MUTED,
    );
    let text = value.unwrap_or_else(|| "--".to_owned());
    let color = if text == "--" { theme::FAINT } else { color };
    painter.text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        text,
        FontId::monospace(13.0),
        color,
    );
}

/// The sparkline drawn into a rect the caller already owns.
fn spark_in(painter: &egui::Painter, rect: egui::Rect, values: &[f32], color: Color32) {
    if values.len() < 2 || rect.width() <= 0.0 {
        return;
    }
    // A sparkline is only a tile wide, so sampling keeps the cost flat while
    // the ring buffer grows to an hour of readings.
    const MOST_POINTS: usize = 160;
    let stride = values.len().div_ceil(MOST_POINTS).max(1);
    let sampled: Vec<f32> = values.iter().copied().step_by(stride).collect();
    if sampled.len() < 2 {
        return;
    }
    let minimum = sampled.iter().copied().fold(f32::INFINITY, f32::min);
    let maximum = sampled.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (maximum - minimum).max(1.0);
    let step = rect.width() / (sampled.len() - 1) as f32;
    let points: Vec<egui::Pos2> = sampled
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let x = rect.left() + step * index as f32;
            let y = rect.bottom() - (value - minimum) / span * (rect.height() - 2.0) - 1.0;
            egui::pos2(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));
}

/// One series in a [`chart`].
pub struct Line<'a> {
    /// Shown in the legend above the plot.
    pub name: &'a str,
    /// Colour of the series, and of its legend dot.
    pub color: Color32,
    /// Oldest to newest.
    pub values: &'a [f32],
}

/// A large plot with a hand-drawn legend and no interaction chrome.
pub fn chart(ui: &mut egui::Ui, id: &str, height: f32, lines: &[Line<'_>], suffix: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for line in lines {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), line.color);
            ui.label(RichText::new(line.name).size(11.0).color(theme::MUTED));
        }
    });
    ui.add_space(6.0);

    let plot = egui_plot::Plot::new(id)
        .height(height)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .show_grid(true)
        .show_axes([true, true])
        .y_axis_min_width(34.0);

    plot.show(ui, |plot_ui| {
        let length = lines.iter().map(|line| line.values.len()).max().unwrap_or(0);
        for line in lines {
            if line.values.len() < 2 {
                continue;
            }
            let offset = length - line.values.len();
            let points: Vec<[f64; 2]> = line
                .values
                .iter()
                .enumerate()
                .map(|(index, value)| [(offset + index) as f64, f64::from(*value)])
                .collect();
            plot_ui.line(
                egui_plot::Line::new(line.name, egui_plot::PlotPoints::from(points))
                    .color(line.color)
                    .width(1.6_f32),
            );
        }
    });

    if !suffix.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(suffix).size(10.5).color(theme::FAINT));
    }
}

/// A hint or error line under the cards.
pub fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(11.5)
            .color(Color32::from_rgb(0xc9, 0xa9, 0x5f)),
    );
}

/// A small coloured pill, used for the header status.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::default()
        .fill(color.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.5)))
        .corner_radius(egui::CornerRadius::same(u8::MAX))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(color));
        });
}

/// A page title with its accent. Kept for pages that want a heading of their
/// own; the window header already carries the main one.
#[allow(dead_code)]
pub fn page_title(ui: &mut egui::Ui, title: &str, subtitle: &str, accent: Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 26.0), Sense::hover());
        ui.painter().rect_filled(rect, 1.5, accent);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(17.0).strong().color(theme::TEXT));
            ui.label(RichText::new(subtitle).size(11.5).color(theme::MUTED));
        });
    });
    ui.add_space(4.0);
}

/// Monospaced numeric text, so columns of numbers line up.
#[allow(dead_code)]
pub fn number(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    ui.label(RichText::new(text).size(size).color(color).font(FontId::monospace(size)));
}
