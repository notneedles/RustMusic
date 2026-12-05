//! The pages of the main area, the sidebar, the welcome screen and the small windows.
//! Long lists and grids only draw what is visible.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, Response,
    RichText, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo, load::SizedTexture, pos2, vec2,
};
use rustmusic_core::models::{Album, Artist, Track};

use crate::app::{LibraryView, ListId, Page, PlayerApp};
use crate::bar::BAR_SPACE;
use crate::covers::CoverRequest;
use crate::formats::{self, count, format_duration, format_total, group_thousands};
use crate::settings::Theme;
use crate::theme::{CARD_RADIUS, PAGE_MARGIN, Palette, Weight, font};
use crate::views::{TrackColumn, track_artist};
use crate::widgets::{self, Icon, IconLook};

/// Height of a track row.
const ROW_HEIGHT: f32 = 44.0;
/// Height of a two-line row (search results, queue, artists).
const TALL_ROW_HEIGHT: f32 = 56.0;
/// Most results of each kind shown by the search page.
const SEARCH_ARTISTS: usize = 8;
const SEARCH_ALBUMS: usize = 12;
const SEARCH_TRACKS: usize = 100;

/// The layout of a grid of album cards.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    pub columns: usize,
    pub card: f32,
    pub gap: f32,
    pub row_height: f32,
    pub rows: usize,
}

impl Grid {
    pub fn new(width: f32, count: usize) -> Self {
        let gap = 22.0;
        let min_card = 168.0;
        let columns = (((width + gap) / (min_card + gap)).floor() as usize).max(1);
        let card = ((width - gap * (columns as f32 - 1.0)) / columns as f32).clamp(80.0, 250.0);
        Self {
            columns,
            card,
            gap,
            row_height: card + 60.0 + gap,
            rows: count.div_ceil(columns),
        }
    }

    pub fn height(&self) -> f32 {
        (self.rows as f32 * self.row_height - self.gap).max(0.0)
    }

    /// The rows that intersect `top..bottom` (relative to the top of the grid).
    pub fn visible_rows(&self, top: f32, bottom: f32) -> Range<usize> {
        let first = (top / self.row_height).floor().max(0.0) as usize;
        let last = ((bottom / self.row_height).ceil().max(0.0) as usize).min(self.rows);
        first.min(last)..last
    }

    pub fn card_rect(&self, origin: egui::Pos2, index: usize) -> Rect {
        let (row, column) = (index / self.columns, index % self.columns);
        let min = origin
            + vec2(
                column as f32 * (self.card + self.gap),
                row as f32 * self.row_height,
            );
        Rect::from_min_size(min, vec2(self.card, self.card + 60.0))
    }
}

/// Rows of a list that intersect `top..bottom`.
fn visible_rows(top: f32, bottom: f32, row_height: f32, total: usize) -> Range<usize> {
    let first = (top / row_height).floor().max(0.0) as usize;
    let last = ((bottom / row_height).ceil().max(0.0) as usize).min(total);
    first.min(last)..last
}

/// What to find the cover of an album with.
pub fn album_cover_request(album: &Album) -> CoverRequest {
    CoverRequest {
        key: album.id.clone(),
        file: album
            .tracks
            .first()
            .map(|track| Path::new(&track.path).to_path_buf())
            .unwrap_or_default(),
        artist: Some(album.artist.clone()),
        album: Some(album.name.clone()),
    }
}

/// What to find the cover of a single track with.
pub fn track_cover_request(track: &Track) -> CoverRequest {
    CoverRequest {
        key: format!("track:{}", track.id),
        file: Path::new(&track.path).to_path_buf(),
        artist: track.album_artist.clone().or_else(|| track.artist.clone()),
        album: track.album.clone(),
    }
}

/// A colour for an artist's avatar, always the same for a name.
fn avatar_colour(name: &str) -> Color32 {
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let hue = (hash % 360) as f32 / 360.0;
    egui::ecolor::Hsva::new(hue, 0.38, 0.62, 1.0).into()
}

/// The first letter of a name, for an avatar.
fn initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_owned())
}

fn paint_avatar(ui: &Ui, center: egui::Pos2, radius: f32, name: &str) {
    let painter = ui.painter();
    painter.circle_filled(center, radius, avatar_colour(name));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initial(name),
        FontId::proportional(radius * 0.9),
        Color32::from_rgb(0x15, 0x15, 0x18),
    );
}

/// A clickable full-width row at `rect`, named `label`; the caller paints it. Hover and
/// selection are rounded fills.
fn row_at(ui: &Ui, rect: Rect, id: Id, label: &str, selected: bool) -> Response {
    let palette = widgets::palette(ui);
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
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
    response
}

/// Which columns a track row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
    /// Number, title (and artist when it is not the album's), duration.
    Album,
    /// Title, artist, album, duration.
    Table,
    /// Title over artist and album, duration.
    Simple,
}

/// The x ranges of the tracks table columns inside a row of width `width`.
fn table_columns(width: f32) -> [(f32, f32); 4] {
    let pad = 14.0;
    let duration_width = 72.0;
    let rest = (width - duration_width - pad * 2.0).max(60.0);
    let title = rest * 0.4;
    let artist = rest * 0.29;
    let album = rest - title - artist;
    let x0 = pad;
    [
        (x0, x0 + title - 12.0),
        (x0 + title, x0 + title + artist - 12.0),
        (x0 + title + artist, x0 + title + artist + album - 12.0),
        (x0 + rest, x0 + rest + duration_width),
    ]
}

/// A large page title (bold, display size, slightly tight).
fn page_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(font(Weight::Display, 32.0))
            .extra_letter_spacing(-0.4),
    );
}

impl PlayerApp {
    // ----- Welcome -----

