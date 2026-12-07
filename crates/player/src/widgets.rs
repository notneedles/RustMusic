//! Small drawing helpers: icons painted as shapes (so they never depend on a font having the
//! right symbol), icon buttons, covers and text cut to a width.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Response, Role,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::covers::Cover;
use crate::theme::{Palette, Weight, font};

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
    Flacora,
    Download,
    Folder,
    Up,
    /// A small arrow pointing down, on a button that opens a menu of choices.
    Down,
    /// A tick: the chosen item of a menu, a selected row.
    Check,
    Search,
    Home,
    /// A clock: what was added lately.
    Recent,
    /// Three dots: more actions.
    More,
    /// A small arrow pointing right, after a heading that opens a page.
    Chevron,
    /// A cross: remove.
    Close,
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
        Icon::Down => polyline(
            painter,
            rect,
            &[(0.2, 0.36), (0.5, 0.66), (0.8, 0.36)],
            stroke,
        ),
        Icon::Check => polyline(
            painter,
            rect,
            &[(0.18, 0.54), (0.41, 0.76), (0.82, 0.26)],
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
        Icon::Flacora => {
            // Three descending bars over a small note: Flacora's download workflow, not a
            // pasted-in logo, so it also works at the sidebar's small size.
            bar(painter, rect, 0.2, 0.17, 0.15, 0.5, color);
            bar(painter, rect, 0.43, 0.3, 0.15, 0.52, color);
            bar(painter, rect, 0.66, 0.43, 0.15, 0.4, color);
            polyline(
                painter,
                rect,
                &[(0.35, 0.7), (0.51, 0.87), (0.82, 0.16)],
                stroke,
            );
            polygon(
                painter,
                rect,
                &[(0.67, 0.15), (0.88, 0.15), (0.88, 0.36)],
                color,
            );
        }
        Icon::Download => {
            polyline(painter, rect, &[(0.5, 0.14), (0.5, 0.68)], stroke);
            polyline(
                painter,
                rect,
                &[(0.29, 0.46), (0.5, 0.69), (0.71, 0.46)],
                stroke,
            );
            polyline(painter, rect, &[(0.15, 0.84), (0.85, 0.84)], stroke);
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
        Icon::Search => {
            painter.circle_stroke(at(rect, 0.44, 0.44), rect.width() * 0.27, stroke);
            polyline(painter, rect, &[(0.64, 0.64), (0.86, 0.86)], stroke);
        }
        Icon::Folder => {
            let tab = Rect::from_min_max(at(rect, 0.12, 0.24), at(rect, 0.46, 0.4));
            let body = Rect::from_min_max(at(rect, 0.12, 0.32), at(rect, 0.88, 0.78));
            painter.rect_filled(tab, CornerRadius::same(2), color);
            painter.rect_filled(body, CornerRadius::same(2), color);
        }
        Icon::Home => {
            polygon(
                painter,
                rect,
                &[(0.5, 0.1), (0.92, 0.48), (0.08, 0.48)],
                color,
            );
            let body = Rect::from_min_max(at(rect, 0.2, 0.44), at(rect, 0.8, 0.88));
            painter.rect_filled(body, CornerRadius::same(2), color);
        }
        Icon::Recent => {
            painter.circle_stroke(at(rect, 0.5, 0.5), rect.width() * 0.38, stroke);
            polyline(
                painter,
                rect,
                &[(0.5, 0.27), (0.5, 0.52), (0.67, 0.62)],
                stroke,
            );
        }
        Icon::More => {
            for x in [0.2, 0.5, 0.8] {
                painter.circle_filled(at(rect, x, 0.5), rect.width() * 0.08, color);
            }
        }
        Icon::Chevron => polyline(
            painter,
            rect,
            &[(0.36, 0.18), (0.68, 0.5), (0.36, 0.82)],
            stroke,
        ),
        Icon::Close => {
            polyline(painter, rect, &[(0.24, 0.24), (0.76, 0.76)], stroke);
            polyline(painter, rect, &[(0.76, 0.24), (0.24, 0.76)], stroke);
        }
    }
}

