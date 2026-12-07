//! Flacora inside RustMusic.
//!
//! Flacora owns its extension engine, queue and persistence. This module adapts Rune's event
//! loop to egui and draws the whole application as one RustMusic page, with in-page sections,
//! in RustMusic's own look: rows with hairlines and a "more" menu, pill buttons, rounded
//! fields and grouped settings.
//!
//! A section is drawn from the engine's state as it is (nothing is copied for a frame); what a
//! click asks for is kept as an `Action` and done once the page is drawn.
//!
//! Here: the state the player keeps for Flacora, what goes on between two frames, the native
//! dialogs and the covers. `sections` draws the page, `rows` the rows of its lists and `parts`
//! the small things both use.

mod parts;
mod rows;
mod sections;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::load::SizedTexture;
use eframe::egui::{self, ColorImage, ScrollArea, TextureHandle, TextureOptions, Ui};
use flacora::app::{App, Page};
use flacora::store;

use crate::app::PlayerApp;
use crate::covers::Cover;
use crate::flacora_setup::{self, BundledExtensions, Setup};
use crate::widgets;

/// Covers are shown small: their textures are no larger than this, in pixels.
const TEXTURE_SIDE: u32 = 128;
/// How many cover textures are kept.
const TEXTURE_LIMIT: usize = 192;
/// How often the window redraws while a notice of Flacora shows: its engine times them on a
/// clock that only runs while frames are drawn.
const NOTICE_TICK: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    #[default]
    Downloads,
    Catalog,
    Library,
    Extensions,
    Settings,
}

impl Section {
    const ALL: [Self; 5] = [
        Self::Downloads,
        Self::Catalog,
        Self::Library,
        Self::Extensions,
        Self::Settings,
    ];

    /// The section's name, as its tab shows it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Downloads => "Downloads",
            Self::Catalog => "Catalog",
            Self::Library => "Library",
            Self::Extensions => "Extensions",
            Self::Settings => "Settings",
        }
    }

    /// The section that shows a page of the engine.
    fn of(page: Page) -> Self {
        match page {
            Page::Downloads => Self::Downloads,
            Page::Catalog => Self::Catalog,
            Page::Library => Self::Library,
            Page::Extensions => Self::Extensions,
            Page::Settings => Self::Settings,
        }
    }

    fn page(self) -> Page {
        match self {
            Self::Downloads => Page::Downloads,
            Self::Catalog => Page::Catalog,
            Self::Library => Page::Library,
            Self::Extensions => Page::Extensions,
            Self::Settings => Page::Settings,
        }
    }
}

#[derive(Clone, Copy)]
enum DialogKind {
    Output,
    Packages,
    Export,
}

/// A native dialog, open on a thread of its own so that the player goes on.
struct Picker {
    kind: DialogKind,
    task: JoinHandle<Vec<PathBuf>>,
}

/// What a click asks for, done once the page is drawn: the page reads the engine's state
/// while it draws.
type Action = Box<dyn FnOnce(&mut FlacoraState)>;

/// The actions of one frame, in the order of the clicks.
#[derive(Default)]
struct Actions(Vec<Action>);

impl Actions {
    fn push(&mut self, action: impl FnOnce(&mut FlacoraState) + 'static) {
        self.0.push(Box::new(action));
    }

    /// An action on the engine alone.
    fn app(&mut self, action: impl FnOnce(&mut App) + 'static) {
        self.push(move |state| action(&mut state.app));
    }
}

/// A cover to show.
#[derive(Clone, Copy)]
enum CoverRef<'a> {
    /// One Flacora keeps in its cache, by its file: a job's, a history entry's.
    Cached(&'a str),
    /// A catalog's artwork, by its address.
    Catalog(&'a str),
}

impl CoverRef<'_> {
    fn key(&self) -> &str {
        match self {
            Self::Cached(key) | Self::Catalog(key) => key,
        }
    }
}

/// A cover drawn before Flacora had loaded it: asked for once the page is drawn.
enum Wanted {
    Cached(String),
    Catalog(String),
}