    pub(crate) fn welcome(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let mut choose = false;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(palette.background))
            .show(ui, |ui| {
                let top = ((ui.available_height() - 420.0) / 2.0).max(24.0);
                ui.add_space(top);
                ui.vertical_centered(|ui| {
                    if let Some(icon) = &self.icon {
                        ui.add(
                            egui::Image::from_texture(SizedTexture::from_handle(icon))
                                .fit_to_exact_size(Vec2::splat(132.0)),
                        );
                    }
                    ui.add_space(22.0);
                    ui.label(
                        RichText::new("Welcome to RustMusic")
                            .font(font(Weight::Display, 34.0))
                            .extra_letter_spacing(-0.5),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Choose the folder that holds your music, and RustMusic will show your albums and play them.",
                        )
                        .size(16.0)
                        .color(palette.weak_text),
                    );
                    ui.add_space(30.0);
                    if widgets::pill_button(
                        ui,
                        Some(Icon::Folder),
                        "Choose music folder…",
                        "Choose music folder…",
                        true,
                    )
                    .clicked()
                    {
                        choose = true;
                    }
                    if let Some(message) = &self.welcome_message {
                        ui.add_space(18.0);
                        ui.label(RichText::new(message).color(palette.warning));
                    }
                });
            });
        if choose {
            self.choose_folder();
        }
    }

    // ----- Sidebar -----

    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let mut open: Option<Page> = None;
        let mut show_skipped = false;
        egui::Panel::left("sidebar")
            .exact_size(240.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().vline(
                    full.right() + 14.0 - 0.5,
                    (full.top() - 18.0)..=(full.bottom() + 18.0),
                    egui::Stroke::new(1.0, palette.separator),
                );
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if let Some(icon) = &self.icon {
                        ui.add(
                            egui::Image::from_texture(SizedTexture::from_handle(icon))
                                .fit_to_exact_size(Vec2::splat(30.0)),
                        );
                    }
                    ui.label(RichText::new("RustMusic").font(font(Weight::Bold, 19.0)));
                });
                ui.add_space(16.0);
                self.search_field(ui);
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    widgets::caption(ui, "Library");
                });
                ui.add_space(4.0);
                let library = self.library.clone();
                let counts = library.as_ref().map(|library| {
                    let lib = &library.loaded.library;
                    (lib.albums.len(), lib.artists.len(), lib.tracks.len())
                });
                let items = [
                    (Icon::Albums, "Albums", Page::Albums, counts.map(|c| c.0)),
                    (Icon::Artists, "Artists", Page::Artists, counts.map(|c| c.1)),
                    (Icon::Tracks, "Tracks", Page::Tracks, counts.map(|c| c.2)),
                ];
                // While search results are shown, no page is highlighted.
                let searching = !self.search.trim().is_empty() && self.page.is_list();
                for (icon, label, page, number) in items {
                    let selected = !searching
                        && (self.page == page
                            || (page == Page::Albums && matches!(self.page, Page::Album(_)))
                            || (page == Page::Artists && matches!(self.page, Page::Artist(_))));
                    let detail = number.map(group_thousands);
                    if nav_item(ui, icon, label, detail.as_deref(), selected).clicked() {
                        open = Some(page);
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if nav_item(
                        ui,
                        Icon::Settings,
                        "Settings",
                        None,
                        self.page == Page::Settings,
                    )
                    .clicked()
                    {
                        open = Some(Page::Settings);
                    }
                    ui.add_space(12.0);
                    if let Some(library) = &library {
                        let skipped = library.loaded.skipped.len();
                        if skipped > 0 {
                            let text =
                                count(skipped, "file could not be read", "files could not be read");
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(text)
                                            .size(12.0)
                                            .color(palette.weak_text)
                                            .underline(),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_text("Show the files that could not be read")
                                .clicked()
                            {
                                show_skipped = true;
                            }
                        }
                    }
                    if let Some((done, total)) = self.progress {
                        let fraction = if total == 0 {
                            0.0
                        } else {
                            done as f32 / total as f32
                        };
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .desired_height(4.0)
                                .fill(palette.accent)
                                .corner_radius(CornerRadius::same(2))
                                .animate(false),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Scanning: {} of {} files",
                                group_thousands(done),
                                group_thousands(total)
                            ))
                            .size(12.0)
                            .color(palette.weak_text),
                        );
                    } else if self.loader.is_some() {
                        ui.label(
                            RichText::new("Looking for music…")
                                .size(12.0)
                                .color(palette.weak_text),
                        );
                    } else if let Some((albums, _, tracks)) = counts {
                        ui.label(
                            RichText::new(format!(
                                "{} in {}",
                                count(tracks, "track", "tracks"),
                                count(albums, "album", "albums")
                            ))
                            .size(12.0)
                            .color(palette.weak_text),
                        );
                    }
                });
            });
        if let Some(page) = open {
            self.search.clear();
            self.open_root(page);
        }
        if show_skipped {
            self.show_skipped = true;
        }
    }

    /// The search field at the top of the sidebar: a rounded field with a magnifier.
    fn search_field(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        // On the light sidebar the field is white, on the dark one a raised grey.
        let fill = if ui.visuals().dark_mode {
            palette.raised
        } else {
            palette.background
        };
        let frame = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 0));
        let mut changed = false;
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                widgets::paint_icon(ui.painter(), icon, Icon::Search, palette.weak_text);
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(Id::unique("search"))
                        .hint_text("Search")
                        // The text is centred vertically in the space inside this margin.
                        // Inter's letters sit high in their line box, so a top margin moves
                        // that space down until the letters are centred on the field and the
                        // magnifier. (With a custom frame, `TextEdit::margin` is ignored: the
                        // margin belongs to the frame.)
                        .frame(egui::Frame::NONE.inner_margin(Margin {
                            left: 4,
                            right: 4,
                            top: 14,
                            bottom: 0,
                        }))
                        .desired_width(ui.available_width())
                        .min_size(vec2(0.0, 32.0)),
                );
                if self.focus_search {
                    search.request_focus();
                    self.focus_search = false;
                }
                changed = search.changed();
            });
        });
        if changed && !self.page.is_list() && !self.search.trim().is_empty() {
            // Typing on another page goes back to the lists to show the results.
            self.page = Page::Albums;
            self.history.clear();
        }
    }

    // ----- Main area -----

    pub(crate) fn main_area(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.background)
                    .inner_margin(Margin::symmetric(PAGE_MARGIN, 18)),
            )
            .show(ui, |ui| {
                // The album page paints the colour of its cover behind its header.
                if let Page::Album(id) = &self.page
                    && let Some(colour) = self.covers.colour(id)
                    && self.search.trim().is_empty()
                {
                    paint_header_gradient(ui, colour);
                }
                self.top_bar(ui);
                ui.add_space(8.0);
                let Some(library) = self.library.clone() else {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Reading your music folder…")
                                .size(17.0)
                                .color(palette.weak_text),
                        );
                    });
                    return;
                };
                let searching = !self.search.trim().is_empty() && self.page.is_list();
                if searching {
                    self.search_page(ui, &library);
                    return;
                }
                match self.page.clone() {
                    Page::Albums => self.albums_page(ui, &library),
                    Page::Artists => self.artists_page(ui, &library),
                    Page::Tracks => self.tracks_page(ui, &library),
                    Page::Settings => self.settings_page(ui, &library),
                    Page::Album(id) => self.album_page(ui, &library, &id),
                    Page::Artist(id) => self.artist_page(ui, &library, &id),
                }
            });
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let searching = !self.search.trim().is_empty() && self.page.is_list();
        let title = if searching {
            "Search"
        } else {
            match self.page {
                Page::Albums => "Albums",
                Page::Artists => "Artists",
                Page::Tracks => "Tracks",
                Page::Settings => "Settings",
                Page::Album(_) | Page::Artist(_) => "",
            }
        };
        let mut back = false;
        let mut rescan = false;
        ui.horizontal(|ui| {
            ui.set_min_height(44.0);
            if !self.history.is_empty()
                && widgets::icon_button(ui, Icon::Back, "Back", 34.0, IconLook::Strong).clicked()
            {
                back = true;
            }
            if !title.is_empty() {
                page_title(ui, title);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let scanning = self.loader.is_some();
                ui.add_enabled_ui(!scanning, |ui| {
                    if widgets::icon_button(
                        ui,
                        Icon::Rescan,
                        "Rescan the music folder",
                        34.0,
                        IconLook::Plain,
                    )
                    .clicked()
                    {
                        rescan = true;
                    }
                });
            });
        });
        if back {
            self.back();
        }
        if rescan {
            self.rescan();
        }
    }

    // ----- Albums -----

    fn albums_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let albums: Vec<&Album> = library.loaded.library.albums.iter().collect();
        if albums.is_empty() {
            empty_message(
                ui,
                "No albums yet. Albums appear when your files carry album tags.",
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("albums-grid")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let grid = Grid::new(ui.available_width(), albums.len());
                ui.set_height(grid.height() + 24.0);
                let origin = ui.max_rect().min + vec2(0.0, 8.0);
                let rows = grid.visible_rows(viewport.min.y, viewport.max.y);
                self.album_cards(ui, &albums, origin, &grid, rows);
            });
    }

    /// Draws the cards of `rows` of a grid whose top left corner is `origin`.
    fn album_cards(
        &mut self,
        ui: &mut Ui,
        albums: &[&Album],
        origin: egui::Pos2,
        grid: &Grid,
        rows: Range<usize>,
    ) {
        let first = rows.start * grid.columns;
        let last = (rows.end * grid.columns).min(albums.len());
        for index in first..last {
            let Some(album) = albums.get(index) else {
                continue;
            };
            let rect = grid.card_rect(origin, index);
            match self.album_card(ui, rect, album) {
                CardAction::None => {}
                CardAction::Open => self.open(Page::Album(album.id.clone())),
                CardAction::Play => self.play_from(&ListId::Album(album.id.clone()), 0),
            }
        }
    }

    fn album_card(&mut self, ui: &mut Ui, rect: Rect, album: &Album) -> CardAction {
        let palette = widgets::palette(ui);
        let id = Id::unique(("album-card", &album.id));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &album.name));
        let cover_rect = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
        let play_rect = Rect::from_center_size(
            cover_rect.left_bottom() + vec2(30.0, -30.0),
            Vec2::splat(40.0),
        );
        let play = ui.interact(play_rect, id.with("play"), Sense::click());
        let play_label = format!("Play {}", album.name);
        play.widget_info(|| WidgetInfo::labeled(Role::Button, true, &play_label));
        if !ui.is_rect_visible(rect) {
            return CardAction::None;
        }
        let cover = self.covers.get(&album.id, || album_cover_request(album));
        widgets::paint_cover(ui, cover_rect, cover, CARD_RADIUS);
        let hovered = response.hovered() || play.hovered();
        let painter = ui.painter();
        if hovered {
            painter.rect_filled(
                cover_rect,
                CornerRadius::same(CARD_RADIUS),
                Color32::from_black_alpha(40),
            );
            let fill = if play.hovered() {
                Color32::from_black_alpha(200)
            } else {
                Color32::from_black_alpha(150)
            };
            painter.circle_filled(play_rect.center(), 20.0, fill);
            let icon =
                Rect::from_center_size(play_rect.center() + vec2(1.0, 0.0), Vec2::splat(18.0));
            widgets::paint_icon(painter, icon, Icon::Play, Color32::WHITE);
        }
        let text_top = cover_rect.bottom() + 9.0;
        let height = widgets::paint_line(
            painter,
            pos2(rect.left() + 1.0, text_top),
            &album.name,
            font(Weight::Medium, 14.5),
            palette.text,
            rect.width() - 2.0,
        );
        let subtitle = match album.year {
            Some(year) => format!("{} · {year}", album.artist),
            None => album.artist.clone(),
        };
        widgets::paint_line(
            painter,
            pos2(rect.left() + 1.0, text_top + height + 2.0),
            &subtitle,
            font(Weight::Regular, 13.0),
            palette.weak_text,
            rect.width() - 2.0,
        );
        if play.clicked() {
            CardAction::Play
        } else if response.clicked() {
            CardAction::Open
        } else {
            CardAction::None
        }
    }

    fn album_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>, id: &str) {
        let palette = widgets::palette(ui);
        let Some(album) = library.album(id) else {
            empty_message(ui, "This album is no longer in the library.");
            return;
        };
        let list = ListId::Album(album.id.clone());
        let mut play = false;
        let mut shuffle = false;
        let mut open_artist = None;
        ScrollArea::vertical()
            .id_salt(("album-page", id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(240.0), Sense::hover());
                    let cover = self.covers.get(&album.id, || album_cover_request(album));
                    widgets::paint_cover(ui, rect, cover, 10);
                    ui.add_space(22.0);
                    ui.vertical(|ui| {
                        ui.add_space(56.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(formats::visual_order(&album.name))
                                    .font(font(Weight::Display, 32.0))
                                    .extra_letter_spacing(-0.4),
                            )
                            .wrap(),
                        );
                        let artist = ui.add(egui::Link::new(
                            RichText::new(formats::visual_order(&album.artist))
                                .font(font(Weight::Medium, 20.0))
                                .color(palette.accent_text),
                        ));
                        if artist.clicked() {
                            open_artist = library
                                .artist_named(&album.artist)
                                .map(|artist| artist.id.clone());
                        }
                        ui.add_space(2.0);
                        let mut details = Vec::new();
                        if let Some(year) = album.year {
                            details.push(year.to_string());
                        }
                        details.push(count(album.track_count, "track", "tracks"));
                        if album.duration_ms > 0 {
                            details.push(format_total(album.duration_ms));
                        }
                        ui.label(
                            RichText::new(details.join(" · "))
                                .size(13.0)
                                .color(palette.weak_text),
                        );
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            if widgets::pill_button(
                                ui,
                                Some(Icon::Play),
                                "Play",
                                "Play album",
                                true,
                            )
                            .clicked()
                            {
                                play = true;
                            }
                            if widgets::pill_button(
                                ui,
                                Some(Icon::Shuffle),
                                "Shuffle",
                                "Shuffle album",
                                false,
                            )
                            .clicked()
                            {
                                shuffle = true;
                            }
                        });
                    });
                });
                ui.add_space(26.0);
                for (index, track) in album.tracks.iter().enumerate() {
                    let width = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
                    self.track_row(
                        ui,
                        rect,
                        &list,
                        index,
                        track,
                        RowKind::Album,
                        Some(album.artist.as_str()),
                    );
                }
                ui.add_space(24.0);
            });
        if play {
            self.play_from(&list, 0);
        }
        if shuffle {
            self.play_shuffled(&list);
        }
        if let Some(artist) = open_artist {
            self.open(Page::Artist(artist));
        }
    }

    // ----- Tracks -----

    /// Draws a track row in `rect` and handles its clicks.
    #[allow(clippy::too_many_arguments)]
    fn track_row(
        &mut self,
        ui: &Ui,
        rect: Rect,
        list: &ListId,
        index: usize,
        track: &Track,
        kind: RowKind,
        album_artist: Option<&str>,
    ) {
        let palette = widgets::palette(ui);
        let id = Id::unique(("track-row", list_tag(list), index));
        let selected = self.is_selected(list, index);
        let response = row_at(ui, rect, id, &track.title, selected);
        let playable = formats::is_playable(&track.format);
        let response = if playable {
            response
        } else {
            response.on_hover_text(formats::unplayable_hint(&track.format))
        };
        if response.double_clicked() {
            self.play_from(list, index);
        } else if response.clicked() {
            self.select(list, index);
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        let current = self
            .playback
            .current()
            .is_some_and(|playing| playing.path == track.path);
        let (title_colour, other_colour) = if !playable {
            (palette.faint_text, palette.faint_text)
        } else if current {
            (palette.accent_text, palette.weak_text)
        } else {
            (palette.text, palette.weak_text)
        };
        let painter = ui.painter();
        let hairline_inset = match kind {
            RowKind::Album => 52.0,
            RowKind::Table | RowKind::Simple => 14.0,
        };
        if !response.hovered() && !selected {
            widgets::row_hairline(painter, rect, hairline_inset, &palette);
        }
        let body = font(Weight::Regular, 14.5);
        let small = font(Weight::Regular, 13.0);
        let duration = track.duration_ms.map(format_duration).unwrap_or_default();
        painter.text(
            pos2(rect.right() - 14.0, rect.center().y),
            Align2::RIGHT_CENTER,
            duration,
            small.clone(),
            other_colour,
        );
        let text_right = rect.right() - 80.0;
        match kind {
            RowKind::Album => {
                let number_rect = Rect::from_center_size(
                    pos2(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(14.0),
                );
                if current {
                    let icon = if self.playback.is_playing() {
                        Icon::Volume
                    } else {
                        Icon::Pause
                    };
                    widgets::paint_icon(painter, number_rect, icon, palette.accent_text);
                } else {
                    let number = track
                        .track_number
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    painter.text(
                        number_rect.center(),
                        Align2::CENTER_CENTER,
                        number,
                        small.clone(),
                        palette.weak_text,
                    );
                }
                let left = rect.left() + 52.0;
                let artist = track
                    .artist
                    .as_deref()
                    .filter(|artist| Some(*artist) != album_artist);
                match artist {
                    Some(artist) => {
                        let y = rect.top() + 5.0;
                        let h = widgets::paint_line(
                            painter,
                            pos2(left, y),
                            &track.title,
                            body,
                            title_colour,
                            text_right - left,
                        );
                        widgets::paint_line(
                            painter,
                            pos2(left, y + h),
                            artist,
                            small,
                            other_colour,
                            text_right - left,
                        );
                    }
                    None => {
                        let galley = widgets::one_line(
                            painter,
                            &track.title,
                            body,
                            title_colour,
                            text_right - left,
                        );
                        let y = rect.center().y - galley.size().y / 2.0;
                        painter.galley(pos2(left, y), galley, title_colour);
                    }
                }
            }
            RowKind::Table => {
                let columns = table_columns(rect.width());
                let texts = [
                    (track.title.as_str(), title_colour),
                    (track_artist(track), other_colour),
                    (track.album.as_deref().unwrap_or(""), other_colour),
                ];
                for ((text, colour), (from, to)) in texts.into_iter().zip(columns) {
                    let galley = widgets::one_line(painter, text, body.clone(), colour, to - from);
                    let y = rect.center().y - galley.size().y / 2.0;
                    painter.galley(pos2(rect.left() + from, y), galley, colour);
                }
            }
            RowKind::Simple => {
                let left = rect.left() + 14.0;
                let y = rect.top() + 8.0;
                let h = widgets::paint_line(
                    painter,
                    pos2(left, y),
                    &track.title,
                    body,
                    title_colour,
                    text_right - left,
                );
                let mut subtitle = track_artist(track).to_owned();
                if let Some(album) = &track.album {
                    if !subtitle.is_empty() {
                        subtitle.push_str(" · ");
                    }
                    subtitle.push_str(album);
                }
                widgets::paint_line(
                    painter,
                    pos2(left, y + h + 2.0),
                    &subtitle,
                    small,
                    other_colour,
                    text_right - left,
                );
            }
        }
    }

    fn tracks_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let palette = widgets::palette(ui);
        let tracks = library.tracks();
        if tracks.is_empty() {
            empty_message(ui, "No tracks yet.");
            return;
        }
        // The header: a click on a column sorts by it, a second click reverses.
        let width = ui.available_width();
        let (header, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
        let columns = table_columns(width - 12.0);
        for (column, (from, to)) in TrackColumn::ALL.into_iter().zip(columns) {
            let rect = Rect::from_x_y_ranges(
                header.left() + from - 6.0..=header.left() + to + 6.0,
                header.y_range(),
            );
            let label = format!("Sort by {}", column.label().to_lowercase());
            let response = ui.interact(rect, Id::unique(("sort", column.label())), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
            let active = self.track_sort.column == column;
            let colour = if active || response.hovered() {
                palette.text
            } else {
                palette.weak_text
            };
            let painter = ui.painter();
            let (anchor, x) = if column == TrackColumn::Duration {
                (Align2::RIGHT_CENTER, header.left() + to)
            } else {
                (Align2::LEFT_CENTER, header.left() + from)
            };
            let mut job = egui::text::LayoutJob::default();
            job.append(
                &column.label().to_uppercase(),
                0.0,
                egui::text::TextFormat {
                    font_id: font(Weight::Semibold, 11.0),
                    extra_letter_spacing: 0.7,
                    color: colour,
                    ..Default::default()
                },
            );
            let galley = painter.layout_job(job);
            let text_rect = anchor.anchor_size(pos2(x, header.center().y), galley.size());
            painter.galley(text_rect.min, galley, colour);
            if active {
                let arrow_x = if column == TrackColumn::Duration {
                    text_rect.left() - 12.0
                } else {
                    text_rect.right() + 6.0
                };
                let arrow =
                    Rect::from_min_size(pos2(arrow_x, header.center().y - 3.5), vec2(7.0, 7.0));
                let points = if self.track_sort.ascending {
                    vec![
                        arrow.center_top(),
                        arrow.right_bottom(),
                        arrow.left_bottom(),
                    ]
                } else {
                    vec![arrow.left_top(), arrow.right_top(), arrow.center_bottom()]
                };
                painter.add(egui::Shape::convex_polygon(
                    points,
                    palette.accent_text,
                    egui::Stroke::NONE,
                ));
            }
            if response.clicked() {
                self.track_sort = self.track_sort.clicked(column);
            }
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            egui::Stroke::new(1.0, palette.separator),
        );
        ui.add_space(2.0);

        let order = self.sorted_tracks();
        let list = ListId::AllTracks;
        ScrollArea::vertical()
            .id_salt("tracks-table")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(ROW_HEIGHT * order.len() as f32);
                let origin = ui.max_rect().min;
                let row_width = ui.available_width();
                for position in
                    visible_rows(viewport.min.y, viewport.max.y, ROW_HEIGHT, order.len())
                {
                    let Some(track) = order.get(position).and_then(|&index| tracks.get(index))
                    else {
                        continue;
                    };
                    let rect = Rect::from_min_size(
                        origin + vec2(0.0, position as f32 * ROW_HEIGHT),
                        vec2(row_width, ROW_HEIGHT),
                    );
                    self.track_row(ui, rect, &list, position, track, RowKind::Table, None);
                }
            });
    }

    // ----- Artists -----

    fn artists_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let artists = &library.loaded.library.artists;
        if artists.is_empty() {
            empty_message(
                ui,
                "No artists yet. Artists appear when your files carry artist tags.",
            );
            return;
        }
        let mut open = None;
        ScrollArea::vertical()
            .id_salt("artists-list")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(TALL_ROW_HEIGHT * artists.len() as f32);
                let origin = ui.max_rect().min;
                let width = ui.available_width();
                for index in visible_rows(
                    viewport.min.y,
                    viewport.max.y,
                    TALL_ROW_HEIGHT,
                    artists.len(),
                ) {
                    let Some(artist) = artists.get(index) else {
                        continue;
                    };
                    let rect = Rect::from_min_size(
                        origin + vec2(0.0, index as f32 * TALL_ROW_HEIGHT),
                        vec2(width, TALL_ROW_HEIGHT),
                    );
                    if artist_row(ui, rect, artist).clicked() {
                        open = Some(artist.id.clone());
                    }
                }
            });
        if let Some(id) = open {
            self.open(Page::Artist(id));
        }
    }

    fn artist_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>, id: &str) {
        let palette = widgets::palette(ui);
        let Some(artist) = library.artist(id) else {
            empty_message(ui, "This artist is no longer in the library.");
            return;
        };
        let mut play = false;
        ScrollArea::vertical()
            .id_salt(("artist-page", id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(160.0), Sense::hover());
                    paint_avatar(ui, rect.center(), 80.0, &artist.name);
                    ui.add_space(22.0);
                    ui.vertical(|ui| {
                        ui.add_space(30.0);
                        widgets::caption(ui, "Artist");
                        ui.add(
                            egui::Label::new(
                                RichText::new(formats::visual_order(&artist.name))
                                    .font(font(Weight::Display, 32.0))
                                    .extra_letter_spacing(-0.4),
                            )
                            .wrap(),
                        );
                        let tracks = artist
                            .albums
                            .iter()
                            .map(|album| album.track_count)
                            .sum::<usize>()
                            + artist.loose_tracks.len();
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                count(artist.album_count, "album", "albums"),
                                count(tracks, "track", "tracks")
                            ))
                            .size(13.0)
                            .color(palette.weak_text),
                        );
                        ui.add_space(14.0);
                        if widgets::pill_button(ui, Some(Icon::Play), "Play", "Play all", true)
                            .clicked()
                        {
                            play = true;
                        }
                    });
                });
                if !artist.albums.is_empty() {
                    ui.add_space(28.0);
                    section_title(ui, "Albums");
                    let albums: Vec<&Album> = artist.albums.iter().collect();
                    let grid = Grid::new(ui.available_width(), albums.len());
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), grid.height()),
                        Sense::hover(),
                    );
                    self.album_cards(ui, &albums, rect.min, &grid, 0..grid.rows);
                }
                if !artist.loose_tracks.is_empty() {
                    ui.add_space(28.0);
                    section_title(ui, "Tracks without an album");
                    let list = ListId::ArtistLoose(artist.id.clone());
                    for (index, track) in artist.loose_tracks.iter().enumerate() {
                        let width = ui.available_width();
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, TALL_ROW_HEIGHT), Sense::hover());
                        self.track_row(ui, rect, &list, index, track, RowKind::Simple, None);
                    }
                }
                ui.add_space(24.0);
            });
        if play {
            self.play_from(&ListId::Artist(artist.id.clone()), 0);
        }
    }

    // ----- Search -----

    fn search_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let palette = widgets::palette(ui);
        let Some(result) = self.search_result() else {
            return;
        };
        if result.tracks.is_empty() && result.albums.is_empty() && result.artists.is_empty() {
            empty_message(ui, &format!("Nothing matches “{}”.", self.search.trim()));
            return;
        }
        let mut open = None;
        ScrollArea::vertical()
            .id_salt("search-results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !result.artists.is_empty() {
                    section_title(ui, &format!("Artists ({})", result.artists.len()));
                    for artist in result.artists.iter().take(SEARCH_ARTISTS) {
                        let width = ui.available_width();
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, TALL_ROW_HEIGHT), Sense::hover());
                        if artist_row(ui, rect, artist).clicked() {
                            open = Some(Page::Artist(artist.id.clone()));
                        }
                    }
                    ui.add_space(22.0);
                }
                if !result.albums.is_empty() {
                    section_title(ui, &format!("Albums ({})", result.albums.len()));
                    // The albums of the library, so that their covers are shared with the grid.
                    let albums: Vec<&Album> = result
                        .albums
                        .iter()
                        .take(SEARCH_ALBUMS)
                        .filter_map(|album| library.album(&album.id))
                        .collect();
                    let grid = Grid::new(ui.available_width(), albums.len());
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), grid.height()),
                        Sense::hover(),
                    );
                    self.album_cards(ui, &albums, rect.min, &grid, 0..grid.rows);
                    ui.add_space(22.0);
                }
                if !result.tracks.is_empty() {
                    section_title(ui, &format!("Tracks ({})", result.tracks.len()));
                    for (index, track) in result.tracks.iter().take(SEARCH_TRACKS).enumerate() {
                        let width = ui.available_width();
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, TALL_ROW_HEIGHT), Sense::hover());
                        self.track_row(
                            ui,
                            rect,
                            &ListId::Search,
                            index,
                            track,
                            RowKind::Simple,
                            None,
                        );
                    }
                    if result.tracks.len() > SEARCH_TRACKS {
                        ui.label(
                            RichText::new(format!(
                                "Showing the first {SEARCH_TRACKS} of {} tracks.",
                                group_thousands(result.tracks.len())
                            ))
                            .color(palette.weak_text),
                        );
                    }
                }
                ui.add_space(24.0);
            });
        if let Some(page) = open {
            self.open(page);
        }
    }

    // ----- Settings -----

    fn settings_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let palette = widgets::palette(ui);
        let mut change_folder = false;
        let mut rescan = false;
        let mut online = self.settings.online;
        let mut theme = self.settings.theme;
        let mut show_skipped = false;
        ScrollArea::vertical()
            .id_salt("settings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(680.0);
                ui.add_space(6.0);
                settings_group(ui, &palette, "Music folder", |ui| {
                    let folder = self.settings.music_folder.as_ref().map_or_else(
                        || "None chosen".to_owned(),
                        |path| path.display().to_string(),
                    );
                    ui.label(RichText::new(folder).font(font(Weight::Medium, 14.5)));
                    let lib = &library.loaded.library;
                    ui.label(
                        RichText::new(format!(
                            "{} in {} by {}",
                            count(lib.tracks.len(), "track", "tracks"),
                            count(lib.albums.len(), "album", "albums"),
                            count(lib.artists.len(), "artist", "artists")
                        ))
                        .size(13.0)
                        .color(palette.weak_text),
                    );
                    let skipped = library.loaded.skipped.len();
                    if skipped > 0 {
                        group_hairline(ui, &palette);
                        if ui
                            .add(egui::Link::new(
                                RichText::new(count(
                                    skipped,
                                    "file could not be read",
                                    "files could not be read",
                                ))
                                .color(palette.accent_text),
                            ))
                            .clicked()
                        {
                            show_skipped = true;
                        }
                    }
                    group_hairline(ui, &palette);
                    ui.horizontal(|ui| {
                        if ui.button("Change folder…").clicked() {
                            change_folder = true;
                        }
                        ui.add_enabled_ui(self.loader.is_none(), |ui| {
                            if ui.button("Rescan").clicked() {
                                rescan = true;
                            }
                        });
                    });
                });
                settings_group(ui, &palette, "Online extras", |ui| {
                    widgets::switch(ui, &mut online, "Find missing album covers online");
                    group_hairline(ui, &palette);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "When an album has no cover of its own, RustMusic sends its artist and title to \
                                 MusicBrainz (musicbrainz.org) to identify it, and downloads the cover from the \
                                 Cover Art Archive (coverartarchive.org). Covers found are kept on this computer. \
                                 Nothing else is sent, and no account or key is needed.",
                            )
                            .size(13.0)
                            .color(palette.weak_text),
                        )
                        .wrap(),
                    );
                });
                settings_group(ui, &palette, "Appearance", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Theme");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(chosen) = widgets::segmented(
                                ui,
                                &[(Theme::Light, "Light"), (Theme::Dark, "Dark")],
                                theme,
                            ) {
                                theme = chosen;
                            }
                        });
                    });
                });
                settings_group(ui, &palette, "About", |ui| {
                    ui.label(
                        RichText::new(format!("RustMusic {}", env!("CARGO_PKG_VERSION")))
                            .font(font(Weight::Semibold, 14.5)),
                    );
                    ui.hyperlink_to(
                        "github.com/notneedles/RustMusic",
                        "https://github.com/notneedles/RustMusic",
                    );
                    for text in [
                        "Album information and covers found online come from MusicBrainz and the Cover \
                         Art Archive.",
                        "Plays MP3, FLAC, WAV, AIFF, Ogg Vorbis, AAC and ALAC. Opus, Speex, WavPack, \
                         Monkey's Audio and Musepack files are listed but cannot be played.",
                        "Interface font: Inter, by the Inter Project Authors, under the SIL Open Font \
                         License 1.1.",
                    ] {
                        group_hairline(ui, &palette);
                        ui.add(
                            egui::Label::new(
                                RichText::new(text).size(13.0).color(palette.weak_text),
                            )
                            .wrap(),
                        );
                    }
                });
                ui.add_space(24.0);
            });
        if online != self.settings.online {
            self.set_online(online);
        }
        if theme != self.settings.theme {
            self.set_theme(theme);
        }
        if change_folder {
            self.choose_folder();
        }
        if rescan {
            self.rescan();
        }
        if show_skipped {
            self.show_skipped = true;
        }
    }

    // ----- Windows over the page -----

    pub(crate) fn skipped_window(&mut self, ctx: &egui::Context) {
        if !self.show_skipped {
            return;
        }
        let Some(library) = self.library.clone() else {
            self.show_skipped = false;
            return;
        };
        let mut open = true;
        egui::Window::new("Files that could not be read")
            .open(&mut open)
            .collapsible(false)
            .default_size(vec2(620.0, 380.0))
            .show(ctx, |ui| {
                let palette = widgets::palette(ui);
                ui.label(
                    RichText::new("These files have an audio extension but could not be read. They are left out of the library.")
                        .size(13.0)
                        .color(palette.weak_text),
                );
                ui.add_space(8.0);
                ScrollArea::vertical().id_salt("skipped").show(ui, |ui| {
                    for skipped in &library.loaded.skipped {
                        ui.label(RichText::new(&skipped.path).font(font(Weight::Medium, 13.5)));
                        ui.label(
                            RichText::new(&skipped.reason)
                                .size(12.0)
                                .color(palette.weak_text),
                        );
                        group_hairline(ui, &palette);
                    }
                });
            });
        self.show_skipped = open;
    }

    pub(crate) fn notices_overlay(&mut self, ctx: &egui::Context) {
        if self.notices.is_empty() {
            return;
        }
        let palette = Palette::of(self.settings.theme);
        egui::Area::new(Id::unique("notices"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -BAR_SPACE - 14.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                for notice in &self.notices {
                    Frame::new()
                        .fill(palette.raised2)
                        .stroke(egui::Stroke::new(1.0, palette.separator))
                        .corner_radius(CornerRadius::same(20))
                        .shadow(egui::Shadow {
                            offset: [0, 6],
                            blur: 20,
                            spread: 0,
                            color: palette.shadow,
                        })
                        .inner_margin(Margin::symmetric(18, 10))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&notice.text).size(13.5).color(palette.text),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(8.0);
                }
            });
    }
}