/// How an icon button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconLook {
    /// A grey glyph, brighter on hover.
    #[default]
    Plain,
    /// A white glyph (the transport buttons), dimmer on hover.
    Strong,
    /// An accent glyph with a dot under it (a mode that is on).
    On,
}

/// A scroll area that reaches `reach` beyond the space `ui` gives it (to the edges of the page
/// area or of a panel), with `padding` as room inside it around the content: its bar is drawn
/// at that outer edge, clear of the content, and the content is never cut at an inner edge.
/// `show` builds and shows the scroll area with the margin it is given as its content margin.
pub fn edge_scroll<R>(
    ui: &mut Ui,
    reach: egui::Margin,
    padding: egui::Margin,
    show: impl FnOnce(&mut Ui, egui::Margin) -> egui::containers::scroll_area::ScrollAreaOutput<R>,
) -> egui::containers::scroll_area::ScrollAreaOutput<R> {
    let rect = ui.available_rect_before_wrap();
    let wide = Rect::from_min_max(
        pos2(
            rect.left() - f32::from(reach.left),
            rect.top() - f32::from(reach.top),
        ),
        pos2(
            rect.right() + f32::from(reach.right),
            rect.bottom() + f32::from(reach.bottom),
        ),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(wide), |ui| {
        show(ui, padding)
    })
    .inner
}

/// The rule for the mouse cursor: everything that acts on one click shows the pointing hand
/// while the pointer is over it. Every clickable widget of this project calls this (egui's own
/// buttons get the same from `Visuals::interact_cursor`, set in [`crate::theme`]). egui reports
/// no hover for a disabled widget, so a disabled one keeps the arrow.
pub fn hand_on_hover(response: &Response) {
    if response.hovered() {
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// A borderless button showing `icon`, named `label` for screen readers and tests, with `label`
/// as its tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, size: f32, look: IconLook) -> Response {
    icon_button_scaled(ui, icon, label, size, 0.56, look)
}

/// Like [`icon_button`], with the glyph taking `scale` of the button.
pub fn icon_button_scaled(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    size: f32,
    scale: f32,
    look: IconLook,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    paint_icon_button(ui, rect, &response, icon, scale, look);
    hand_on_hover(&response);
    response.on_hover_text(label)
}

/// Paints the icon button that `response` is, in `rect`: its glyph, and a soft disc behind it
/// under the pointer.
pub fn paint_icon_button(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    icon: Icon,
    scale: f32,
    look: IconLook,
) {
    let palette = palette(ui);
    let size = rect.width();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = response.hovered() && ui.is_enabled();
        let colour = match look {
            _ if !ui.is_enabled() => palette.faint_text.gamma_multiply(0.6),
            IconLook::On => palette.accent_text,
            IconLook::Strong if hovered => palette.text.gamma_multiply(0.75),
            IconLook::Strong => palette.text,
            IconLook::Plain if hovered => palette.text,
            IconLook::Plain => palette.weak_text,
        };
        if hovered && matches!(look, IconLook::Plain | IconLook::On) {
            painter.circle_filled(rect.center(), size / 2.0, palette.hover);
        }
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * scale));
        paint_icon(painter, icon_rect, icon, colour);
        if look == IconLook::On {
            painter.circle_filled(
                pos2(rect.center().x, rect.bottom() - 1.5),
                1.8,
                palette.accent_text,
            );
        }
    }
}

/// A rounded pill button: the main action of a page (accent fill, `primary`) or a secondary
/// one (raised fill, accent text). It shows `text` (and `icon`) and is named `label`.
pub fn pill_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    label: &str,
    primary: bool,
) -> Response {
    let palette = palette(ui);
    let enabled = ui.is_enabled();
    let (fill, colour) = if primary {
        (palette.accent, palette.on_accent)
    } else {
        (palette.raised2, palette.accent_text)
    };
    let font = font(Weight::Semibold, 15.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, colour);
    let icon_width = if icon.is_some() { 22.0 } else { 0.0 };
    let width = (galley.size().x + icon_width + 44.0).max(128.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if !enabled {
            fill.gamma_multiply(0.4)
        } else if response.hovered() {
            fill.gamma_multiply(if primary { 1.12 } else { 1.25 })
        } else {
            fill
        };
        painter.rect_filled(rect, CornerRadius::same(20), fill);
        let content = galley.size().x + icon_width;
        let mut x = rect.center().x - content / 2.0;
        let colour = if enabled {
            colour
        } else {
            colour.gamma_multiply(0.5)
        };
        if let Some(icon) = icon {
            let icon_rect =
                Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0));
            paint_icon(painter, icon_rect, icon, colour);
            x += icon_width;
        }
        painter.galley(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            colour,
        );
    }
    hand_on_hover(&response);
    response
}

