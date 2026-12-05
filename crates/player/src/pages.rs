//! The pages of the main area, the sidebar, the welcome screen and the small windows.
//! Long lists and grids only draw what is visible.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Popup, Rect,
    Response, RichText, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
    load::SizedTexture, pos2, vec2,
};
use rustmusic_core::models::{Album, Artist, Track};

use crate::app::{LibraryView, ListId, Page, PlayerApp};
use crate::bar::PILL_SPACE;
use crate::covers::{Cover, CoverRequest};
use crate::formats::{self, count, format_duration, format_total, group_thousands};
use crate::settings::Theme;
use crate::theme::{CARD_RADIUS, PAGE_MARGIN, PANEL_INSET, Palette, Weight, font};
use crate::views::{TrackColumn, track_artist};
use crate::widgets::{self, Icon, IconLook};

/// Height of a track row.
const ROW_HEIGHT: f32 = 44.0;
/// Height of a two-line row (search results, artists).
const TALL_ROW_HEIGHT: f32 = 56.0;
/// Height of a row of the tracks shelf on the home page.
const SHELF_ROW_HEIGHT: f32 = 56.0;
/// Width (and height of the cover) of a card on the recently added shelf.
const SHELF_CARD: f32 = 212.0;
/// Size of an artist's round picture on the artists shelf.
const ARTIST_PICTURE: f32 = 128.0;
/// How many albums, rows of tracks and artists the home page shows.
const HOME_ALBUMS: usize = 12;
const HOME_TRACK_ROWS: usize = 4;
const HOME_ARTISTS: usize = 12;
/// Room kept at the right end of a track row for its "more" button.
const MORE_WIDTH: f32 = 40.0;
/// Most results of each kind shown by the search page.
const SEARCH_ARTISTS: usize = 8;
const SEARCH_ALBUMS: usize = 12;
const SEARCH_TRACKS: usize = 100;
/// Width of the sidebar panel (without the space around it).
const SIDEBAR_WIDTH: f32 = 236.0;
/// Space above the page title.
const PAGE_TOP: i8 = 22;
/// Room left under the last row of every page, so that it can be scrolled out from under the
/// floating player.
pub const BOTTOM_ROOM: f32 = PILL_SPACE + 28.0;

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
    /// Height of the text under a card's cover.
    const TEXT: f32 = 58.0;

    pub fn new(width: f32, count: usize) -> Self {
        let gap = 24.0;
        let min_card = 172.0;
        let columns = (((width + gap) / (min_card + gap)).floor() as usize).max(1);
        let card = ((width - gap * (columns as f32 - 1.0)) / columns as f32).clamp(80.0, 250.0);
        Self {
            columns,
            card,
            gap,
            row_height: card + Self::TEXT + gap,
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
        Rect::from_min_size(min, vec2(self.card, self.card + Self::TEXT))
    }
}