/// Paints the album page's background: the cover's deep colour at the top of the main area,
/// fading to the page colour within about 320 points.
fn paint_header_gradient(ui: &Ui, colour: Color32) {
    let palette = widgets::palette(ui);
    let area = ui.max_rect().expand2(vec2(f32::from(PAGE_MARGIN), 18.0));
    let top = Rect::from_min_size(area.min, vec2(area.width(), 340.0));
    let mut mesh = egui::Mesh::default();
    let strong = if ui.visuals().dark_mode {
        colour
    } else {
        colour.gamma_multiply(0.35)
    };
    mesh.colored_vertex(top.left_top(), strong);
    mesh.colored_vertex(top.right_top(), strong);
    mesh.colored_vertex(top.left_bottom(), palette.background);
    mesh.colored_vertex(top.right_bottom(), palette.background);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardAction {
    None,
    Open,
    Play,
}

/// A short name of a list, for widget ids.
fn list_tag(list: &ListId) -> String {
    match list {
        ListId::AllTracks => "all".to_owned(),
        ListId::Album(id) => format!("album:{id}"),
        ListId::Artist(id) => format!("artist:{id}"),
        ListId::ArtistLoose(id) => format!("loose:{id}"),
        ListId::Search => "search".to_owned(),
    }
}

fn artist_row(ui: &Ui, rect: Rect, artist: &Artist) -> Response {
    let palette = widgets::palette(ui);
    let response = row_at(
        ui,
        rect,
        Id::unique(("artist-row", &artist.id)),
        &artist.name,
        false,
    );
    if ui.is_rect_visible(rect) {
        if !response.hovered() {
            widgets::row_hairline(ui.painter(), rect, 66.0, &palette);
        }
        paint_avatar(
            ui,
            pos2(rect.left() + 32.0, rect.center().y),
            20.0,
            &artist.name,
        );
        let painter = ui.painter();
        let left = rect.left() + 66.0;
        let width = rect.right() - left - 12.0;
        let h = widgets::paint_line(
            painter,
            pos2(left, rect.top() + 9.0),
            &artist.name,
            font(Weight::Medium, 14.5),
            palette.text,
            width,
        );
        let tracks = artist
            .track_count
            .max(artist.albums.iter().map(|album| album.track_count).sum());
        let detail = format!(
            "{} · {}",
            count(artist.album_count, "album", "albums"),
            count(tracks, "track", "tracks")
        );
        widgets::paint_line(
            painter,
            pos2(left, rect.top() + 11.0 + h),
            &detail,
            font(Weight::Regular, 13.0),
            palette.weak_text,
            width,
        );
    }
    response
}

fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    detail: Option<&str>,
    selected: bool,
) -> Response {
    let palette = widgets::palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(8), palette.selected);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(8), palette.hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(18.0));
    widgets::paint_icon(painter, icon_rect, icon, palette.accent_text);
    painter.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font(
            if selected {
                Weight::Semibold
            } else {
                Weight::Regular
            },
            14.5,
        ),
        palette.text,
    );
    if let Some(detail) = detail {
        painter.text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            detail,
            font(Weight::Regular, 12.5),
            palette.weak_text,
        );
    }
    response
}