/// The main button of a page, in the accent colour.
pub fn accent_button(ui: &mut Ui, text: &str) -> Response {
    pill_button(ui, None, text, text, true)
}

/// Height of a [`dropdown`]: that of egui's own buttons in this theme, which it sits beside.
pub const SMALL_CONTROL_HEIGHT: f32 = 30.0;

/// One choice of a row of filters: a small pill, the chosen one in the accent colour. A button
/// named after its text.
pub fn chip(ui: &mut Ui, text: &str, chosen: bool) -> Response {
    let palette = palette(ui);
    let (fill, colour) = if chosen {
        (palette.accent, palette.on_accent)
    } else {
        (palette.raised2, palette.text)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font(Weight::Medium, 13.0), colour);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 26.0, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, text));
    if ui.is_rect_visible(rect) {
        // A little brighter under the pointer, as the pill buttons.
        let fill = if response.hovered() && !chosen {
            fill.gamma_multiply(1.25)
        } else {
            fill
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), fill);
        painter.galley(rect.center() - galley.size() / 2.0, galley, colour);
    }
    // The chosen one does nothing when clicked again.
    if !chosen {
        hand_on_hover(&response);
    }
    response
}

/// A button showing the chosen one of `options` with a small arrow, which opens a menu of them
/// all (the chosen one ticked). It looks as the buttons of the theme (egui's own, as in the
/// settings). Named `label`, which must be the only one of that name in its `ui`. Returns the
/// option picked, when it is another.
pub fn dropdown(ui: &mut Ui, label: &str, options: &[&str], chosen: usize) -> Option<usize> {
    /// The room of the arrow, after the text.
    const ARROW: f32 = 20.0;
    let palette = palette(ui);
    let enabled = ui.is_enabled();
    let text = options.get(chosen).copied().unwrap_or(label);
    let galley = one_line(
        ui.painter(),
        text,
        egui::TextStyle::Button.resolve(ui.style()),
        palette.text,
        260.0,
    );
    let size = vec2(galley.size().x + 24.0 + ARROW, SMALL_CONTROL_HEIGHT);
    // Its menu is kept open by its id: one made from its name, which what is drawn before it
    // does not change.
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(
        rect,
        ui.scope_id().with(("dropdown", label)),
        Sense::click(),
    );
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, label);
        info.current_text_value = Some(text.to_owned());
        info
    });
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        // The fill, the corners and the line under the pointer of the theme's buttons.
        let visuals = if open {
            ui.visuals().widgets.hovered
        } else {
            *ui.style().interact(&response)
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
        painter.galley(
            pos2(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.text,
        );
        let arrow = Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            Vec2::splat(10.0),
        );
        paint_icon(painter, arrow, Icon::Down, palette.weak_text);
    }
    hand_on_hover(&response);
    let mut picked = None;
    egui::Popup::menu(&response).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // As wide as its longest option, and never narrower than the other menus.
        let widest = options
            .iter()
            .map(|option| {
                ui.painter()
                    .layout_no_wrap(
                        (*option).to_owned(),
                        font(Weight::Regular, 13.5),
                        palette.text,
                    )
                    .size()
                    .x
            })
            .fold(0.0, f32::max);
        let width = (widest + 52.0).max(MENU_WIDTH);
        for (index, option) in options.iter().enumerate() {
            if menu_row(ui, option, width, Some(index == chosen)).clicked() && index != chosen {
                picked = Some(index);
            }
        }
    });
    picked
}

/// Height of a [`text_field`] with one line of text: that of the pill buttons beside it.
pub const TEXT_FIELD_HEIGHT: f32 = 40.0;