/// How many columns the tracks shelf of the home page has in `width`.
pub fn shelf_columns(width: f32) -> usize {
    if width >= 860.0 {
        3
    } else if width >= 540.0 {
        2
    } else {
        1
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

/// The eyebrow of an album card: its genre and year, or "Album".
fn album_eyebrow(album: &Album) -> String {
    let genre = album
        .tracks
        .iter()
        .find_map(|track| track.genre.as_deref())
        .filter(|genre| !genre.trim().is_empty());
    let parts: Vec<String> = genre
        .map(str::to_owned)
        .into_iter()
        .chain(album.year.map(|year| year.to_string()))
        .collect();
    if parts.is_empty() {
        "Album".to_owned()
    } else {
        parts.join(" · ")
    }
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
    /// A small cover, title over artist (the shelf of the home page); with a hairline under
    /// it unless it is the last of its column.
    Compact { hairline: bool },
}

/// What the "more" menu of a track asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TrackAction {
    Play,
    PlayNext,
    AddToQueue,
    GoToAlbum(String),
    GoToArtist(String),
}

/// The items of a track's "more" menu. The album and artist items are only there when the
/// track has them.
fn track_menu(ui: &mut Ui, album: Option<&str>, artist: Option<&str>) -> Option<TrackAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = None;
    if widgets::menu_item(ui, "Play").clicked() {
        action = Some(TrackAction::Play);
    }
    if widgets::menu_item(ui, "Play Next").clicked() {
        action = Some(TrackAction::PlayNext);
    }
    if widgets::menu_item(ui, "Add to Queue").clicked() {
        action = Some(TrackAction::AddToQueue);
    }
    if album.is_some() || artist.is_some() {
        widgets::menu_separator(ui);
    }
    if let Some(album) = album
        && widgets::menu_item(ui, "Go to Album").clicked()
    {
        action = Some(TrackAction::GoToAlbum(album.to_owned()));
    }
    if let Some(artist) = artist
        && widgets::menu_item(ui, "Go to Artist").clicked()
    {
        action = Some(TrackAction::GoToArtist(artist.to_owned()));
    }
    action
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
            .font(font(Weight::Display, 34.0))
            .extra_letter_spacing(-0.5),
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

    /// The sidebar: a floating rounded panel inset from the edges of the window.
    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        let mut open: Option<Page> = None;
        let mut show_skipped = false;
        let inset = PANEL_INSET;
        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_WIDTH + f32::from(inset))
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin {
                left: inset,
                right: 0,
                top: inset,
                bottom: inset,
            }))
            .show(ui, |ui| {
                let palette = widgets::palette(ui);
                let panel = ui.max_rect();
                widgets::paint_panel(ui.painter(), panel, &palette);
                let inner = panel.shrink2(vec2(10.0, 14.0));
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.add_space(6.0);
                        if let Some(icon) = &self.icon {
                            ui.add(
                                egui::Image::from_texture(SizedTexture::from_handle(icon))
                                    .fit_to_exact_size(Vec2::splat(26.0)),
                            );
                        }
                        ui.label(
                            RichText::new("RustMusic")
                                .font(font(Weight::Bold, 16.0))
                                .extra_letter_spacing(-0.2),
                        );
                    });
                    ui.add_space(14.0);
                    self.search_field(ui);
                    ui.add_space(10.0);

                    // While search results are shown, no page is highlighted.
                    let searching = !self.search.trim().is_empty() && self.page.is_list();
                    let is_selected = |page: &Page| {
                        !searching
                            && (self.page == *page
                                || (*page == Page::Albums && matches!(self.page, Page::Album(_)))
                                || (*page == Page::Artists && matches!(self.page, Page::Artist(_))))
                    };
                    if nav_item(ui, Icon::Home, "Home", is_selected(&Page::Home)).clicked() {
                        open = Some(Page::Home);
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        widgets::caption(ui, "Library");
                    });
                    ui.add_space(4.0);
                    let items = [
                        (Icon::Recent, "Recently Added", Page::RecentlyAdded),
                        (Icon::Artists, "Artists", Page::Artists),
                        (Icon::Albums, "Albums", Page::Albums),
                        (Icon::Tracks, "Tracks", Page::Tracks),
                    ];
                    for (icon, label, page) in items {
                        if nav_item(ui, icon, label, is_selected(&page)).clicked() {
                            open = Some(page);
                        }
                    }

                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        if nav_item(ui, Icon::Settings, "Settings", self.page == Page::Settings)
                            .clicked()
                        {
                            open = Some(Page::Settings);
                        }
                        ui.add_space(10.0);
                        if show_library_status(ui, self, &palette) {
                            show_skipped = true;
                        }
                    });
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
        // On the light panel the field is white, on the dark one a raised grey.
        let fill = if ui.visuals().dark_mode {
            palette.raised
        } else {
            palette.background
        };
        let frame = Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, palette.separator))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 0));
        let mut changed = false;
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                widgets::paint_icon(ui.painter(), icon, Icon::Search, palette.weak_text);
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(Id::unique("search"))
                        .hint_text("Search")
                        .font(font(Weight::Regular, 13.5))
                        // The text sits at the top of the space inside this margin, so the top
                        // margin centres its letters on the field and the magnifier (measured
                        // on the screenshots). With a custom frame, `TextEdit::margin` is
                        // ignored: the margin belongs to the frame.
                        .frame(egui::Frame::NONE.inner_margin(Margin {
                            left: 4,
                            right: 4,
                            top: 7,
                            bottom: 0,
                        }))
                        .desired_width(ui.available_width())
                        .min_size(vec2(0.0, 30.0)),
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

    /// Draws the page and returns the whole main area (for the floating player).
    pub(crate) fn main_area(&mut self, ui: &mut Ui) -> Rect {
        let palette = widgets::palette(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(palette.background).inner_margin(Margin {
                left: PAGE_MARGIN,
                right: PAGE_MARGIN,
                top: PAGE_TOP,
                bottom: 0,
            }))
            .show(ui, |ui| {
                // The album page paints the colour of its cover behind its header.
                if let Page::Album(id) = &self.page
                    && let Some(colour) = self.covers.colour(id)
                    && self.search.trim().is_empty()
                {
                    paint_header_gradient(ui, colour);
                }
                self.top_bar(ui);
                ui.add_space(10.0);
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
                    Page::Home => self.home_page(ui, &library),
                    Page::RecentlyAdded => {
                        let albums: Vec<&Album> = library.recent_albums().collect();
                        self.albums_grid(ui, &albums, "recent-grid");
                    }
                    Page::Albums => {
                        let albums: Vec<&Album> = library.loaded.library.albums.iter().collect();
                        self.albums_grid(ui, &albums, "albums-grid");
                    }
                    Page::Artists => self.artists_page(ui, &library),
                    Page::Tracks => self.tracks_page(ui, &library),
                    Page::Settings => self.settings_page(ui, &library),
                    Page::Album(id) => self.album_page(ui, &library, &id),
                    Page::Artist(id) => self.artist_page(ui, &library, &id),
                }
            })
            .response
            .rect
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let searching = !self.search.trim().is_empty() && self.page.is_list();
        let title = if searching {
            "Search"
        } else {
            match self.page {
                Page::Home => "Home",
                Page::RecentlyAdded => "Recently Added",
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
            ui.set_min_height(46.0);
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

    // ----- Home -----

    /// The home page: shelves of what was added lately.
    fn home_page(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        if library.tracks().is_empty() {
            empty_message(
                ui,
                "No music yet. Tracks appear here when the music folder holds audio files.",
            );
            return;
        }
        let mut open: Option<Page> = None;
        ScrollArea::vertical()
            .id_salt("home")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                let albums: Vec<&Album> = library.recent_albums().take(HOME_ALBUMS).collect();
                if !albums.is_empty() {
                    if section_link(ui, "Recently Added", "Show all recently added albums") {
                        open = Some(Page::RecentlyAdded);
                    }
                    ui.add_space(10.0);
                    self.album_shelf(ui, &albums);
                    ui.add_space(12.0);
                }

                if section_link(ui, "Tracks", "Show all tracks") {
                    open = Some(Page::Tracks);
                }
                ui.add_space(6.0);
                self.track_shelf(ui, library);
                ui.add_space(30.0);

                let artists: Vec<(&Artist, &Album)> =
                    library.recent_artists().take(HOME_ARTISTS).collect();
                if !artists.is_empty() {
                    if section_link(ui, "Artists", "Show all artists") {
                        open = Some(Page::Artists);
                    }
                    ui.add_space(12.0);
                    if let Some(id) = self.artist_shelf(ui, &artists) {
                        open = Some(Page::Artist(id));
                    }
                }
                ui.add_space(BOTTOM_ROOM);
            });
        if let Some(page) = open {
            self.open(page);
        }
    }

    /// A row of large album cards that scrolls sideways.
    fn album_shelf(&mut self, ui: &mut Ui, albums: &[&Album]) {
        let mut action = None;
        ScrollArea::horizontal()
            .id_salt("home-albums")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;
                    for album in albums {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(SHELF_CARD, SHELF_CARD + 62.0),
                            Sense::hover(),
                        );
                        match self.shelf_card(ui, rect, album) {
                            CardAction::None => {}
                            other => action = Some((other, album.id.clone())),
                        }
                    }
                });
                // Room for the cards' shadow.
                ui.add_space(14.0);
            });
        match action {
            Some((CardAction::Open, id)) => self.open(Page::Album(id)),
            Some((CardAction::Play, id)) => self.play_from(&ListId::Album(id), 0),
            _ => {}
        }
    }

    /// A card of the album shelf: a small grey eyebrow, the title and the artist over a large
    /// cover.
    fn shelf_card(&mut self, ui: &Ui, rect: Rect, album: &Album) -> CardAction {
        let palette = widgets::palette(ui);
        let id = Id::unique(("shelf-card", &album.id));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &album.name));
        let cover_rect = Rect::from_min_size(
            pos2(rect.left(), rect.bottom() - rect.width()),
            Vec2::splat(rect.width()),
        );
        let play = play_button(ui, cover_rect, id, &album.name);
        if !ui.is_rect_visible(rect) {
            return CardAction::None;
        }
        let painter = ui.painter();
        let width = rect.width() - 2.0;
        let eyebrow = widgets::eyebrow(painter, &album_eyebrow(album), palette.weak_text, width);
        let eyebrow_height = eyebrow.size().y;
        painter.galley(
            pos2(rect.left() + 1.0, rect.top()),
            eyebrow,
            palette.weak_text,
        );
        let title_top = rect.top() + eyebrow_height + 3.0;
        let title_height = widgets::paint_line(
            painter,
            pos2(rect.left() + 1.0, title_top),
            &album.name,
            font(Weight::Medium, 14.5),
            palette.text,
            width,
        );
        widgets::paint_line(
            painter,
            pos2(rect.left() + 1.0, title_top + title_height + 1.0),
            &album.artist,
            font(Weight::Regular, 13.5),
            palette.weak_text,
            width,
        );
        let cover = self.covers.get(&album.id, || album_cover_request(album));
        widgets::paint_cover(ui, cover_rect, cover, CARD_RADIUS);
        paint_card_hover(ui, cover_rect, response.hovered() || play.hovered(), &play);
        if play.clicked() {
            CardAction::Play
        } else if response.clicked() {
            CardAction::Open
        } else {
            CardAction::None
        }
    }

    /// The recently added tracks as a grid of compact rows, filled column by column.
    fn track_shelf(&mut self, ui: &mut Ui, library: &Arc<LibraryView>) {
        let width = ui.available_width();
        let columns = shelf_columns(width);
        let gap = 28.0;
        let column_width = (width - gap * (columns as f32 - 1.0)) / columns as f32;
        let tracks: Vec<&Track> = library
            .recent_tracks()
            .take(HOME_TRACK_ROWS * columns)
            .collect();
        let rows = tracks.len().div_ceil(columns).max(1);
        let (area, _) =
            ui.allocate_exact_size(vec2(width, rows as f32 * SHELF_ROW_HEIGHT), Sense::hover());
        let list = ListId::RecentTracks;
        for (index, track) in tracks.into_iter().enumerate() {
            let (column, row) = (index / rows, index % rows);
            let rect = Rect::from_min_size(
                area.min
                    + vec2(
                        column as f32 * (column_width + gap),
                        row as f32 * SHELF_ROW_HEIGHT,
                    ),
                vec2(column_width, SHELF_ROW_HEIGHT),
            );
            let kind = RowKind::Compact {
                hairline: row + 1 < rows,
            };
            self.track_row(ui, rect, &list, index, track, kind, None);
        }
    }

    /// A row of round artist pictures with their names, that scrolls sideways. Returns the
    /// artist clicked, if any.
    fn artist_shelf(&mut self, ui: &mut Ui, artists: &[(&Artist, &Album)]) -> Option<String> {
        let mut open = None;
        ScrollArea::horizontal()
            .id_salt("home-artists")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    for (artist, album) in artists {
                        let size = vec2(ARTIST_PICTURE, ARTIST_PICTURE + 30.0);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        response
                            .widget_info(|| WidgetInfo::labeled(Role::Button, true, &artist.name));
                        if response.clicked() {
                            open = Some(artist.id.clone());
                        }
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let picture = Rect::from_min_size(rect.min, Vec2::splat(ARTIST_PICTURE));
                        self.paint_artist_picture(ui, picture, &artist.name, Some(*album));
                        let palette = widgets::palette(ui);
                        if response.hovered() {
                            ui.painter().circle_filled(
                                picture.center(),
                                ARTIST_PICTURE / 2.0,
                                Color32::from_black_alpha(40),
                            );
                        }
                        let galley = widgets::one_line(
                            ui.painter(),
                            &artist.name,
                            font(Weight::Medium, 13.5),
                            palette.text,
                            ARTIST_PICTURE,
                        );
                        let x = picture.center().x - galley.size().x / 2.0;
                        ui.painter()
                            .galley(pos2(x, picture.bottom() + 9.0), galley, palette.text);
                    }
                });
                ui.add_space(14.0);
            });
        open
    }

    /// An artist's picture in a circle: the cover of one of their albums, or their initial.
    fn paint_artist_picture(&mut self, ui: &Ui, rect: Rect, name: &str, album: Option<&Album>) {
        let palette = widgets::palette(ui);
        let radius = rect.width() / 2.0;
        let cover = album.map_or(Cover::Missing, |album| {
            self.covers.get(&album.id, || album_cover_request(album))
        });
        match cover {
            Cover::Ready(texture) => {
                if rect.width() >= 100.0 {
                    let rounding = radius.min(255.0) as u8;
                    widgets::paint_shadow(ui.painter(), rect, rounding, 18, &palette);
                }
                egui::Image::from_texture(texture)
                    .corner_radius(CornerRadius::same(radius.min(255.0) as u8))
                    .paint_at(ui, rect);
            }
            Cover::Loading => {
                ui.painter()
                    .circle_filled(rect.center(), radius, palette.placeholder);
            }
            Cover::Missing => paint_avatar(ui, rect.center(), radius, name),
        }
        ui.painter().circle_stroke(
            rect.center(),
            radius - 0.5,
            Stroke::new(1.0, palette.separator),
        );
    }

    // ----- Albums -----

    /// A grid of album cards that fills the page (the albums, the recently added).
    fn albums_grid(&mut self, ui: &mut Ui, albums: &[&Album], salt: &str) {
        if albums.is_empty() {
            empty_message(
                ui,
                "No albums yet. Albums appear when your files carry album tags.",
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let grid = Grid::new(ui.available_width(), albums.len());
                ui.set_height(grid.height() + 8.0 + BOTTOM_ROOM);
                let origin = ui.max_rect().min + vec2(0.0, 8.0);
                let rows = grid.visible_rows(viewport.min.y, viewport.max.y);
                self.album_cards(ui, albums, origin, &grid, rows);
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
        let play = play_button(ui, cover_rect, id, &album.name);
        if !ui.is_rect_visible(rect) {
            return CardAction::None;
        }
        let cover = self.covers.get(&album.id, || album_cover_request(album));
        widgets::paint_cover(ui, cover_rect, cover, CARD_RADIUS);
        paint_card_hover(ui, cover_rect, response.hovered() || play.hovered(), &play);
        let painter = ui.painter();
        let text_top = cover_rect.bottom() + 10.0;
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
                    widgets::paint_cover(ui, rect, cover, CARD_RADIUS);
                    ui.add_space(26.0);
                    ui.vertical(|ui| {
                        ui.add_space(52.0);
                        widgets::caption(ui, "Album");
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(formats::visual_order(&album.name))
                                    .font(font(Weight::Display, 34.0))
                                    .extra_letter_spacing(-0.5),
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
                ui.add_space(28.0);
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
                ui.add_space(BOTTOM_ROOM);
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

    /// Draws a track row in `rect` and handles its clicks, its "more" button and its menu.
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

        // The "more" button, at the right end, over the row.
        let more_rect = Rect::from_center_size(
            pos2(rect.right() - 22.0, rect.center().y),
            Vec2::splat(28.0),
        );
        let more = ui.interact(more_rect, id.with("more"), Sense::click());
        let more_label = format!("More options for {}", track.title);
        more.widget_info(|| WidgetInfo::labeled(Role::Button, true, &more_label));
        let more = more.on_hover_text("More");

        // Its menu, also opened by a right click on the row.
        let library = self.library.clone();
        let album_id = library
            .as_ref()
            .and_then(|library| library.album_of(track))
            .map(|album| album.id.clone());
        let artist_id = library
            .as_ref()
            .and_then(|library| library.artist_named(track_artist(track)))
            .map(|artist| artist.id.clone());
        let menu = |ui: &mut Ui| track_menu(ui, album_id.as_deref(), artist_id.as_deref());
        let mut action = Popup::menu(&more).show(menu).and_then(|shown| shown.inner);
        if let Some(shown) = Popup::context_menu(&response).show(menu) {
            action = action.or(shown.inner);
        }
        let menu_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&more))
            || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));

        if response.double_clicked() {
            self.play_from(list, index);
        } else if response.clicked() || response.secondary_clicked() {
            self.select(list, index);
        }
        if let Some(action) = action {
            self.track_action(list, index, track, action);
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
        let hovered = response.hovered() || more.hovered();
        let painter = ui.painter();
        // The row keeps its hover fill while the pointer is on its button or its menu is open.
        if !selected && !response.hovered() && (more.hovered() || menu_open) {
            painter.rect_filled(rect, CornerRadius::same(8), palette.hover);
        }

        // Hairlines start where the text starts (after the number or the cover).
        let cover_rect = Rect::from_min_size(
            pos2(rect.left() + 6.0, rect.center().y - 20.0),
            Vec2::splat(40.0),
        );
        let (hairline_inset, hairline) = match kind {
            RowKind::Album => (52.0, true),
            RowKind::Table | RowKind::Simple => (14.0, true),
            RowKind::Compact { hairline } => (cover_rect.right() + 12.0 - rect.left(), hairline),
        };
        if hairline && !hovered && !selected && !menu_open {
            widgets::row_hairline(painter, rect, hairline_inset, &palette);
        }

        if hovered || selected || menu_open {
            if more.hovered() || menu_open {
                painter.circle_filled(more_rect.center(), 14.0, palette.hover);
            }
            let colour = if more.hovered() {
                palette.text
            } else {
                palette.weak_text
            };
            widgets::paint_icon(
                painter,
                Rect::from_center_size(more_rect.center(), Vec2::splat(18.0)),
                Icon::More,
                colour,
            );
        }

        let body = font(Weight::Regular, 14.5);
        let small = font(Weight::Regular, 13.0);
        let duration_right = match kind {
            // In the table, the duration column (as in the header).
            RowKind::Table => {
                let [_, _, _, (_, end)] = table_columns(rect.width() - MORE_WIDTH);
                rect.left() + end
            }
            _ => rect.right() - MORE_WIDTH - 4.0,
        };
        if !matches!(kind, RowKind::Compact { .. }) {
            let duration = track.duration_ms.map(format_duration).unwrap_or_default();
            painter.text(
                pos2(duration_right, rect.center().y),
                Align2::RIGHT_CENTER,
                duration,
                small.clone(),
                other_colour,
            );
        }
        let text_right = duration_right - 64.0;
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
                let columns = table_columns(rect.width() - MORE_WIDTH);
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
            RowKind::Compact { .. } => {
                let cover = match library.as_ref().and_then(|library| library.album_of(track)) {
                    Some(album) => self.covers.get(&album.id, || album_cover_request(album)),
                    None => {
                        let key = format!("track:{}", track.id);
                        self.covers.get(&key, || track_cover_request(track))
                    }
                };
                widgets::paint_cover(ui, cover_rect, cover, 6);
                let painter = ui.painter();
                let left = cover_rect.right() + 12.0;
                let width = (rect.right() - MORE_WIDTH - left).max(20.0);
                let y = rect.top() + 10.0;
                let h = widgets::paint_line(
                    painter,
                    pos2(left, y),
                    &track.title,
                    font(Weight::Regular, 14.0),
                    title_colour,
                    width,
                );
                widgets::paint_line(
                    painter,
                    pos2(left, y + h + 1.0),
                    track_artist(track),
                    font(Weight::Regular, 12.5),
                    other_colour,
                    width,
                );
            }
        }
    }

    /// Does what a track's "more" menu asked for.
    fn track_action(&mut self, list: &ListId, index: usize, track: &Track, action: TrackAction) {
        match action {
            TrackAction::Play => self.play_from(list, index),
            TrackAction::PlayNext => self.play_next(track.clone()),
            TrackAction::AddToQueue => self.add_to_queue(track.clone()),
            TrackAction::GoToAlbum(id) => {
                self.search.clear();
                self.open(Page::Album(id));
            }
            TrackAction::GoToArtist(id) => {
                self.search.clear();
                self.open(Page::Artist(id));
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
        let columns = table_columns(width - MORE_WIDTH);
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
            let galley = painter.layout_no_wrap(
                column.label().to_owned(),
                font(Weight::Semibold, 12.0),
                colour,
            );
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
                    Stroke::NONE,
                ));
            }
            if response.clicked() {
                self.track_sort = self.track_sort.clicked(column);
            }
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            Stroke::new(1.0, palette.separator),
        );
        ui.add_space(2.0);

        let order = self.sorted_tracks();
        let list = ListId::AllTracks;
        ScrollArea::vertical()
            .id_salt("tracks-table")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(ROW_HEIGHT * order.len() as f32 + BOTTOM_ROOM);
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
                ui.set_height(TALL_ROW_HEIGHT * artists.len() as f32 + BOTTOM_ROOM);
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
                    if self.artist_row(ui, rect, library, artist).clicked() {
                        open = Some(artist.id.clone());
                    }
                }
            });
        if let Some(id) = open {
            self.open(Page::Artist(id));
        }
    }

    fn artist_row(
        &mut self,
        ui: &Ui,
        rect: Rect,
        library: &LibraryView,
        artist: &Artist,
    ) -> Response {
        let palette = widgets::palette(ui);
        let response = row_at(
            ui,
            rect,
            Id::unique(("artist-row", &artist.id)),
            &artist.name,
            false,
        );
        if ui.is_rect_visible(rect) {
            let picture = Rect::from_center_size(
                pos2(rect.left() + 30.0, rect.center().y),
                Vec2::splat(40.0),
            );
            let left = picture.right() + 14.0;
            if !response.hovered() {
                widgets::row_hairline(ui.painter(), rect, left - rect.left(), &palette);
            }
            self.paint_artist_picture(
                ui,
                picture,
                &artist.name,
                library.artist_picture(&artist.id),
            );
            let painter = ui.painter();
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
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(168.0), Sense::hover());
                    self.paint_artist_picture(
                        ui,
                        rect,
                        &artist.name,
                        library.artist_picture(&artist.id),
                    );
                    ui.add_space(26.0);
                    ui.vertical(|ui| {
                        ui.add_space(34.0);
                        widgets::caption(ui, "Artist");
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(formats::visual_order(&artist.name))
                                    .font(font(Weight::Display, 34.0))
                                    .extra_letter_spacing(-0.5),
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
                    ui.add_space(30.0);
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
                    ui.add_space(30.0);
                    section_title(ui, "Tracks without an album");
                    let list = ListId::ArtistLoose(artist.id.clone());
                    for (index, track) in artist.loose_tracks.iter().enumerate() {
                        let width = ui.available_width();
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, TALL_ROW_HEIGHT), Sense::hover());
                        self.track_row(ui, rect, &list, index, track, RowKind::Simple, None);
                    }
                }
                ui.add_space(BOTTOM_ROOM);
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
                        if self.artist_row(ui, rect, library, artist).clicked() {
                            open = Some(Page::Artist(artist.id.clone()));
                        }
                    }
                    ui.add_space(26.0);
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
                    ui.add_space(26.0);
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
                ui.add_space(BOTTOM_ROOM);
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
        let mut auto_scan = self.settings.auto_scan;
        let watch_problem = self.watch_problem();
        let fallback_every = self.scan_timing.fallback_every;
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
                    group_hairline(ui, &palette);
                    widgets::switch(ui, &mut auto_scan, "Scan automatically when files change");
                    let note = match (&watch_problem, auto_scan) {
                        (Some(problem), true) => problem.explanation(fallback_every),
                        (None, true) => "Added, changed and removed files show up a few seconds \
                                         after the changes stop."
                            .to_owned(),
                        (_, false) => "Changes show after Rescan or the next start.".to_owned(),
                    };
                    let colour = if watch_problem.is_some() && auto_scan {
                        palette.warning
                    } else {
                        palette.weak_text
                    };
                    ui.add(
                        egui::Label::new(RichText::new(note).size(13.0).color(colour)).wrap(),
                    );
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
                ui.add_space(BOTTOM_ROOM);
            });
        if online != self.settings.online {
            self.set_online(online);
        }
        if auto_scan != self.settings.auto_scan {
            self.set_auto_scan(auto_scan);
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
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -PILL_SPACE - 14.0))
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
    let area = ui.max_rect();
    let area = Rect::from_min_max(
        area.min - vec2(f32::from(PAGE_MARGIN), f32::from(PAGE_TOP)),
        area.max + vec2(f32::from(PAGE_MARGIN), 0.0),
    );
    let top = Rect::from_min_size(area.min, vec2(area.width(), 360.0));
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

