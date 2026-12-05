//! The player bar at the bottom of the window and the queue panel.

use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, CornerRadius, Frame, Id, Layout, Margin, Rect, RichText, Role, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::app::{Page, PlayerApp};
use crate::formats::{format_seconds, group_thousands};
use crate::pages::track_cover_request;
use crate::playback::Status;
use crate::queue::RepeatMode;
use crate::theme::{Weight, font};
use crate::views::track_artist;
use crate::widgets::{self, Icon, IconLook};

/// Height of the floating player card.
pub const BAR_HEIGHT: f32 = 88.0;
/// Room taken at the bottom of the window by the card and the space around it.
pub const BAR_SPACE: f32 = BAR_HEIGHT + 20.0;
/// Height of a queue row.
const QUEUE_ROW: f32 = 54.0;

impl PlayerApp {
    pub(crate) fn player_bar(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        egui::Panel::bottom("player-bar")
            .exact_size(BAR_SPACE)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(palette.background).inner_margin(Margin {
                left: 12,
                right: 12,
                top: 4,
                bottom: 16,
            }))
            .show(ui, |ui| {
                // A floating rounded card.
                let card = ui.max_rect();
                widgets::paint_shadow(ui.painter(), card, 16, 24, &palette);
                ui.painter()
                    .rect_filled(card, CornerRadius::same(16), palette.raised);
                ui.painter().rect_stroke(
                    card,
                    CornerRadius::same(16),
                    egui::Stroke::new(1.0, palette.separator),
                    egui::StrokeKind::Inside,
                );
                let full = card.shrink2(vec2(14.0, 10.0));
                let side = (full.width() * 0.28).clamp(220.0, 340.0);
                let left = Rect::from_min_max(full.min, pos2(full.left() + side, full.bottom()));
                let right = Rect::from_min_max(pos2(full.right() - side, full.top()), full.max);
                let centre = Rect::from_min_max(
                    pos2(left.right() + 16.0, full.top()),
                    pos2(right.left() - 16.0, full.bottom()),
                );
                ui.scope_builder(UiBuilder::new().max_rect(left), |ui| self.now_playing(ui));
                ui.scope_builder(UiBuilder::new().max_rect(centre), |ui| self.transport(ui));
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(right)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| self.volume_controls(ui),
                );
            });
    }

    fn now_playing(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let rect = ui.max_rect();
        let thumb =
            Rect::from_min_size(pos2(rect.left(), rect.center().y - 28.0), Vec2::splat(56.0));
        let text_left = thumb.right() + 14.0;
        let text_width = (rect.right() - text_left).max(20.0);
        let Some(track) = self.playback.current().cloned() else {
            let message = if self.playback.has_output() {
                "Nothing playing"
            } else {
                "No audio device found"
            };
            let colour = if self.playback.has_output() {
                palette.weak_text
            } else {
                palette.warning
            };
            let area = Rect::from_min_max(thumb.min, pos2(rect.right(), thumb.bottom()));
            ui.interact(area, Id::unique("now-playing"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, message));
            let painter = ui.painter();
            painter.rect_filled(thumb, CornerRadius::same(8), palette.placeholder);
            widgets::paint_icon(
                painter,
                Rect::from_center_size(thumb.center(), Vec2::splat(24.0)),
                Icon::Note,
                palette.faint_text,
            );
            painter.text(
                pos2(text_left, rect.center().y),
                Align2::LEFT_CENTER,
                message,
                font(Weight::Regular, 14.0),
                colour,
            );
            return;
        };
        let artist = track_artist(&track).to_owned();
        let label = if artist.is_empty() {
            format!("Now playing: {}", track.title)
        } else {
            format!("Now playing: {} by {artist}", track.title)
        };
        let area = Rect::from_min_max(thumb.min, pos2(rect.right(), thumb.bottom()));
        let response = ui.interact(area, Id::unique("now-playing"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        let response = response.on_hover_text("Show the album");
        let key = format!("track:{}", track.id);
        let cover = self.covers.get(&key, || track_cover_request(&track));
        widgets::paint_cover(ui, thumb, cover, 6);
        let painter = ui.painter();
        let title_colour = if response.hovered() {
            palette.accent_text
        } else {
            palette.text
        };
        let mut y = thumb.top() + 8.0;
        y += widgets::paint_line(
            painter,
            pos2(text_left, y),
            &track.title,
            font(Weight::Medium, 14.5),
            title_colour,
            text_width,
        ) + 4.0;
        widgets::paint_line(
            painter,
            pos2(text_left, y),
            &artist,
            font(Weight::Regular, 13.0),
            palette.weak_text,
            text_width,
        );
        if !self.playback.has_output() {
            let warning = Rect::from_min_size(
                pos2(text_left, thumb.bottom() - 16.0),
                vec2(text_width, 16.0),
            );
            ui.interact(warning, Id::unique("no-device"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, "No audio device found"));
            painter.text(
                pos2(text_left, thumb.bottom() - 2.0),
                Align2::LEFT_BOTTOM,
                "No audio device found",
                font(Weight::Regular, 12.0),
                palette.warning,
            );
        }
        if response.clicked()
            && let Some(library) = self.library.clone()
            && let Some(album) = library.loaded.library.albums.iter().find(|album| {
                album
                    .tracks
                    .iter()
                    .any(|candidate| candidate.path == track.path)
            })
        {
            self.open(Page::Album(album.id.clone()));
        }
    }

    fn transport(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let rect = ui.max_rect();
        let has_track = self.playback.current().is_some();
        // The buttons, centred on the upper part: plain glyphs, play/pause the largest.
        let buttons_width = 32.0 * 2.0 + 40.0 * 2.0 + 48.0 + 4.0 * 18.0;
        let buttons = Rect::from_center_size(
            pos2(rect.center().x, rect.top() + 22.0),
            vec2(buttons_width, 48.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(buttons)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                let shuffle_look = if self.playback.shuffle() {
                    IconLook::On
                } else {
                    IconLook::Plain
                };
                let shuffle_label = if self.playback.shuffle() {
                    "Shuffle: on"
                } else {
                    "Shuffle: off"
                };
                if widgets::icon_button(ui, Icon::Shuffle, shuffle_label, 32.0, shuffle_look)
                    .clicked()
                {
                    self.toggle_shuffle();
                }
                ui.add_enabled_ui(has_track, |ui| {
                    if widgets::icon_button_scaled(
                        ui,
                        Icon::Previous,
                        "Previous",
                        40.0,
                        0.55,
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
                    if widgets::icon_button_scaled(ui, icon, label, 48.0, 0.72, IconLook::Strong)
                        .clicked()
                    {
                        self.playback.toggle();
                    }
                    if widgets::icon_button_scaled(
                        ui,
                        Icon::Next,
                        "Next",
                        40.0,
                        0.55,
                        IconLook::Strong,
                    )
                    .clicked()
                    {
                        self.playback.next();
                    }
                });
                let repeat = self.playback.repeat();
                let (icon, look) = match repeat {
                    RepeatMode::Off => (Icon::Repeat, IconLook::Plain),
                    RepeatMode::All => (Icon::Repeat, IconLook::On),
                    RepeatMode::One => (Icon::RepeatOne, IconLook::On),
                };
                if widgets::icon_button(ui, icon, repeat.label(), 32.0, look).clicked() {
                    self.cycle_repeat();
                }
            },
        );

        // The position: elapsed, a thin progress line, total.
        let duration = self
            .playback
            .duration()
            .map_or(0.0, |duration| duration.as_secs_f32());
        let position = self.playback.position().as_secs_f32().min(duration);
        let seek_row = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - 20.0),
            pos2(rect.right(), rect.bottom()),
        );
        let time_width = 48.0;
        let shown = self.seek_drag.unwrap_or(position);
        let small = font(Weight::Medium, 11.5);
        let painter = ui.painter();
        painter.text(
            pos2(seek_row.left() + time_width - 10.0, seek_row.center().y),
            Align2::RIGHT_CENTER,
            format_seconds(f64::from(shown)),
            small.clone(),
            palette.weak_text,
        );
        painter.text(
            pos2(seek_row.right() - time_width + 10.0, seek_row.center().y),
            Align2::LEFT_CENTER,
            format_seconds(f64::from(duration)),
            small,
            palette.weak_text,
        );
        let slider_rect = Rect::from_min_max(
            pos2(seek_row.left() + time_width, seek_row.top()),
            pos2(seek_row.right() - time_width, seek_row.bottom()),
        );
        let can_seek = has_track && duration > 0.0 && self.playback.status() != Status::Stopped;
        ui.scope_builder(UiBuilder::new().max_rect(slider_rect), |ui| {
            let mut value = shown;
            let response = widgets::thin_slider(
                ui,
                slider_rect.width(),
                &mut value,
                duration,
                "Seek",
                can_seek,
            );
            if response.dragged() {
                self.seek_drag = Some(value);
            }
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                self.seek_drag = None;
                let target = Duration::try_from_secs_f32(value.max(0.0)).unwrap_or_default();
                self.playback.seek(target);
            }
        });
    }

    fn volume_controls(&mut self, ui: &mut Ui) {
        // Right to left: queue, volume line, mute.
        let queue_look = if self.show_queue {
            IconLook::On
        } else {
            IconLook::Plain
        };
        let queue_label = if self.show_queue {
            "Hide the queue"
        } else {
            "Show the queue"
        };
        if widgets::icon_button(ui, Icon::Queue, queue_label, 34.0, queue_look).clicked() {
            self.show_queue = !self.show_queue;
        }
        ui.add_space(10.0);
        let mut volume = self.playback.volume();
        let response = widgets::thin_slider(ui, 104.0, &mut volume, 1.0, "Volume", true);
        if response.changed() {
            self.set_volume(volume);
        }
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            self.commit_volume();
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

    pub(crate) fn queue_panel(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let mut jump: Option<usize> = None;
        egui::Panel::right("queue")
            .exact_size(320.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .inner_margin(Margin::symmetric(16, 18)),
            )
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().vline(
                    full.left() - 16.0 + 0.5,
                    (full.top() - 18.0)..=(full.bottom() + 18.0),
                    egui::Stroke::new(1.0, palette.separator),
                );
                ui.label(RichText::new("Playing Next").font(font(Weight::Bold, 21.0)));
                ui.add_space(10.0);
                let Some(current) = self.playback.current().cloned() else {
                    ui.label(
                        RichText::new("Nothing is playing. Double-click a track, or select it and press Enter.")
                            .color(palette.weak_text),
                    );
                    return;
                };
                widgets::caption(ui, "Now playing");
                ui.add_space(4.0);
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(vec2(width, QUEUE_ROW), Sense::hover());
                self.queue_row(ui, rect, &current, true);
                ui.add_space(14.0);
                let upcoming: Vec<_> = self.playback.queue().upcoming().cloned().collect();
                widgets::caption(ui, &format!("Next up ({})", group_thousands(upcoming.len())));
                ui.add_space(4.0);
                if upcoming.is_empty() {
                    let text = if self.playback.repeat() == RepeatMode::Off {
                        "This is the last track."
                    } else {
                        "The queue starts again after this track."
                    };
                    ui.label(RichText::new(text).color(palette.weak_text));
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
                        let last = ((viewport.max.y / QUEUE_ROW).ceil().max(0.0) as usize).min(upcoming.len());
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
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(8), palette.hover);
        }
        let thumb = Rect::from_min_size(rect.left_top() + vec2(4.0, 6.0), Vec2::splat(40.0));
        let key = format!("track:{}", track.id);
        let cover = self.covers.get(&key, || track_cover_request(track));
        widgets::paint_cover(ui, thumb, cover, 5);
        let left = thumb.right() + 10.0;
        let width = rect.right() - left - 6.0;
        let colour = if current {
            palette.accent_text
        } else {
            palette.text
        };
        let h = widgets::paint_line(
            painter,
            pos2(left, rect.top() + 8.0),
            &track.title,
            font(Weight::Regular, 14.0),
            colour,
            width,
        );
        widgets::paint_line(
            painter,
            pos2(left, rect.top() + 10.0 + h),
            track_artist(track),
            font(Weight::Regular, 12.5),
            palette.weak_text,
            width,
        );
        !current && response.double_clicked()
    }
}