/// A rounded text field, `width` wide, with `icon` at its left: a raised fill, and a line in
/// the accent colour around it while it has the keyboard. The whole field is the text edit
/// (a click anywhere on it focuses it); a multi-line one grows with its text. Returns the
/// response of the text edit.
pub fn text_field(ui: &mut Ui, edit: egui::TextEdit<'_>, icon: Icon, width: f32) -> Response {
    const PADDING: i8 = 14;
    const ICON: f32 = 16.0;
    /// Where the text starts: after the padding, the icon and a gap.
    const TEXT_LEFT: i8 = 39;
    let palette = palette(ui);
    // As the search field: on the light page the light grey of the panels, on the dark one a
    // raised grey.
    let fill = if ui.visuals().dark_mode {
        palette.raised
    } else {
        palette.surface
    };
    let radius = CornerRadius::same((TEXT_FIELD_HEIGHT / 2.0) as u8);
    // With a frame of its own, the margin belongs to the frame: it centres one line of the
    // body font in the field's height.
    let frame = egui::Frame::new()
        .fill(fill)
        .corner_radius(radius)
        .inner_margin(egui::Margin {
            left: TEXT_LEFT,
            right: PADDING,
            top: 11,
            bottom: 10,
        });
    let field = ui.add(
        edit.frame(frame)
            .desired_width(width - f32::from(TEXT_LEFT) - f32::from(PADDING))
            .min_size(vec2(0.0, TEXT_FIELD_HEIGHT)),
    );
    let rect = field.rect;
    let icon_rect = Rect::from_center_size(
        pos2(
            rect.left() + f32::from(PADDING) + ICON / 2.0,
            rect.top() + TEXT_FIELD_HEIGHT / 2.0,
        ),
        Vec2::splat(ICON),
    );
    paint_icon(ui.painter(), icon_rect, icon, palette.weak_text);
    if field.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5, palette.accent_text.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );
    }
    field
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

/// A soft shadow under a rounded rectangle.
pub fn paint_shadow(painter: &Painter, rect: Rect, radius: u8, blur: u8, palette: &Palette) {
    let shadow = egui::Shadow {
        offset: [0, (blur / 3) as i8],
        blur,
        spread: 0,
        color: palette.shadow,
    };
    painter.add(shadow.as_shape(rect, CornerRadius::same(radius)));
}

/// Paints a side panel that fills its side of the window (the sidebar, the queue): a flat
/// surface, with a one-pixel line in the separator colour along `edge_x`, its side facing the
/// page.
pub fn paint_side_panel(painter: &Painter, rect: Rect, edge_x: f32, palette: &Palette) {
    painter.rect_filled(rect, CornerRadius::ZERO, palette.surface);
    painter.vline(edge_x, rect.y_range(), Stroke::new(1.0, palette.separator));
}

/// Paints a cover in `rect`: the image when it is ready, otherwise a placeholder with a note.
/// Large covers get a soft shadow; every cover gets a one-pixel inner hairline.
pub fn paint_cover(ui: &Ui, rect: Rect, cover: Cover, radius: u8) {
    paint_cover_on(ui, rect, cover, radius, palette(ui).placeholder);
}

/// [`paint_cover`] with `placeholder` as the colour of the square shown while the cover is
/// loading or missing (the floating player's is lighter than its ground).
pub fn paint_cover_on(ui: &Ui, rect: Rect, cover: Cover, radius: u8, placeholder: Color32) {
    let palette = palette(ui);
    let painter = ui.painter();
    if rect.width() >= 100.0 {
        paint_shadow(painter, rect, radius, 18, &palette);
    }
    match cover {
        Cover::Ready(texture) => {
            egui::Image::from_texture(texture)
                .corner_radius(CornerRadius::same(radius))
                .paint_at(ui, rect);
        }
        Cover::Loading | Cover::Missing => {
            painter.rect_filled(rect, CornerRadius::same(radius), placeholder);
            if cover == Cover::Missing {
                let icon = Rect::from_center_size(rect.center(), rect.size() * 0.34);
                paint_icon(painter, icon, Icon::Note, palette.faint_text);
            }
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, palette.separator),
        StrokeKind::Inside,
    );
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
            Some(palette.hover)
        } else {
            None
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        }
    }
    hand_on_hover(&response);
    (rect, response)
}