/// The round play button in the lower left corner of a card's cover, named "Play" and the
/// album's name; it is painted by [`paint_card_hover`].
fn play_button(ui: &Ui, cover: Rect, card: Id, name: &str) -> Response {
    let rect = Rect::from_center_size(cover.left_bottom() + vec2(30.0, -30.0), Vec2::splat(40.0));
    let play = ui.interact(rect, card.with("play"), Sense::click());
    let label = format!("Play {name}");
    play.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    play
}

/// Darkens a card's cover a little under the pointer and shows its play button.
fn paint_card_hover(ui: &Ui, cover: Rect, hovered: bool, play: &Response) {
    if !hovered {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(
        cover,
        CornerRadius::same(CARD_RADIUS),
        Color32::from_black_alpha(40),
    );
    let fill = if play.hovered() {
        Color32::from_black_alpha(200)
    } else {
        Color32::from_black_alpha(150)
    };
    painter.circle_filled(play.rect.center(), 20.0, fill);
    let icon = Rect::from_center_size(play.rect.center() + vec2(1.0, 0.0), Vec2::splat(18.0));
    widgets::paint_icon(painter, icon, Icon::Play, Color32::WHITE);
}

/// A short name of a list, for widget ids.
fn list_tag(list: &ListId) -> String {
    match list {
        ListId::AllTracks => "all".to_owned(),
        ListId::RecentTracks => "recent".to_owned(),
        ListId::Album(id) => format!("album:{id}"),
        ListId::Artist(id) => format!("artist:{id}"),
        ListId::ArtistLoose(id) => format!("loose:{id}"),
        ListId::Search => "search".to_owned(),
    }
}

/// An entry of the sidebar: an accent icon and a label; the selected one on a soft neutral
/// fill.
fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let palette = widgets::palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(7), palette.selected);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(7), palette.hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
    widgets::paint_icon(painter, icon_rect, icon, palette.accent_text);
    painter.text(
        pos2(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font(
            if selected {
                Weight::Medium
            } else {
                Weight::Regular
            },
            13.5,
        ),
        palette.text,
    );
    response
}

