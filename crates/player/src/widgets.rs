//! Small drawing helpers: icons painted as shapes (so they never depend on a font having the
//! right symbol), icon buttons, covers and text cut to a width.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Response, Role,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::covers::Cover;
use crate::theme::{CARD_RADIUS, Palette};

/// The icons of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Previous,
    Next,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    Muted,
    Queue,
    Back,
    Albums,
    Artists,
    Tracks,
    Settings,
    Rescan,
    Note,
    Folder,
    Up,
}

/// A point of `rect` given in fractions of its size.
fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

fn polygon(painter: &Painter, rect: Rect, points: &[(f32, f32)], color: Color32) {
    let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

fn polyline(painter: &Painter, rect: Rect, points: &[(f32, f32)], stroke: Stroke) {
    let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
    painter.add(Shape::line(points, stroke));
}

fn bar(painter: &Painter, rect: Rect, x: f32, y: f32, w: f32, h: f32, color: Color32) {
    let bar = Rect::from_min_max(at(rect, x, y), at(rect, x + w, y + h));
    painter.rect_filled(bar, CornerRadius::same(1), color);
}

/// Points of an arc around `(cx, cy)` (fractions of `rect`), angles in degrees.
fn arc(rect: Rect, cx: f32, cy: f32, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = 16;
    (0..=steps)
        .map(|step| {
            let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
            at(rect, cx + radius * angle.cos(), cy + radius * angle.sin())
        })
        .collect()
}

/// Paints `icon` inside `rect` in `color`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new((rect.width() * 0.09).clamp(1.2, 2.4), color);
    match icon {
        Icon::Play => polygon(
            painter,
            rect,
            &[(0.3, 0.18), (0.84, 0.5), (0.3, 0.82)],
            color,
        ),
        Icon::Pause => {
            bar(painter, rect, 0.26, 0.2, 0.17, 0.6, color);
            bar(painter, rect, 0.57, 0.2, 0.17, 0.6, color);
        }
        Icon::Previous => {
            bar(painter, rect, 0.2, 0.22, 0.1, 0.56, color);
            polygon(
                painter,
                rect,
                &[(0.8, 0.22), (0.8, 0.78), (0.34, 0.5)],
                color,
            );
        }
        Icon::Next => {
            bar(painter, rect, 0.7, 0.22, 0.1, 0.56, color);
            polygon(
                painter,
                rect,
                &[(0.2, 0.22), (0.66, 0.5), (0.2, 0.78)],
                color,
            );
        }
        Icon::Shuffle => {
            polyline(
                painter,
                rect,
                &[(0.14, 0.3), (0.34, 0.3), (0.62, 0.7), (0.78, 0.7)],
                stroke,
            );
            polyline(
                painter,
                rect,
                &[(0.14, 0.7), (0.34, 0.7), (0.62, 0.3), (0.78, 0.3)],
                stroke,
            );
            polygon(
                painter,
                rect,
                &[(0.76, 0.18), (0.9, 0.3), (0.76, 0.42)],
                color,
            );
            polygon(
                painter,
                rect,
                &[(0.76, 0.58), (0.9, 0.7), (0.76, 0.82)],
                color,
            );
        }
        Icon::Repeat | Icon::RepeatOne => {
            polyline(
                painter,
                rect,
                &[
                    (0.7, 0.3),
                    (0.82, 0.3),
                    (0.82, 0.7),
                    (0.18, 0.7),
                    (0.18, 0.3),
                    (0.5, 0.3),
                ],
                stroke,
            );
            polygon(
                painter,
                rect,
                &[(0.5, 0.17), (0.64, 0.3), (0.5, 0.43)],
                color,
            );
            if icon == Icon::RepeatOne {
                painter.text(
                    at(rect, 0.5, 0.52),
                    Align2::CENTER_CENTER,
                    "1",
                    FontId::proportional(rect.height() * 0.38),
                    color,
                );
            }
        }
        Icon::Volume | Icon::Muted => {
            polygon(
                painter,
                rect,
                &[
                    (0.12, 0.38),
                    (0.3, 0.38),
                    (0.5, 0.18),
                    (0.5, 0.82),
                    (0.3, 0.62),
                    (0.12, 0.62),
                ],
                color,
            );
            if icon == Icon::Volume {
                painter.add(Shape::line(arc(rect, 0.5, 0.5, 0.16, -45.0, 45.0), stroke));
                painter.add(Shape::line(arc(rect, 0.5, 0.5, 0.3, -50.0, 50.0), stroke));
            } else {
                polyline(painter, rect, &[(0.62, 0.36), (0.88, 0.64)], stroke);
                polyline(painter, rect, &[(0.62, 0.64), (0.88, 0.36)], stroke);
            }
        }
        Icon::Queue => {
            for y in [0.28, 0.5] {
                polyline(painter, rect, &[(0.14, y), (0.86, y)], stroke);
            }
            polyline(painter, rect, &[(0.14, 0.72), (0.5, 0.72)], stroke);
            polygon(
                painter,
                rect,
                &[(0.62, 0.6), (0.88, 0.75), (0.62, 0.9)],
                color,
            );
        }
        Icon::Back => polyline(
            painter,
            rect,
            &[(0.62, 0.2), (0.32, 0.5), (0.62, 0.8)],
            stroke,
        ),
        Icon::Up => polyline(
            painter,
            rect,
            &[(0.2, 0.62), (0.5, 0.32), (0.8, 0.62)],
            stroke,
        ),
        Icon::Albums => {
            for (x, y) in [(0.16, 0.16), (0.54, 0.16), (0.16, 0.54), (0.54, 0.54)] {
                let square = Rect::from_min_max(at(rect, x, y), at(rect, x + 0.3, y + 0.3));
                painter.rect_filled(square, CornerRadius::same(2), color);
            }
        }
        Icon::Artists => {
            painter.circle_filled(at(rect, 0.5, 0.34), rect.width() * 0.17, color);
            let shoulders = arc(rect, 0.5, 0.92, 0.32, 180.0, 360.0);
            painter.add(Shape::convex_polygon(shoulders, color, Stroke::NONE));
        }
        Icon::Tracks => {
            for y in [0.26, 0.5, 0.74] {
                painter.circle_filled(at(rect, 0.2, y), rect.width() * 0.06, color);
                polyline(painter, rect, &[(0.34, y), (0.86, y)], stroke);
            }
        }
        Icon::Settings => {
            for (y, knob) in [(0.26, 0.66), (0.5, 0.34), (0.74, 0.58)] {
                polyline(painter, rect, &[(0.14, y), (0.86, y)], stroke);
                painter.circle_filled(at(rect, knob, y), rect.width() * 0.09, color);
            }
        }
        Icon::Rescan => {
            painter.add(Shape::line(arc(rect, 0.5, 0.5, 0.3, -60.0, 230.0), stroke));
            polygon(
                painter,
                rect,
                &[(0.58, 0.1), (0.8, 0.22), (0.6, 0.38)],
                color,
            );
        }
        Icon::Note => {
            painter.circle_filled(at(rect, 0.38, 0.72), rect.width() * 0.13, color);
            polyline(
                painter,
                rect,
                &[(0.49, 0.72), (0.49, 0.18), (0.72, 0.3)],
                stroke,
            );
        }
        Icon::Folder => {
            let tab = Rect::from_min_max(at(rect, 0.12, 0.24), at(rect, 0.46, 0.4));
            let body = Rect::from_min_max(at(rect, 0.12, 0.32), at(rect, 0.88, 0.78));
            painter.rect_filled(tab, CornerRadius::same(2), color);
            painter.rect_filled(body, CornerRadius::same(2), color);
        }
    }
}