/// The covers of the queue, the history and the catalogs as egui textures. Flacora loads and
/// decodes them; a texture is made from its pixels, scaled down, the first time it is drawn.
#[derive(Default)]
struct Covers {
    textures: HashMap<String, TextureHandle>,
    /// The textures' keys, oldest first.
    order: VecDeque<String>,
    wanted: Vec<Wanted>,
}

impl Covers {
    fn get(&mut self, ctx: &egui::Context, app: &App, cover: Option<CoverRef<'_>>) -> Cover {
        let Some(cover) = cover else {
            return Cover::Missing;
        };
        let key = cover.key();
        if let Some(texture) = self.textures.get(key) {
            return Cover::Ready(SizedTexture::from_handle(texture));
        }
        let image = match cover {
            CoverRef::Cached(path) => app.images.get(path),
            CoverRef::Catalog(url) => app.catalog.artwork(url),
        };
        let Some(image) = image else {
            // Not loaded yet (Flacora itself drops a second request for the same cover).
            self.wanted.push(match cover {
                CoverRef::Cached(path) => Wanted::Cached(path.to_owned()),
                CoverRef::Catalog(url) => Wanted::Catalog(url.to_owned()),
            });
            return Cover::Loading;
        };
        if image.error().is_some() {
            return Cover::Missing;
        }
        let Some(pixels) = image
            .pixels()
            .to_rgba()
            .and_then(|(width, height, rgba)| texture_image(width, height, rgba))
        else {
            return Cover::Loading;
        };
        let texture = ctx.load_texture(format!("flacora-{key}"), pixels, TextureOptions::LINEAR);
        let shown = Cover::Ready(SizedTexture::from_handle(&texture));
        self.textures.insert(key.to_owned(), texture);
        self.order.push_back(key.to_owned());
        while self.textures.len() > TEXTURE_LIMIT {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.textures.remove(&oldest);
        }
        shown
    }
}

/// Rune's decoded pixels as an egui image no larger than [`TEXTURE_SIDE`].
fn texture_image(width: u32, height: u32, rgba: Vec<u8>) -> Option<ColorImage> {
    if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
        return None;
    }
    let longest = width.max(height);
    if longest <= TEXTURE_SIDE {
        return Some(ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            &rgba,
        ));
    }
    let scaled =
        |side: u32| (u64::from(side) * u64::from(TEXTURE_SIDE) / u64::from(longest)) as u32;
    let full = image::RgbaImage::from_raw(width, height, rgba)?;
    let small = image::imageops::thumbnail(&full, scaled(width).max(1), scaled(height).max(1));
    Some(ColorImage::from_rgba_unmultiplied(
        [small.width() as usize, small.height() as usize],
        small.as_raw(),
    ))
}

/// The host state not owned by Flacora itself: egui textures, dialogs and what the page asks
/// the player for.
pub struct FlacoraState {
    pub app: App,
    clock: f64,
    last_poll: Option<Instant>,
    picker: Option<Picker>,
    covers: Covers,
    /// Whether the page was drawn in the last frame.
    visible: bool,
    library_confirm_clear: bool,
    /// Files to play in RustMusic, asked for by the page.
    play_files: Vec<PathBuf>,
    /// A download landed since the player last looked.
    pub(crate) music_changed: bool,
    /// The thread preparing Flacora's data folder, and the waker to connect Flacora with once
    /// it is done.
    preparing: Option<(JoinHandle<()>, flacora::app::Waker)>,
}

