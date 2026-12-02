//! Painting of Lucide icons onto an egui painter.
//!
//! The geometry lives in the `lucide` crate in its native 24 x 24 box; this
//! module only scales and strokes it, so a sidebar entry, a tile or a settings
//! row all draw the same vectors. No icon font is involved, and no glyph is
//! borrowed from a text font.

use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2};

pub use lucide::Icon;

/// Draw `icon` inside `rect`, stroked in `color`.
///
/// A non-square rectangle uses its smaller side, so the icon keeps Lucide's
/// proportions. Lucide's stroke weight is 2/24 of the box, which is what the
/// geometry is drawn for.
pub fn paint(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let size = rect.width().min(rect.height());
    if size <= 0.0 {
        return;
    }
    let scale = size / 24.0;
    let origin = rect.center() - Vec2::splat(size / 2.0);
    let place = |point: [f32; 2]| origin + Vec2::new(point[0], point[1]) * scale;
    let stroke = Stroke::new((2.0 * scale).max(1.0), color);

    for outline in lucide::outlines(icon) {
        match outline {
            lucide::Outline::Polyline(subpaths) => {
                for subpath in subpaths {
                    let points: Vec<Pos2> = subpath.into_iter().map(place).collect();
                    if points.len() >= 2 {
                        painter.add(Shape::line(points, stroke));
                    }
                }
            }
            lucide::Outline::Rect { x, y, w, h, r } => {
                let rect = Rect::from_min_max(
                    place([x, y]),
                    place([x + w, y + h]),
                );
                painter.rect_stroke(
                    rect,
                    egui::CornerRadius::same((r * scale).round().clamp(0.0, 255.0) as u8),
                    stroke,
                    StrokeKind::Inside,
                );
            }
            lucide::Outline::Circle { cx, cy, r } => {
                painter.circle_stroke(place([cx, cy]), r * scale, stroke);
            }
            lucide::Outline::Line { x1, y1, x2, y2 } => {
                painter.line_segment([place([x1, y1]), place([x2, y2])], stroke);
            }
        }
    }
}

/// A button holding only an icon, for rows that have no room for a label.
/// Hover text is the caller's job, since the glyph carries the meaning.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    accent: Color32,
    size: Vec2,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(crate::theme::RADIUS);
    let hot = (response.hovered() || response.is_pointer_button_down_on()) && enabled;
    let fill = if hot {
        crate::theme::tinted(accent, crate::theme::TINT_HOVER)
    } else {
        crate::theme::tinted(accent, crate::theme::TINT_REST)
    };
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(
            1.0_f32,
            if hot {
                crate::theme::blend(crate::theme::BORDER, accent, crate::theme::EDGE_HOVER)
            } else {
                crate::theme::BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );

    let glyph = (size.x.min(size.y) - 14.0).max(12.0);
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(glyph));
    let icon_color = if enabled { accent } else { crate::theme::FAINT };
    paint(painter, icon, icon_rect, icon_color);
    response
}