/// How an icon button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconLook {
    /// Icon only, a soft circle on hover.
    #[default]
    Plain,
    /// A filled accent circle (the play button).
    Accent,
    /// An accent-coloured icon with a dot under it (a mode that is on).
    On,
}

/// A round button showing `icon`, named `label` for screen readers and tests, with `label` as
/// its tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, size: f32, look: IconLook) -> Response {
    let palette = palette(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = response.hovered() && ui.is_enabled();
        let icon_colour = match look {
            IconLook::Accent => {
                let fill = if hovered {
                    palette.accent.gamma_multiply(1.12)
                } else {
                    palette.accent
                };
                painter.circle_filled(rect.center(), size / 2.0, fill);
                palette.on_accent
            }
            IconLook::On => palette.accent,
            IconLook::Plain if hovered => palette.text,
            IconLook::Plain => palette.weak_text,
        };
        if hovered && look != IconLook::Accent {
            painter.circle_filled(rect.center(), size / 2.0, palette.raised);
        }
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5));
        let icon_colour = if ui.is_enabled() {
            icon_colour
        } else {
            palette.faint_text
        };
        paint_icon(painter, icon_rect, icon, icon_colour);
        if look == IconLook::On {
            painter.circle_filled(
                pos2(rect.center().x, rect.bottom() - 2.0),
                2.0,
                palette.accent,
            );
        }
    }
    response.on_hover_text(label)
}

/// A filled button in the accent colour, for the main action of a page.
pub fn accent_button(ui: &mut Ui, text: &str) -> Response {
    let palette = palette(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(palette.on_accent).strong())
            .fill(palette.accent)
            .corner_radius(CornerRadius::same(19))
            .min_size(vec2(150.0, 38.0)),
    )
}

/// The palette of the theme in use.
pub fn palette(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode {
        Palette::DARK
    } else {
        Palette::LIGHT
    }
}

/// Lays out `text` on one line, cut with `…` to `max_width`.
pub fn one_line(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let text = crate::formats::visual_order(text).into_owned();
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    painter.layout_job(job)
}

/// Paints `text` on one line at `pos` (left top), cut to `max_width`. Returns its height.
pub fn paint_line(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> f32 {
    let galley = one_line(painter, text, font, color, max_width);
    let height = galley.size().y;
    painter.galley(pos, galley, color);
    height
}

/// Paints a cover in `rect`: the image when it is ready, otherwise a placeholder with a note.
pub fn paint_cover(ui: &Ui, rect: Rect, cover: Cover, radius: u8) {
    let palette = palette(ui);
    match cover {
        Cover::Ready(texture) => {
            egui::Image::from_texture(texture)
                .corner_radius(CornerRadius::same(radius))
                .paint_at(ui, rect);
        }
        Cover::Loading | Cover::Missing => {
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(radius), palette.placeholder);
            if cover == Cover::Missing {
                let icon = Rect::from_center_size(rect.center(), rect.size() * 0.36);
                paint_icon(painter, icon, Icon::Note, palette.faint_text);
            }
        }
    }
}

/// A clickable full-width row of the given height; the caller paints it. Named `label`.
pub fn row(ui: &mut Ui, height: f32, label: &str, selected: bool) -> (Rect, Response) {
    let palette = palette(ui);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            Some(palette.selected)
        } else if response.hovered() {
            Some(palette.raised)
        } else {
            None
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        }
    }
    (rect, response)
}

/// A thin rounded frame line around `rect`.
pub fn outline(painter: &Painter, rect: Rect, colour: Color32) {
    painter.rect_stroke(
        rect,
        CornerRadius::same(CARD_RADIUS),
        Stroke::new(1.0, colour),
        StrokeKind::Inside,
    );
}