fn section_title(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .font(font(Weight::Bold, 21.0))
            .extra_letter_spacing(-0.2),
    );
    ui.add_space(6.0);
}

fn empty_message(ui: &mut Ui, text: &str) {
    let palette = widgets::palette(ui);
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(16.0).color(palette.weak_text));
    });
}

/// A group of settings as on a phone: a small grey upper-case title over a rounded card.
fn settings_group(ui: &mut Ui, palette: &Palette, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        widgets::caption(ui, title);
    });
    ui.add_space(4.0);
    Frame::new()
        .fill(palette.raised)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(22.0);
}

/// A hairline between two rows of a settings group.
fn group_hairline(ui: &mut Ui, palette: &Palette) {
    ui.add_space(4.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, palette.separator),
    );
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_fills_the_width_and_finds_visible_rows() {
        let grid = Grid::new(1000.0, 25);
        assert_eq!(grid.columns, 5);
        assert!(grid.card >= 168.0 && grid.card <= 250.0);
        assert_eq!(grid.rows, 5);
        assert_eq!(grid.visible_rows(0.0, grid.row_height * 1.5), 0..2);
        assert_eq!(grid.visible_rows(grid.row_height * 4.2, 1e6), 4..5);
        assert_eq!(grid.visible_rows(1e6, 2e6), 5..5);
        let narrow = Grid::new(100.0, 3);
        assert_eq!(narrow.columns, 1);
        assert_eq!(narrow.rows, 3);
        assert_eq!(Grid::new(800.0, 0).rows, 0);
        assert!(Grid::new(800.0, 0).height().abs() < f32::EPSILON);
    }

    #[test]
    fn list_rows_are_bounded() {
        assert_eq!(visible_rows(0.0, 100.0, 40.0, 10), 0..3);
        assert_eq!(visible_rows(390.0, 900.0, 40.0, 10), 9..10);
        assert_eq!(visible_rows(-50.0, 30.0, 40.0, 10), 0..1);
        assert_eq!(visible_rows(0.0, 100.0, 40.0, 0), 0..0);
    }

    #[test]
    fn avatars_have_stable_colours_and_initials() {
        assert_eq!(avatar_colour("Abba"), avatar_colour("Abba"));
        assert_eq!(initial("  the band"), "T");
        assert_eq!(initial("坂本 光"), "坂");
        assert_eq!(initial("..."), "?");
    }

    #[test]
    fn table_columns_do_not_overlap() {
        for width in [400.0, 900.0, 1600.0] {
            let columns = table_columns(width);
            for pair in columns.windows(2) {
                assert!(pair[0].1 <= pair[1].0, "{width}: {columns:?}");
            }
            assert!(columns[3].1 <= width, "{width}: {columns:?}");
        }
    }
}
