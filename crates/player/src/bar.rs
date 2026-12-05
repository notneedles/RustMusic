//! The floating player at the bottom of the main area, and the queue panel.

use std::time::Duration;

use eframe::egui::{
    self, Align, CornerRadius, Frame, Id, Layout, Popup, Rect, RichText, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use rustmusic_core::models::Track;

use crate::app::{Page, PlayerApp};
use crate::formats::{format_seconds, group_thousands};
use crate::pages::track_cover_request;
use crate::playback::Status;
use crate::queue::RepeatMode;
use crate::theme::{PILL_OPACITY, Weight, font};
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
/// Below this width shuffle, repeat and mute are left out too.
const PILL_TINY: f32 = 470.0;
/// Width the queue panel takes from the window (the same as when it was a panel of 320 points
/// floating 8 points from the edges).
const QUEUE_WIDTH: f32 = 328.0;
/// Space between the queue's content and the window's right edge, and its top and bottom
/// edges (where the content was when the panel floated: 8 points of gap and 14 or 18 points
/// of padding).
const QUEUE_MARGIN: Vec2 = vec2(22.0, 26.0);
/// Space between the queue's content and its page side.
const QUEUE_MARGIN_LEFT: f32 = 14.0;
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
        // Very narrow: only the queue button is left on the right (no mute), for the title.
        let volume_width = if tiny {
            36.0
        } else if compact {
            72.0
        } else {
            154.0
        };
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
            |ui| self.volume_controls(ui, compact, tiny),
        );
    }

    /// Shuffle, previous, play or pause, next, repeat.
    fn transport(&mut self, ui: &mut Ui, tiny: bool) {
        ui.spacing_mut().item_spacing.x = 2.0;
        // A restored queue whose current track is gone can still be started.
        let has_track = !self.playback.queue().is_empty();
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
        let response = response.on_hover_text("Show the album");
        widgets::hand_on_hover(&response);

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
        // A click jumps to the place clicked.
        if can_seek {
            widgets::hand_on_hover(&seek);
        }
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

    /// Right to left: the queue button, the volume line (not when `compact`), mute (not when
    /// `tiny`).
    fn volume_controls(&mut self, ui: &mut Ui, compact: bool, tiny: bool) {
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
        if tiny {
            return;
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

    /// The queue: a panel that fills the right side of the window, like the sidebar on the
    /// left. Upcoming tracks can be
    /// removed (the cross on a row, or its menu), cleared, moved to the top (its menu) and
    /// reordered by dragging a row.
    pub(crate) fn queue_panel(&mut self, ui: &mut Ui) {
        let mut action: Option<(usize, RowAction)> = None;
        let mut clear = false;
        egui::Panel::right("queue")
            .exact_size(QUEUE_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new())
            .show(ui, |ui| {
                let palette = widgets::palette(ui);
                let panel = ui.max_rect();
                self.queue_rect = Some(panel);
                // The hairline is the first pixel column of the panel, on its page side.
                widgets::paint_side_panel(ui.painter(), panel, panel.left() + 0.5, &palette);
                let inner = Rect::from_min_max(
                    panel.min + vec2(QUEUE_MARGIN_LEFT, QUEUE_MARGIN.y),
                    panel.max - QUEUE_MARGIN,
                );
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                    ui.label(
                        RichText::new("Playing Next")
                            .font(font(Weight::Bold, 20.0))
                            .extra_letter_spacing(-0.2),
                    );
                    ui.add_space(12.0);
                    let upcoming: Vec<_> = self.playback.queue().upcoming().cloned().collect();
                    let current = self.playback.current().cloned();
                    match &current {
                        Some(current) => {
                            widgets::caption(ui, "Now playing");
                            ui.add_space(2.0);
                            let width = ui.available_width();
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(width, QUEUE_ROW), Sense::hover());
                            self.current_row(ui, rect, current);
                            ui.add_space(14.0);
                        }
                        None if upcoming.is_empty() => {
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
                        }
                        None => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new("Press play to start the first track.")
                                        .size(13.0)
                                        .color(palette.weak_text),
                                )
                                .wrap(),
                            );
                            ui.add_space(14.0);
                        }
                    }
                    ui.horizontal(|ui| {
                        widgets::caption(
                            ui,
                            &format!("Next up ({})", group_thousands(upcoming.len())),
                        );
                        if !upcoming.is_empty() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let button = egui::Button::new(
                                    RichText::new("Clear")
                                        .size(12.5)
                                        .color(palette.accent_text),
                                )
                                // A soft background under the pointer, none otherwise.
                                .frame_when_inactive(false);
                                if ui
                                    .add(button)
                                    .on_hover_text("Remove every track after the current one")
                                    .clicked()
                                {
                                    clear = true;
                                }
                            });
                        }
                    });
                    ui.add_space(2.0);
                    if upcoming.is_empty() {
                        let text = if self.playback.repeat() == RepeatMode::Off {
                            "This is the last track."
                        } else {
                            "The queue starts again after this track."
                        };
                        ui.label(RichText::new(text).size(13.0).color(palette.weak_text));
                        self.queue_drag = None;
                        return;
                    }
                    // The list reaches the right edge of the panel (its margin becomes padding
                    // inside it), so its scroll bar is at the panel's edge, clear of the rows.
                    let right = (panel.right() - ui.available_rect_before_wrap().right())
                        .round() as i8;
                    let reach = egui::Margin {
                        right,
                        ..egui::Margin::ZERO
                    };
                    widgets::edge_scroll(ui, reach, reach, |ui, margin| {
                        ScrollArea::vertical()
                            .id_salt("queue-list")
                            .auto_shrink([false, false])
                            .content_margin(margin)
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
                                    if let Some(row_action) = self.upcoming_row(ui, rect, offset, track)
                                    {
                                        action = Some((offset, row_action));
                                    }
                                }
                                if let Some((from, to)) = self.drag_upcoming(ui, origin, upcoming.len())
                                {
                                    action = Some((from, RowAction::MoveTo(to)));
                                }
                                if let Some((from, to)) = self.queue_drag {
                                    paint_drop_line(ui, origin, width, from, to);
                                }
                        })
                    });
                });
            });
        if clear {
            self.playback.clear_upcoming();
        }
        if let Some((offset, action)) = action {
            match action {
                RowAction::Play => self.playback.jump_ahead(offset),
                RowAction::PlayNext => self.playback.play_upcoming_next(offset),
                RowAction::Remove => {
                    self.playback.remove_upcoming(offset);
                }
                RowAction::MoveTo(to) => self.playback.move_upcoming(offset, to),
            }
        }
    }

    /// Follows the drag of an upcoming row: returns `(from, to)` when it is dropped somewhere
    /// else. `origin` is the top of the list and `count` its length.
    fn drag_upcoming(
        &mut self,
        ui: &Ui,
        origin: egui::Pos2,
        count: usize,
    ) -> Option<(usize, usize)> {
        let (from, _) = self.queue_drag?;
        let (pointer, down) =
            ui.input(|input| (input.pointer.interact_pos(), input.pointer.primary_down()));
        let target = pointer.map(|pos| {
            let row = ((pos.y - origin.y) / QUEUE_ROW).floor().max(0.0) as usize;
            row.min(count.saturating_sub(1))
        });
        if down {
            if let Some(to) = target {
                self.queue_drag = Some((from, to));
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            return None;
        }
        // Released: drop it where the pointer was last.
        let (_, to) = self.queue_drag.take()?;
        let to = target.unwrap_or(to);
        (to != from).then_some((from, to))
    }

    /// The row of the current track.
    fn current_row(&mut self, ui: &Ui, rect: Rect, track: &Track) {
        let id = Id::unique(("queue-current", &track.id));
        let label = format!("Playing: {}", track.title);
        let response = ui.interact(rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if ui.is_rect_visible(rect) {
            self.paint_queue_row(ui, rect, track, true, false, 0.0);
        }
    }

    /// A row of an upcoming track, with its cross and its menu; returns what was asked for.
    fn upcoming_row(
        &mut self,
        ui: &Ui,
        rect: Rect,
        offset: usize,
        track: &Track,
    ) -> Option<RowAction> {
        let palette = widgets::palette(ui);
        let id = Id::unique(("queue-row", offset));
        let label = format!("Up next: {}", track.title);
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if response.drag_started() {
            self.queue_drag = Some((offset, offset));
        }

        // The cross and the menu button, at the right end, over the row.
        let remove_rect = Rect::from_center_size(
            pos2(rect.right() - 16.0, rect.center().y),
            Vec2::splat(26.0),
        );
        let more_rect = Rect::from_center_size(
            pos2(rect.right() - 44.0, rect.center().y),
            Vec2::splat(26.0),
        );
        let remove = ui.interact(remove_rect, id.with("remove"), Sense::click());
        let remove_label = format!("Remove {} from the queue", track.title);
        remove.widget_info(|| WidgetInfo::labeled(Role::Button, true, &remove_label));
        let remove = remove.on_hover_text("Remove from the queue");
        widgets::hand_on_hover(&remove);
        let more = ui.interact(more_rect, id.with("more"), Sense::click());
        let more_label = format!("Queue options for {}", track.title);
        more.widget_info(|| WidgetInfo::labeled(Role::Button, true, &more_label));
        let more = more.on_hover_text("More");
        widgets::hand_on_hover(&more);

        let menu = |ui: &mut Ui| {
            let mut chosen = None;
            if widgets::menu_item(ui, "Play Now").clicked() {
                chosen = Some(RowAction::Play);
            }
            if offset > 0 && widgets::menu_item(ui, "Play Next").clicked() {
                chosen = Some(RowAction::PlayNext);
            }
            widgets::menu_separator(ui);
            if widgets::menu_item(ui, "Remove from Queue").clicked() {
                chosen = Some(RowAction::Remove);
            }
            chosen
        };
        let mut action = Popup::menu(&more).show(menu).and_then(|shown| shown.inner);
        if let Some(shown) = Popup::context_menu(&response).show(menu) {
            action = action.or(shown.inner);
        }
        let menu_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&more))
            || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
        if remove.clicked() {
            action = Some(RowAction::Remove);
        } else if response.double_clicked() {
            action = Some(RowAction::Play);
        }

        if ui.is_rect_visible(rect) {
            let hovered = response.hovered() || remove.hovered() || more.hovered() || menu_open;
            let dragged = self.queue_drag.is_some_and(|(from, _)| from == offset);
            if hovered && !dragged {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), palette.hover);
            }
            let room = if hovered { 64.0 } else { 0.0 };
            self.paint_queue_row(ui, rect, track, false, hovered || dragged, room);
            if hovered && !dragged {
                let painter = ui.painter();
                for (button, icon) in [(&remove, Icon::Close), (&more, Icon::More)] {
                    let highlighted = button.hovered() || (icon == Icon::More && menu_open);
                    if highlighted {
                        painter.circle_filled(button.rect.center(), 13.0, palette.raised2);
                    }
                    let colour = if button.hovered() {
                        palette.text
                    } else {
                        palette.weak_text
                    };
                    widgets::paint_icon(
                        painter,
                        Rect::from_center_size(button.rect.center(), Vec2::splat(16.0)),
                        icon,
                        colour,
                    );
                }
            }
            if dragged {
                ui.painter().rect_stroke(
                    rect.shrink(1.0),
                    CornerRadius::same(8),
                    Stroke::new(1.0, palette.accent_text.gamma_multiply(0.6)),
                    StrokeKind::Inside,
                );
            }
        }
        action
    }

    /// Paints a queue row: the cover, the title and the artist. `room` is kept free at the
    /// right end (for the buttons).
    fn paint_queue_row(
        &mut self,
        ui: &Ui,
        rect: Rect,
        track: &Track,
        current: bool,
        hovered: bool,
        room: f32,
    ) {
        let palette = widgets::palette(ui);
        let thumb = Rect::from_min_size(rect.left_top() + vec2(6.0, 7.0), Vec2::splat(40.0));
        let key = format!("track:{}", track.id);
        let cover = self.covers.get(&key, || track_cover_request(track));
        widgets::paint_cover(ui, thumb, cover, 6);
        let painter = ui.painter();
        let left = thumb.right() + 12.0;
        let width = rect.right() - left - 8.0 - room;
        if !current && !hovered {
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
    }
}

/// What a row of the queue asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAction {
    /// Play it now.
    Play,
    /// Move it to the top of the queue.
    PlayNext,
    Remove,
    /// Move it to this place (counted from the first upcoming track).
    MoveTo(usize),
}

/// Paints where a dragged row would go: a line above or below the row at `to`.
fn paint_drop_line(ui: &Ui, origin: egui::Pos2, width: f32, from: usize, to: usize) {
    if from == to {
        return;
    }
    let palette = widgets::palette(ui);
    let row = if to > from { to + 1 } else { to };
    let y = origin.y + row as f32 * QUEUE_ROW;
    ui.painter().hline(
        (origin.x + 4.0)..=(origin.x + width - 4.0),
        y,
        Stroke::new(2.0, palette.accent_text),
    );
}