/// A hairline under a row, starting `inset` from the left (where the text starts), and always
/// [`crate::layout::ROW_FILL_OUTSET`] inside the row's rounded fill at both ends.
pub fn row_hairline(painter: &Painter, rect: Rect, inset: f32, palette: &Palette) {
    let (start, end) = crate::layout::hairline_span(rect.left(), rect.right(), inset);
    painter.hline(
        start..=end,
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.separator),
    );
}

/// A small grey heading in sentence case (12 pt semibold), over a group of rows.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    let palette = palette(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(Weight::Semibold, 12.0),
        palette.weak_text,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().galley(rect.min, galley, palette.weak_text);
    response
}

/// Lays out a small grey upper-case line (10.5 pt semibold, a little letter spacing), the
/// eyebrow over a card's title, cut to `max_width`.
pub fn eyebrow(painter: &Painter, text: &str, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::text::TextFormat {
            font_id: font(Weight::Semibold, 10.5),
            extra_letter_spacing: 0.6,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    painter.layout_job(job)
}

/// Width of the items of a small menu. Fixed, because a menu measures its contents on its
/// first frame, when the room it is given is far wider than it needs.
const MENU_WIDTH: f32 = 196.0;

/// An item of a small menu: a row with `text`, named after it.
pub fn menu_item(ui: &mut Ui, text: &str) -> Response {
    menu_row(ui, text, MENU_WIDTH, None)
}

/// A row of a menu, `width` wide. In a menu of choices, `chosen` says whether it is the one
/// in use, which has a tick at its right end.
fn menu_row(ui: &mut Ui, text: &str, width: f32, chosen: Option<bool>) -> Response {
    let palette = palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    response.widget_info(|| match chosen {
        Some(chosen) => WidgetInfo::selected(Role::Button, true, chosen, text),
        None => WidgetInfo::labeled(Role::Button, true, text),
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(6), palette.selected);
        }
        painter.text(
            pos2(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font(Weight::Regular, 13.5),
            palette.text,
        );
        if chosen == Some(true) {
            let tick = Rect::from_center_size(
                pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(12.0),
            );
            paint_icon(painter, tick, Icon::Check, palette.accent_text);
        }
    }
    hand_on_hover(&response);
    response
}

/// A small grey heading over a group of menu items.
pub fn menu_caption(ui: &mut Ui, text: &str) {
    let palette = palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(MENU_WIDTH, 24.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.center().y + 1.0),
        Align2::LEFT_CENTER,
        text,
        font(Weight::Semibold, 11.5),
        palette.weak_text,
    );
}

/// A hairline between groups of menu items.
pub fn menu_separator(ui: &mut Ui) {
    let palette = palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(MENU_WIDTH, 9.0), Sense::hover());
    ui.painter().hline(
        (rect.left() + 8.0)..=(rect.right() - 8.0),
        rect.center().y,
        Stroke::new(1.0, palette.separator),
    );
}