impl FlacoraState {
    /// Flacora with its data in `home` (Flacora's usual folder when `None`). A `home` is
    /// prepared first on a thread of its own (see [`flacora_setup::prepare`]): the old data
    /// copied from `import`, the default settings, the `bundled` extensions. Flacora loads once
    /// that is done, and the player does not wait for it.
    pub fn new(
        ctx: &egui::Context,
        home: Option<PathBuf>,
        import: Option<PathBuf>,
        bundled: BundledExtensions,
        music_folder: Option<PathBuf>,
    ) -> Self {
        let mut app = App::default();
        let repaint = ctx.clone();
        let waker: flacora::app::Waker = std::sync::Arc::new(move || repaint.request_repaint());
        let mut preparing = None;
        if let Some(home) = home {
            app.paths.root = home.clone();
            let setup = Setup {
                home,
                import,
                bundled,
                music_folder: music_folder.clone(),
            };
            let fallback = setup.clone();
            let done = waker.clone();
            let spawned = std::thread::Builder::new()
                .name("flacora-setup".to_owned())
                .spawn(move || {
                    flacora_setup::prepare(&setup);
                    done();
                });
            match spawned {
                Ok(task) => preparing = Some((task, waker.clone())),
                Err(error) => {
                    log::warn!("no thread to prepare Flacora's data folder: {error}");
                    flacora_setup::prepare(&fallback);
                }
            }
        }
        if preparing.is_none() {
            app.connect(waker);
        }
        app.sync_music_folder(music_folder);
        Self {
            app,
            clock: 0.0,
            last_poll: None,
            picker: None,
            covers: Covers::default(),
            visible: false,
            library_confirm_clear: false,
            play_files: Vec::new(),
            music_changed: false,
            preparing,
        }
    }

    /// The section shown: the engine's own page.
    pub fn section(&self) -> Section {
        Section::of(self.app.page)
    }

    /// Takes what Flacora's threads sent since the last frame, and the answer of an open
    /// dialog.
    pub fn poll(&mut self, ctx: &egui::Context) {
        if self
            .preparing
            .as_ref()
            .is_some_and(|(task, _)| task.is_finished())
            && let Some((task, waker)) = self.preparing.take()
        {
            if task.join().is_err() {
                log::warn!("preparing Flacora's data folder failed");
            }
            self.app.connect(waker);
        }
        let now = Instant::now();
        self.clock += now
            .duration_since(self.last_poll.unwrap_or(now))
            .as_secs_f64()
            .min(0.25);
        self.last_poll = Some(now);
        let mut tx = flacora::app::Tx::default();
        // The history as it is loaded at the start is not a download.
        let before = self.app.loaded.then(|| newest(&self.app));
        self.app.drain_with(self.clock, &mut tx);
        if let Some((count, date)) = before {
            let (count_now, date_now) = newest(&self.app);
            self.music_changed |= count_now > count || date_now > date;
        }
        self.app.tick_notifications(self.clock, &mut tx);
        if self.app.notice.is_some() || self.app.info.is_some() {
            ctx.request_repaint_after(NOTICE_TICK);
        }
        self.take_picked();
    }

    /// Acts on the answer of the native dialog, once it has one. Looking is a short check
    /// that never waits.
    fn take_picked(&mut self) {
        if !self
            .picker
            .as_ref()
            .is_some_and(|picker| picker.task.is_finished())
        {
            return;
        }
        let Some(picker) = self.picker.take() else {
            return;
        };
        let Ok(paths) = picker.task.join() else {
            return;
        };
        match picker.kind {
            DialogKind::Output => {
                if let Some(path) = paths.into_iter().next() {
                    self.app.set_use_music_folder(false, None);
                    self.app.set_output(path);
                }
            }
            DialogKind::Packages => self.app.install_files(&paths),
            DialogKind::Export => {
                if let Some(path) = paths.into_iter().next() {
                    self.app.export_library_to(path);
                }
            }
        }
    }

    /// Keeps Flacora's download folder on RustMusic's music folder, when it follows it.
    pub(crate) fn sync_music_folder(&mut self, folder: Option<&Path>) {
        if self.app.settings.use_music_folder
            && let Some(folder) = folder
            && self.app.settings.output != folder
        {
            self.app.set_output(folder.to_path_buf());
        }
    }

    /// Tells whether the page is shown in this frame. The files of the history are looked at
    /// again when the page opens on it (not at every frame: each look reads the disk and wakes
    /// the window when it is done).
    pub(crate) fn set_visible(&mut self, visible: bool) {
        if visible && !self.visible && self.section() == Section::Library {
            self.app.refresh_library_files();
        }
        self.visible = visible;
    }

    fn select(&mut self, section: Section) {
        self.app.page = section.page();
        self.app.dismiss_page_overlays();
        self.library_confirm_clear = false;
        if section == Section::Library {
            self.app.refresh_library_files();
        }
    }