/// The state of the library at the bottom of the sidebar (in a bottom-up layout): the files
/// that could not be read, then the scan progress or the numbers. Returns whether the link
/// to the files that could not be read was clicked.
fn show_library_status(ui: &mut Ui, app: &PlayerApp, palette: &Palette) -> bool {
    let mut clicked = false;
    let small = |text: String| RichText::new(text).size(12.0).color(palette.weak_text);
    if let Some(library) = &app.library {
        let skipped = library.loaded.skipped.len();
        if skipped > 0 {
            let text = count(skipped, "file could not be read", "files could not be read");
            let response = ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.add(egui::Label::new(small(text).underline()).sense(Sense::click()))
                    .on_hover_text("Show the files that could not be read")
            });
            clicked = response.inner.clicked();
        }
    }
    if let Some((done, total)) = app.progress {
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
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(small(format!(
                "Scanning: {} of {} files",
                group_thousands(done),
                group_thousands(total)
            )));
        });
    } else if app.loader.is_some() {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(small("Looking for music…".to_owned()));
        });
    } else if let Some(library) = &app.library {
        let lib = &library.loaded.library;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(small(format!(
                "{} in {}",
                count(lib.tracks.len(), "track", "tracks"),
                count(lib.albums.len(), "album", "albums")
            )));
        });
    }
    clicked
}

