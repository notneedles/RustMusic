//! The floating player at the bottom of the main area, and the queue panel.

use std::time::Duration;

use eframe::egui::{
    self, Align, CornerRadius, Frame, Id, Layout, Margin, Rect, RichText, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::app::{Page, PlayerApp};
use crate::formats::{format_seconds, group_thousands};
use crate::pages::track_cover_request;
use crate::playback::Status;
use crate::queue::RepeatMode;
use crate::theme::{PANEL_INSET, PILL_OPACITY, Weight, font};
use crate::views::track_artist;
use crate::widgets::{self, Icon, IconLook};

/// Height of the floating player.
pub const PILL_HEIGHT: f32 = 56.0;
/// Space between the floating player and the bottom of the window.
pub const PILL_GAP: f32 = 16.0;
/// Room at the bottom of the window covered by the floating player.
pub const PILL_SPACE: f32 = PILL_HEIGHT + PILL_GAP;
/// Widest the floating player gets.
const PILL_MAX_WIDTH: f32 = 760.0;
/// Below this width the volume line is left out (the mute button stays).
const PILL_COMPACT: f32 = 600.0;
/// Below this width shuffle and repeat are left out too.
const PILL_TINY: f32 = 470.0;
/// Width of the queue panel (without the space around it).
const QUEUE_WIDTH: f32 = 320.0;
/// Height of a queue row.
const QUEUE_ROW: f32 = 54.0;

impl PlayerApp {
    /// Draws the floating player centred at the bottom of `area` (the main area), over the
    /// page.
    pub(crate) fn player_pill(&mut self, ctx: &egui::Context, area: Rect) {
        let width = (area.width() - 32.0).clamp(260.0, PILL_MAX_WIDTH);
        let pos = pos2(
            area.center().x - width / 2.0,
            area.bottom() - PILL_GAP - PILL_HEIGHT,
        );
        egui::Area::new(Id::unique("player-pill"))
            .order(egui::Order::Middle)
            .fixed_pos(pos)
            .constrain(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(width, PILL_HEIGHT), Sense::hover());
                self.draw_pill(ui, rect);
            });
    }

    fn draw_pill(&mut self, ui: &mut Ui, rect: Rect) {
        let palette = widgets::palette(ui);
        let radius = CornerRadius::same((PILL_HEIGHT / 2.0) as u8);
        let painter = ui.painter();
        widgets::paint_shadow(painter, rect, radius.nw, 30, &palette);
        painter.rect_filled(rect, radius, palette.pill.gamma_multiply(PILL_OPACITY));
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.separator),
            StrokeKind::Inside,
        );

        let compact = rect.width() < PILL_COMPACT;
        let tiny = rect.width() < PILL_TINY;
        let controls_width = if tiny { 112.0 } else { 178.0 };
        let volume_width = if compact { 72.0 } else { 154.0 };
        let left = Rect::from_min_size(
            pos2(rect.left() + 14.0, rect.top()),
            vec2(controls_width, rect.height()),
        );
        let right = Rect::from_min_max(
            pos2(rect.right() - 14.0 - volume_width, rect.top()),
            pos2(rect.right() - 14.0, rect.bottom()),
        );
        let block = Rect::from_min_max(
            pos2(left.right() + 8.0, rect.top() + 6.0),
            pos2(right.left() - 8.0, rect.bottom() - 6.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(left)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| self.transport(ui, tiny),
        );
        self.now_playing(ui, block);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(right)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| self.volume_controls(ui, compact),
        );
    }

    /// Shuffle, previous, play or pause, next, repeat.
    fn transport(&mut self, ui: &mut Ui, tiny: bool) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let has_track = self.playback.current().is_some();
        if !tiny {
            let (look, label) = if self.playback.shuffle() {
                (IconLook::On, "Shuffle: on")
            } else {
                (IconLook::Plain, "Shuffle: off")
            };
            if widgets::icon_button(ui, Icon::Shuffle, label, 30.0, look).clicked() {
                self.toggle_shuffle();
            }
        }
        ui.add_enabled_ui(has_track, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if widgets::icon_button_scaled(
                ui,
                Icon::Previous,
                "Previous",
                34.0,
                0.5,
                IconLook::Strong,
            )
            .clicked()
            {
                self.playback.previous();
            }
            let (icon, label) = if self.playback.status() == Status::Playing {
                (Icon::Pause, "Pause")
            } else {
                (Icon::Play, "Play")
            };
            if widgets::icon_button_scaled(ui, icon, label, 38.0, 0.66, IconLook::Strong).clicked()
            {
                self.playback.toggle();
            }
            if widgets::icon_button_scaled(ui, Icon::Next, "Next", 34.0, 0.5, IconLook::Strong)
                .clicked()
            {
                self.playback.next();
            }
        });
        if !tiny {
            let repeat = self.playback.repeat();
            let (icon, look) = match repeat {
                RepeatMode::Off => (Icon::Repeat, IconLook::Plain),
                RepeatMode::All => (Icon::Repeat, IconLook::On),
                RepeatMode::One => (Icon::RepeatOne, IconLook::On),
            };
            if widgets::icon_button(ui, icon, repeat.label(), 30.0, look).clicked() {
                self.cycle_repeat();
            }
        }
    }

    /// The middle of the player: the cover, title and artist of the playing track, with a thin
    /// line along the bottom that shows the position and seeks when clicked or dragged.
    fn now_playing(&mut self, ui: &mut Ui, block: Rect) {
        let palette = widgets::palette(ui);
        let block_radius = CornerRadius::same(10);
        ui.painter()
            .rect_filled(block, block_radius, palette.pill_block);
        let thumb = Rect::from_min_size(
            pos2(block.left() + 4.0, block.center().y - 18.0),
            Vec2::splat(36.0),
        );
        let text_left = thumb.right() + 10.0;
        let text_right = block.right() - 12.0;
        let text_width = (text_right - text_left).max(20.0);

        let Some(track) = self.playback.current().cloned() else {
            let (message, colour) = if self.playback.has_output() {
                ("Nothing playing", palette.weak_text)
            } else {
                ("No audio device found", palette.warning)
            };
            ui.interact(block, Id::unique("now-playing"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, message));
            let painter = ui.painter();
            painter.rect_filled(thumb, CornerRadius::same(6), palette.placeholder);
            widgets::paint_icon(
                painter,
                Rect::from_center_size(thumb.center(), Vec2::splat(18.0)),
                Icon::Note,
                palette.faint_text,
            );
            let galley = widgets::one_line(
                painter,
                message,
                font(Weight::Regular, 13.0),
                colour,
                text_width,
            );
            let y = block.center().y - galley.size().y / 2.0;
            painter.galley(pos2(text_left, y), galley, colour);
            return;
        };

        // The seek line: its hit area is 14 points high, along the bottom of the block.
        let line_y = block.bottom() - 3.5;
        let line_left = text_left;
        let line_right = text_right;
        let hit = Rect::from_min_max(
            pos2(line_left - 4.0, block.bottom() - 12.0),
            pos2(line_right + 4.0, block.bottom() + 2.0),
        );

        let artist = track_artist(&track).to_owned();
        let label = if artist.is_empty() {
            format!("Now playing: {}", track.title)
        } else {
            format!("Now playing: {} by {artist}", track.title)
        };
        let open_area = Rect::from_min_max(block.min, pos2(block.right(), hit.top()));
        let response = ui.interact(open_area, Id::unique("now-playing"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        let response = response
            .on_hover_text("Show the album")
            .on_hover_cursor(egui::CursorIcon::PointingHand);

        let duration = self
            .playback
            .duration()
            .map_or(0.0, |duration| duration.as_secs_f32());
        let position = self.playback.position().as_secs_f32().min(duration);
        let can_seek = duration > 0.0 && self.playback.status() != Status::Stopped;
        let sense = if can_seek {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let seek = ui.interact(hit, Id::unique("seek"), sense);
        let mut value = self.seek_drag.unwrap_or(position);
        let mut target = None;
        if can_seek {
            if (seek.dragged() || seek.clicked() || seek.drag_stopped())
                && let Some(pointer) = seek.interact_pointer_pos()
            {
                let fraction =
                    ((pointer.x - line_left) / (line_right - line_left).max(1.0)).clamp(0.0, 1.0);
                value = fraction * duration;
            }
            if seek.dragged() {
                self.seek_drag = Some(value);
            }
            if seek.drag_stopped() || seek.clicked() {
                self.seek_drag = None;
                target = Some(value);
            }
        }
        let shown = f64::from(value);
        seek.widget_info(|| WidgetInfo::slider(can_seek, shown, "Seek"));
        let seeking = can_seek && (seek.hovered() || seek.dragged());

        let key = format!("track:{}", track.id);
        let cover = self.covers.get(&key, || track_cover_request(&track));
        if response.hovered() {
            ui.painter().rect_filled(block, block_radius, palette.hover);
        }
        widgets::paint_cover(ui, thumb, cover, 6);
        let painter = ui.painter();

        // On hover of the line, the times take the end of the title row.
        let times = seeking.then(|| {
            widgets::one_line(
                painter,
                &format!(
                    "{} / {}",
                    format_seconds(f64::from(value)),
                    format_seconds(f64::from(duration))
                ),
                font(Weight::Medium, 11.5),
                palette.weak_text,
                120.0,
            )
        });
        let times_width = times.as_ref().map_or(0.0, |galley| galley.size().x + 10.0);
        let top = block.top() + 5.0;
        let title_height = widgets::paint_line(
            painter,
            pos2(text_left, top),
            &track.title,
            font(Weight::Medium, 13.5),
            palette.text,
            text_width - times_width,
        );
        if let Some(times) = times {
            let size = times.size();
            painter.galley(
                pos2(text_right - size.x, top + (title_height - size.y) / 2.0),
                times,
                palette.weak_text,
            );
        }
        let subtitle_top = top + title_height + 1.0;
        if self.playback.has_output() {
            let mut subtitle = artist.clone();
            if let Some(album) = track.album.as_deref().filter(|album| !album.is_empty()) {
                if !subtitle.is_empty() {
                    subtitle.push_str(" — ");
                }
                subtitle.push_str(album);
            }
            widgets::paint_line(
                painter,
                pos2(text_left, subtitle_top),
                &subtitle,
                font(Weight::Regular, 12.0),
                palette.weak_text,
                text_width,
            );
        } else {
            let warning =
                Rect::from_min_size(pos2(text_left, subtitle_top), vec2(text_width, 15.0));
            ui.interact(warning, Id::unique("no-device"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, "No audio device found"));
            widgets::paint_line(
                painter,
                pos2(text_left, subtitle_top),
                "No audio device found",
                font(Weight::Regular, 12.0),
                palette.warning,
                text_width,
            );
        }

        // The line itself: thin, thicker with the accent while the pointer is on it.
        let thickness = if seeking { 4.0 } else { 2.0 };
        let rail = Rect::from_min_max(
            pos2(line_left, line_y - thickness / 2.0),
            pos2(line_right, line_y + thickness / 2.0),
        );
        let rounding = CornerRadius::same(2);
        painter.rect_filled(rail, rounding, palette.text.gamma_multiply(0.14));
        if duration > 0.0 {
            let fraction = (value / duration).clamp(0.0, 1.0);
            let filled = Rect::from_min_max(
                rail.min,
                pos2(rail.left() + rail.width() * fraction, rail.bottom()),
            );
            let fill = if seeking {
                palette.accent
            } else {
                palette.text.gamma_multiply(0.62)
            };
            painter.rect_filled(filled, rounding, fill);
            if seek.dragged() {
                painter.circle_filled(pos2(filled.right(), line_y), 5.0, palette.text);
            }
        }

        if let Some(target) = target {
            let target = Duration::try_from_secs_f32(target.max(0.0)).unwrap_or_default();
            self.playback.seek(target);
        }
        if response.clicked()
            && let Some(album) = self
                .library
                .as_ref()
                .and_then(|library| library.album_of(&track))
                .map(|album| album.id.clone())
        {
            self.open(Page::Album(album));
        }
    }

    /// Right to left: the queue button, the volume line, mute.
    fn volume_controls(&mut self, ui: &mut Ui, compact: bool) {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (look, label) = if self.show_queue {
            (IconLook::On, "Hide the queue")
        } else {
            (IconLook::Plain, "Show the queue")
        };
        if widgets::icon_button(ui, Icon::Queue, label, 32.0, look).clicked() {
            self.show_queue = !self.show_queue;
        }
        if !compact {
            ui.add_space(6.0);
            let mut volume = self.playback.volume();
            let response = widgets::thin_slider(ui, 76.0, &mut volume, 1.0, "Volume", true);
            if response.changed() {
                self.set_volume(volume);
            }
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                self.commit_volume();
            }
        }
        let (icon, label) = if self.playback.muted() || self.playback.volume() <= 0.0 {
            (Icon::Muted, "Unmute")
        } else {
            (Icon::Volume, "Mute")
        };
        if widgets::icon_button(ui, icon, label, 32.0, IconLook::Plain).clicked() {
            self.toggle_mute();
        }
    }

    /// The queue: a floating panel on the right, like the sidebar.
    pub(crate) fn queue_panel(&mut self, ui: &mut Ui) {
        let mut jump: Option<usize> = None;
        let inset = PANEL_INSET;
        egui::Panel::right("queue")
            .exact_size(QUEUE_WIDTH + f32::from(inset))
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin {
                left: 0,
                right: inset,
                top: inset,
                bottom: inset,
            }))
            .show(ui, |ui| {
                let palette = widgets::palette(ui);
                let panel = ui.max_rect();
                widgets::paint_panel(ui.painter(), panel, &palette);
                let inner = panel.shrink2(vec2(14.0, 18.0));
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                    ui.label(
                        RichText::new("Playing Next")
                            .font(font(Weight::Bold, 20.0))
                            .extra_letter_spacing(-0.2),
                    );
                    ui.add_space(12.0);
                    let Some(current) = self.playback.current().cloned() else {
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Nothing is playing. Double-click a track, or select it and press Enter.",
                                )
                                .size(13.0)
                                .color(palette.weak_text),
                            )
                            .wrap(),
                        );
                        return;
                    };
                    widgets::caption(ui, "Now playing");
                    ui.add_space(2.0);
                    let width = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(width, QUEUE_ROW), Sense::hover());
                    self.queue_row(ui, rect, &current, true);
                    ui.add_space(14.0);
                    let upcoming: Vec<_> = self.playback.queue().upcoming().cloned().collect();
                    widgets::caption(ui, &format!("Next up ({})", group_thousands(upcoming.len())));
                    ui.add_space(2.0);
                    if upcoming.is_empty() {
                        let text = if self.playback.repeat() == RepeatMode::Off {
                            "This is the last track."
                        } else {
                            "The queue starts again after this track."
                        };
                        ui.label(RichText::new(text).size(13.0).color(palette.weak_text));
                        return;
                    }
                    ScrollArea::vertical()
                        .id_salt("queue-list")
                        .auto_shrink([false, false])
                        .show_viewport(ui, |ui, viewport| {
                            ui.set_height(QUEUE_ROW * upcoming.len() as f32);
                            let origin = ui.max_rect().min;
                            let width = ui.available_width();
                            let first = (viewport.min.y / QUEUE_ROW).floor().max(0.0) as usize;
                            let last = ((viewport.max.y / QUEUE_ROW).ceil().max(0.0) as usize)
                                .min(upcoming.len());
                            for offset in first.min(last)..last {
                                let Some(track) = upcoming.get(offset) else {
                                    continue;
                                };
                                let rect = Rect::from_min_size(
                                    origin + vec2(0.0, offset as f32 * QUEUE_ROW),
                                    vec2(width, QUEUE_ROW),
                                );
                                if self.queue_row(ui, rect, track, false) {
                                    jump = Some(offset);
                                }
                            }
                        });
                });
            });
        if let Some(offset) = jump {
            self.playback.jump_ahead(offset);
        }
    }

    /// A row of the queue; returns whether it was double-clicked (to play it).
    fn queue_row(
        &mut self,
        ui: &Ui,
        rect: Rect,
        track: &rustmusic_core::models::Track,
        current: bool,
    ) -> bool {
        let palette = widgets::palette(ui);
        let id = Id::unique(("queue-row", &track.id, current));
        let label = if current {
            format!("Playing: {}", track.title)
        } else {
            format!("Up next: {}", track.title)
        };
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if !ui.is_rect_visible(rect) {
            return false;
        }
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), palette.hover);
        }
        let thumb = Rect::from_min_size(rect.left_top() + vec2(6.0, 7.0), Vec2::splat(40.0));
        let key = format!("track:{}", track.id);
        let cover = self.covers.get(&key, || track_cover_request(track));
        widgets::paint_cover(ui, thumb, cover, 6);
        let painter = ui.painter();
        let left = thumb.right() + 12.0;
        let width = rect.right() - left - 8.0;
        if !current && !response.hovered() {
            widgets::row_hairline(painter, rect, left - rect.left(), &palette);
        }
        let colour = if current {
            palette.accent_text
        } else {
            palette.text
        };
        let h = widgets::paint_line(
            painter,
            pos2(left, rect.top() + 9.0),
            &track.title,
            font(Weight::Medium, 13.5),
            colour,
            width,
        );
        widgets::paint_line(
            painter,
            pos2(left, rect.top() + 11.0 + h),
            track_artist(track),
            font(Weight::Regular, 12.5),
            palette.weak_text,
            width,
        );
        !current && response.double_clicked()
    }
}