    fn choose_folder(&mut self) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Save Downloads To")
            .set_directory(self.app.settings.output.clone())
            .pick_folder();
        self.spawn_picker(DialogKind::Output, move || {
            flacora::app::block_on(dialog)
                .map(|folder| vec![folder.path().to_path_buf()])
                .unwrap_or_default()
        });
    }

    fn choose_packages(&mut self) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Select Extension Packages")
            .add_filter("Extension Packages (*.fext)", &[store::PACKAGE])
            .pick_files();
        self.spawn_picker(DialogKind::Packages, move || {
            flacora::app::block_on(dialog)
                .into_iter()
                .flatten()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
    }

    fn export_library(&mut self) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Export Library")
            .set_directory(self.app.settings.output.clone())
            .set_file_name("flacora-library.csv")
            .add_filter("CSV Spreadsheet (*.csv)", &["csv"])
            .add_filter("JSON (*.json)", &["json"])
            .save_file();
        self.spawn_picker(DialogKind::Export, move || {
            flacora::app::block_on(dialog)
                .map(|file| vec![file.path().to_path_buf()])
                .unwrap_or_default()
        });
    }

    /// Opens a native dialog on a thread of its own; one at a time.
    fn spawn_picker(
        &mut self,
        kind: DialogKind,
        work: impl FnOnce() -> Vec<PathBuf> + Send + 'static,
    ) {
        if self.picker.is_some() {
            return;
        }
        match std::thread::Builder::new()
            .name("rustmusic-flacora-picker".into())
            .spawn(work)
        {
            Ok(task) => self.picker = Some(Picker { kind, task }),
            Err(error) => log::warn!("no thread for Flacora's file dialog: {error}"),
        }
    }
}

/// The number of downloads in the history and the date of the newest: both only grow when a
/// download lands.
fn newest(app: &App) -> (usize, u64) {
    (
        app.history.len(),
        app.history.first().map_or(0, |entry| entry.date),
    )
}

impl PlayerApp {
    pub(crate) fn flacora_page(&mut self, ui: &mut Ui) {
        self.flacora.tabs(ui);
        ui.add_space(12.0);
        let (reach, padding, _) = self.page_reach();
        let music_folder = self.settings.music_folder.as_deref();
        let flacora = &mut self.flacora;
        let scrolled = widgets::edge_scroll(ui, reach, padding, |ui, margin| {
            ScrollArea::vertical()
                // Each section keeps its own place.
                .id_salt(("flacora-page", flacora.section()))
                .auto_shrink([false, false])
                .content_margin(margin)
                .show(ui, |ui| flacora.show(ui, music_folder))
        });
        self.page_scroll_rect = Some(scrolled.inner_rect);
        self.flacora_play_files();
    }

    /// Plays in RustMusic the files the page asked for.
    fn flacora_play_files(&mut self) {
        if self.flacora.play_files.is_empty() {
            return;
        }
        let mut tracks = Vec::new();
        for path in std::mem::take(&mut self.flacora.play_files) {
            match rustmusic_core::library::read_info(&path) {
                Ok(info) => {
                    let size = std::fs::metadata(&path).map_or(0, |metadata| metadata.len());
                    tracks.push(rustmusic_core::library::track_from(&path, size, &info));
                }
                Err(error) => self.notify(format!("Could not play {}: {error}", path.display())),
            }
        }
        if !tracks.is_empty() {
            self.playback.play_list(tracks, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_covers_become_small_textures() {
        let pixels = vec![200_u8; 600 * 300 * 4];
        let small = texture_image(600, 300, pixels).unwrap();
        assert_eq!(
            [small.width(), small.height()],
            [TEXTURE_SIDE as usize, TEXTURE_SIDE as usize / 2]
        );
        let kept = texture_image(64, 64, vec![9_u8; 64 * 64 * 4]).unwrap();
        assert_eq!([kept.width(), kept.height()], [64, 64]);
        // Pixels that do not match the size are refused, not drawn.
        assert!(texture_image(64, 64, vec![0_u8; 16]).is_none());
        assert!(texture_image(0, 64, Vec::new()).is_none());
    }
}