/// A section heading (17 pt semibold).
fn section_title(ui: &mut Ui, title: &str) {
    widgets::section_heading(ui, title, None);
    ui.add_space(6.0);
}

/// A section heading with a chevron that opens the section's page; the button is named
/// `label`. Returns whether it was clicked.
fn section_link(ui: &mut Ui, title: &str, label: &str) -> bool {
    widgets::section_heading(ui, title, Some(label)).clicked()
}

fn empty_message(ui: &mut Ui, text: &str) {
    let palette = widgets::palette(ui);
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(16.0).color(palette.weak_text));
    });
}

/// A group of settings as on a phone: a small grey title over a rounded card.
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
        assert!(grid.card >= 172.0 && grid.card <= 250.0);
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
    fn the_tracks_shelf_has_one_to_three_columns() {
        assert_eq!(shelf_columns(300.0), 1);
        assert_eq!(shelf_columns(600.0), 2);
        assert_eq!(shelf_columns(968.0), 3);
        assert_eq!(shelf_columns(4000.0), 3);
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

    #[test]
    fn album_eyebrows_show_the_genre_and_year() {
        let library = rustmusic_core::grouping::build(vec![{
            let info = rustmusic_core::library::FileInfo {
                title: Some("Song".to_owned()),
                album: Some("Record".to_owned()),
                genre: Some("Folk".to_owned()),
                year: Some(1999),
                ..Default::default()
            };
            rustmusic_core::library::track_from(Path::new("/m/a.mp3"), 1, &info)
        }]);
        let album = &library.albums[0];
        assert_eq!(album_eyebrow(album), "Folk · 1999");
        let mut bare = album.clone();
        bare.year = None;
        for track in &mut bare.tracks {
            track.genre = None;
        }
        assert_eq!(album_eyebrow(&bare), "Album");
    }
}