/// A section heading (17 pt semibold). With a `link` label, it is a button named so, with a
/// chevron after the text, which opens the page the section comes from.
pub fn section_heading(ui: &mut Ui, text: &str, link: Option<&str>) -> Response {
    let opens = link.is_some();
    let palette = palette(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(Weight::Semibold, 17.0),
        Color32::PLACEHOLDER,
    );
    let chevron = if opens { 18.0 } else { 0.0 };
    let size = vec2(galley.size().x + chevron, galley.size().y.max(24.0));
    let sense = if opens {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let (role, name) = match link {
        Some(label) => (Role::Button, label),
        None => (Role::Label, text),
    };
    response.widget_info(|| WidgetInfo::labeled(role, true, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let colour = if opens && response.hovered() {
            palette.accent_text
        } else {
            palette.text
        };
        let top = rect.center().y - galley.size().y / 2.0;
        painter.galley(pos2(rect.left(), top), galley, colour);
        if opens {
            let icon = Rect::from_center_size(
                pos2(rect.right() - 7.0, rect.center().y + 1.0),
                Vec2::splat(13.0),
            );
            paint_icon(painter, icon, Icon::Chevron, palette.weak_text);
        }
    }
    if opens {
        hand_on_hover(&response);
    }
    response
}

/// A thin rounded progress line with a knob that shows on hover or drag. `value` is changed
/// by clicking or dragging; the response reports `changed`, `dragged` and `drag_stopped`.
pub fn thin_slider(
    ui: &mut Ui,
    width: f32,
    value: &mut f32,
    max: f32,
    label: &str,
    enabled: bool,
) -> Response {
    let palette = palette(ui);
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, 18.0), sense);
    let max = max.max(f32::EPSILON);
    if enabled
        && (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let fraction = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let new_value = fraction * max;
        if (new_value - *value).abs() > f32::EPSILON {
            *value = new_value;
            response.mark_changed();
        }
    }
    let shown = f64::from(*value);
    response.widget_info(|| WidgetInfo::slider(enabled, shown, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 3.0));
        painter.rect_filled(track, CornerRadius::same(2), palette.raised2);
        let fraction = (*value / max).clamp(0.0, 1.0);
        let filled = Rect::from_min_max(
            track.min,
            pos2(track.left() + track.width() * fraction, track.bottom()),
        );
        let active = enabled && (response.hovered() || response.dragged());
        let fill = if active {
            palette.accent
        } else {
            palette.text.gamma_multiply(0.85)
        };
        if enabled {
            painter.rect_filled(filled, CornerRadius::same(2), fill);
        }
        if active {
            painter.circle_filled(pos2(filled.right(), track.center().y), 6.0, palette.text);
        }
    }
    // A click jumps to the place clicked.
    if enabled {
        hand_on_hover(&response);
    }
    response
}

/// A pill switch, on or off; the whole `width` (with the text on the left) can be clicked.
/// Named `label` as a check box.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let palette = palette(ui);
    let width = ui.available_width();
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, state, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.text(
            pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font(Weight::Regular, 14.5),
            palette.text,
        );
        let track =
            Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(50.0, 30.0));
        // Brighter under the pointer, as the pill buttons.
        let fill = match (state, response.hovered()) {
            (true, false) => palette.accent,
            (true, true) => palette.accent.gamma_multiply(1.12),
            (false, false) => palette.raised2,
            (false, true) => palette.raised2.gamma_multiply(1.25),
        };
        painter.rect_filled(track, CornerRadius::same(15), fill);
        let knob_x = if state {
            track.right() - 15.0
        } else {
            track.left() + 15.0
        };
        painter.circle_filled(pos2(knob_x, track.center().y), 12.5, Color32::WHITE);
    }
    hand_on_hover(&response);
    response
}

/// A segmented control: one segment per option, the chosen one raised. Each segment is a
/// button named after its text. Returns the option clicked, if any.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, options: &[(T, &str)], chosen: T) -> Option<T> {
    segmented_sized(ui, options, chosen, 96.0)
}

/// [`segmented`] with segments `segment` points wide (short texts, as numbers, need less).
pub fn segmented_sized<T: Copy + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    chosen: T,
    segment: f32,
) -> Option<T> {
    let palette = palette(ui);
    let count = options.len() as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(segment * count + 4.0, 32.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), palette.raised2);
    let mut clicked = None;
    for (index, (value, text)) in options.iter().enumerate() {
        let cell = Rect::from_min_size(
            rect.min + vec2(2.0 + segment * index as f32, 2.0),
            vec2(segment, 28.0),
        );
        let response = ui.interact(cell, ui.scope_id().with(("segment", *text)), Sense::click());
        let selected = *value == chosen;
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, *text));
        let painter = ui.painter();
        if selected {
            paint_shadow(painter, cell, 7, 4, &palette);
            let fill = if ui.visuals().dark_mode {
                Color32::from_rgb(0x63, 0x63, 0x66)
            } else {
                Color32::WHITE
            };
            painter.rect_filled(cell, CornerRadius::same(7), fill);
        } else if response.hovered() {
            painter.rect_filled(cell, CornerRadius::same(7), palette.hover);
        }
        // The chosen segment does nothing when clicked again.
        if !selected {
            hand_on_hover(&response);
        }
        painter.text(
            cell.center(),
            Align2::CENTER_CENTER,
            *text,
            font(Weight::Medium, 13.5),
            palette.text,
        );
        if response.clicked() {
            clicked = Some(*value);
        }
    }
    clicked
}
