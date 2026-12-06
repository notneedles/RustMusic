//! Flacora inside RustMusic.
//!
//! Flacora owns its extension engine, queue and persistence. This module adapts Rune's event
//! loop to egui and draws the whole application as one RustMusic page, with in-page sections.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, ColorImage, CornerRadius, Frame, Layout, Margin, ProgressBar, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2, vec2,
};
use flacora::app::{App, ConfirmAction, LibrarySort, NotificationKind, Page, QueueFilter};
use flacora::catalog::{Item, Kind as CatalogKind};
use flacora::jobs::{Job, Status};
use flacora::library::Entry;
use flacora::output::{Filename, Folders, Layout as OutputLayout};
use flacora::services;
use flacora::store::{self, ExtensionStatus, Installed};

use crate::app::PlayerApp;
use crate::pages::{BOTTOM_ROOM, settings_group};
use crate::theme::{CARD_RADIUS, Palette, Weight, font};
use crate::widgets::{self, Icon, IconLook};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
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

    fn backend_page(self) -> Page {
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

struct Picker {
    kind: DialogKind,
    _started: Instant,
    task: Option<std::thread::JoinHandle<Vec<PathBuf>>>,
}

#[derive(Clone)]
struct CoverRequest {
    url: String,
    kind: CoverKind,
}

#[derive(Clone)]
enum CoverKind {
    Flacora(String),
    Catalog(String),
}

/// The host state not owned by Flacora itself: egui textures, dialogs and in-page filters.
pub struct FlacoraState {
    pub app: App,
    pub section: Section,
    clock: f64,
    last_poll: Option<Instant>,
    picker: Option<Picker>,
    textures: HashMap<String, TextureHandle>,
    texture_order: VecDeque<String>,
    cover_requests: HashSet<String>,
    library_confirm_clear: bool,
    play_files: Vec<PathBuf>,
    pub(crate) music_changed: bool,
    notice_until: Option<(Instant, bool)>,
    notice_signature: Option<(Option<String>, Option<String>)>,
}

impl FlacoraState {
    pub fn new(ctx: &egui::Context, home: Option<PathBuf>, music_folder: Option<PathBuf>) -> Self {
        let mut app = App::default();
        if let Some(home) = home {
            app.paths.root = home;
        }
        let repaint = ctx.clone();
        let waker: flacora::app::Waker = std::sync::Arc::new(move || repaint.request_repaint());
        app.connect(waker);
        let mut state = Self {
            app,
            section: Section::default(),
            clock: 0.0,
            last_poll: None,
            picker: None,
            textures: HashMap::new(),
            texture_order: VecDeque::new(),
            cover_requests: HashSet::new(),
            library_confirm_clear: false,
            play_files: Vec::new(),
            music_changed: false,
            notice_until: None,
            notice_signature: None,
        };
        state.app.sync_music_folder(music_folder);
        state
    }

    pub fn poll(&mut self) {
        let now = Instant::now();
        self.clock += now
            .duration_since(self.last_poll.unwrap_or(now))
            .as_secs_f64()
            .min(0.25);
        self.last_poll = Some(now);
        let mut tx = flacora::app::Tx::default();
        let previous_history = self.app.history.len();
        let mut music_changed = false;
        self.app.drain_with(self.clock, &mut tx);
        if self.app.history.len() != previous_history {
            music_changed = true;
        }
        self.music_changed = self.music_changed || music_changed;
        self.app.tick_notifications(self.clock, &mut tx);
        if self.app.notice.is_some() || self.app.info.is_some() {
            let signature = Some((
                self.app.notice.as_ref().map(|note| note.message.clone()),
                self.app.info.as_ref().map(|note| note.message.clone()),
            ));
            if self.notice_signature != signature {
                self.notice_signature = signature;
                self.notice_until = Some((now + Duration::from_secs(6), self.app.notice.is_some()));
            }
            if self.notice_until.is_none() {
                self.notice_until = Some((now + Duration::from_secs(6), self.app.notice.is_some()));
            }
        }
        if self.app.notice.is_none() && self.app.info.is_none() {
            self.notice_until = None;
            self.notice_signature = None;
        } else if self.notice_until.is_none() {
            self.notice_until = Some((now + Duration::from_secs(6), self.app.notice.is_some()));
        }
        // Poll the native dialog with a short, nonblocking check. This does not hold up the UI.
        if self.picker.as_ref().is_some_and(|picker| {
            picker
                .task
                .as_ref()
                .is_some_and(std::thread::JoinHandle::is_finished)
        }) && let Some(mut picker) = self.picker.take()
            && let Some(task) = picker.task.take()
            && let Ok(paths) = task.join()
        {
            match picker.kind {
                DialogKind::Output => {
                    if let Some(path) = paths.first() {
                        self.app.set_use_music_folder(false, None);
                        self.app.set_output(path.clone());
                    }
                }
                DialogKind::Packages => self.app.install_files(&paths),
                DialogKind::Export => {
                    if let Some(path) = paths.first().cloned() {
                        let entries: Vec<Entry> = self
                            .app
                            .filtered_history()
                            .into_iter()
                            .map(|(_, entry)| entry.clone())
                            .collect();
                        self.app.background(move || {
                            let result = flacora::library::export_entries(&path, &entries)
                                .map(|count| (path, count));
                            flacora::app::Msg::LibraryExported(result)
                        });
                    }
                }
            }
        }
        if self.notice_until.is_some_and(|(until, _)| now >= until) {
            self.app.notice = None;
            self.app.info = None;
            self.app.undo = None;
            self.notice_until = None;
            self.notice_signature = None;
        }
    }

    pub(crate) fn sync_music_folder(&mut self, folder: Option<PathBuf>) {
        self.app.sync_music_folder(folder);
    }

    pub(crate) fn select_visible(&mut self) {
        self.app.page = self.section.backend_page();
        if self.section == Section::Library {
            self.app.refresh_library_files();
        }
    }

    fn select(&mut self, section: Section) {
        self.section = section;
        self.app.page = section.backend_page();
        self.app.dismiss_page_overlays();
        if section == Section::Library {
            self.app.refresh_library_files();
        }
    }

    fn change_text(&mut self, changed: bool) {
        if changed {
            self.app.set_batch_service(None);
        }
    }

    fn choose_folder(&mut self) {
        if self.picker.is_some() {
            return;
        }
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
        if self.picker.is_some() {
            return;
        }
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

    fn spawn_picker(
        &mut self,
        kind: DialogKind,
        work: impl FnOnce() -> Vec<PathBuf> + Send + 'static,
    ) {
        if let Ok(task) = std::thread::Builder::new()
            .name("rustmusic-flacora-picker".into())
            .spawn(work)
        {
            self.picker = Some(Picker {
                kind,
                _started: Instant::now(),
                task: Some(task),
            });
        }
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

    fn texture(
        &mut self,
        ui: &mut Ui,
        key: &str,
        request: Option<CoverRequest>,
    ) -> Option<TextureHandle> {
        let ctx = ui.ctx().clone();
        let app = &mut self.app;
        if !self.textures.contains_key(key) {
            let bytes = match &request {
                Some(CoverRequest {
                    kind: CoverKind::Flacora(path),
                    ..
                }) => app.images.get(path).and_then(image_bytes),
                Some(CoverRequest {
                    kind: CoverKind::Catalog(url),
                    ..
                }) => app.catalog.artwork(url).and_then(image_bytes),
                None => None,
            };
            if let Some((width, height, rgba)) = bytes {
                let size = [width as usize, height as usize];
                let texture = ctx.load_texture(
                    format!("flacora-{key}"),
                    ColorImage::from_rgba_unmultiplied(size, &rgba),
                    TextureOptions::LINEAR,
                );
                self.textures.insert(key.to_owned(), texture);
                self.texture_order.push_back(key.to_owned());
                while self.textures.len() > 192 {
                    let Some(old) = self.texture_order.pop_front() else {
                        break;
                    };
                    self.textures.remove(&old);
                }
            }
        }
        if let Some(CoverRequest { url, kind }) = request
            && !self.textures.contains_key(key)
            && self.cover_requests.insert(key.to_owned())
        {
            match kind {
                CoverKind::Flacora(path) => app.request_history_cover(&path),
                CoverKind::Catalog(url) => app.request_catalog_artwork(&url),
            }
            // `url` is the stable artwork identity; keys distinguish jobs and history rows.
            let _ = url;
        }
        self.textures.get(key).cloned()
    }
}

/// Convert Rune's decoded RGBA pixels to egui without waiting for an unfinished decode.
fn image_bytes(image: &flacora::app::Image) -> Option<(u32, u32, Vec<u8>)> {
    if image.error().is_some() {
        return None;
    }
    image
        .pixels()
        .to_rgba()
        .filter(|(width, height, _)| *width > 0 && *height > 0)
}

impl PlayerApp {
    pub(crate) fn flacora_page(&mut self, ui: &mut Ui) {
        self.flacora
            .sync_music_folder(self.settings.music_folder.clone());
        self.flacora_play_files();
        let (reach, padding, _) = self.page_reach();
        let scrolled = widgets::edge_scroll(ui, reach, padding, |ui, margin| {
            ScrollArea::vertical()
                .id_salt("flacora-page")
                .auto_shrink([false, false])
                .content_margin(margin)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.flacora_section_tabs(ui);
                    ui.add_space(18.0);
                    match self.flacora.section {
                        Section::Downloads => self.flacora_downloads(ui),
                        Section::Catalog => self.flacora_catalog(ui),
                        Section::Library => self.flacora_library(ui),
                        Section::Extensions => self.flacora_extensions(ui),
                        Section::Settings => self.flacora_settings(ui),
                    }
                    if self.flacora.app.notice.is_some() || self.flacora.app.info.is_some() {
                        ui.add_space(8.0);
                        self.flacora_notifications(ui);
                    }
                    ui.add_space(BOTTOM_ROOM);
                })
        });
        self.page_scroll_rect = Some(scrolled.inner_rect);
    }

    fn flacora_play_files(&mut self) {
        let paths: Vec<PathBuf> = std::mem::take(&mut self.flacora.play_files);
        for path in paths {
            match rustmusic_core::library::read_info(&path) {
                Ok(info) => {
                    let size = std::fs::metadata(&path).map_or(0, |metadata| metadata.len());
                    let track = rustmusic_core::library::track_from(&path, size, &info);
                    self.playback.play_list(vec![track], 0);
                }
                Err(error) => self.notify(format!("Could not play {}: {error}", path.display())),
            }
        }
    }

    fn flacora_section_tabs(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let selected = self.flacora.section;
            if let Some(section) = widgets::segmented(
                ui,
                &Section::ALL.map(|section| (section, section.label())),
                selected,
            ) {
                self.flacora.select(section);
            }
        });
    }

    fn choice_chip(ui: &mut Ui, group: &str, label: &str, selected: bool) -> Response {
        let palette = widgets::palette(ui);
        ui.push_id(group, |ui| {
            ui.style_mut().visuals.widgets.inactive.bg_fill = if selected {
                palette.selected
            } else {
                palette.raised2
            };
            ui.selectable_label(selected, label)
        })
        .inner
    }

    fn flacora_downloads(&mut self, ui: &mut Ui) {
        section_intro(
            ui,
            "Download lossless music",
            "Paste track or collection links. Flacora's installed extensions handle the rest.",
        );
        card(ui, |ui| {
            let has_links = !self.flacora.app.url.text.trim().is_empty();
            ui.horizontal(|ui| {
                let available = (ui.available_width() - 150.0).max(160.0);
                let edit = ui.add_sized(
                    [available, 42.0],
                    egui::TextEdit::multiline(&mut self.flacora.app.url.text)
                        .desired_rows(1)
                        .hint_text("Paste Track or Collection Links…")
                        .margin(Margin::symmetric(12, 8)),
                );
                self.flacora.change_text(edit.changed());
                if edit.has_focus()
                    && ui.input(|input| {
                        input.key_pressed(egui::Key::Enter) && !input.modifiers.shift
                    })
                {
                    self.flacora.app.enqueue();
                }
                let collection = self.flacora.app.url.text.split_whitespace().count() == 1
                    && flacora::catalog::is_catalog_url(self.flacora.app.url.text.trim());
                let label = if collection { "Browse" } else { "Download" };
                if ui
                    .add_enabled(
                        has_links && self.flacora.app.importing == 0,
                        egui::Button::new(RichText::new(label).font(font(Weight::Semibold, 14.0)))
                            .min_size(vec2(124.0, 40.0)),
                    )
                    .clicked()
                {
                    self.flacora.app.enqueue();
                }
                self.flacora_sync_section();
            });
            ui.add_space(8.0);
            self.flacora_route(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Save to")
                        .small()
                        .color(widgets::palette(ui).weak_text),
                );
                ui.add(
                    egui::Label::new(self.flacora.app.settings.output.display().to_string())
                        .truncate(),
                );
                if ui.small_button("Open folder").clicked() {
                    self.flacora.app.open_output();
                }
            });
        });
        ui.add_space(18.0);
        let active = self.flacora.app.active_jobs();
        let mut queue_head = format!("Queue · {} active", active);
        if self.flacora.app.jobs.is_empty() {
            queue_head = "Queue".to_owned();
        }
        ui.horizontal_wrapped(|ui| {
            widgets::section_heading(ui, &queue_head, None);
            if self
                .flacora
                .app
                .jobs
                .iter()
                .any(|job| matches!(job.status, Status::Queued))
            {
                let label = if self.flacora.app.queue_paused {
                    "Resume Queue"
                } else {
                    "Pause Queue"
                };
                if ui.small_button(label).clicked() {
                    self.flacora.app.toggle_queue_pause();
                }
            }
            if self
                .flacora
                .app
                .jobs
                .iter()
                .any(|job| matches!(job.status, Status::Failed(_) | Status::Cancelled))
                && ui.small_button("Retry Failed").clicked()
            {
                self.flacora.app.retry_failed_jobs();
            }
            if self.flacora.app.jobs.iter().any(Job::is_finished)
                && ui.small_button("Clear Finished").clicked()
            {
                self.flacora.app.clear_finished();
            }
        });
        ui.add_space(8.0);
        if self.flacora.app.jobs.is_empty() {
            empty_state(
                ui,
                if self.flacora.app.installed.is_empty() && self.flacora.app.loaded {
                    "Install a Flacora extension in Extensions, then paste a music link."
                } else {
                    "Nothing in the queue. Paste a link above to begin."
                },
            );
        }
        let filters = [
            QueueFilter::All,
            QueueFilter::Active,
            QueueFilter::Choosing,
            QueueFilter::Failed,
            QueueFilter::Done,
        ];
        if !self.flacora.app.jobs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in filters
                    .into_iter()
                    .zip(["All", "Active", "Choosing", "Failed", "Done"])
                {
                    if Self::choice_chip(
                        ui,
                        "flacora-queue-filter",
                        label,
                        self.flacora.app.queue_filter == filter,
                    )
                    .clicked()
                    {
                        self.flacora.app.queue_filter = filter;
                    }
                }
            });
        }
        let ids: Vec<u64> = self
            .flacora
            .app
            .jobs
            .iter()
            .filter(|job| match self.flacora.app.queue_filter {
                QueueFilter::All => true,
                QueueFilter::Active => matches!(job.status, Status::Queued | Status::Running),
                QueueFilter::Choosing => job.status == Status::Choosing,
                QueueFilter::Failed => matches!(job.status, Status::Failed(_) | Status::Cancelled),
                QueueFilter::Done => job.status == Status::Done,
            })
            .map(|job| job.id)
            .collect();
        for id in ids {
            self.flacora_job(ui, id);
        }
        if self.flacora.app.confirm_action == Some(ConfirmAction::CancelAll) {
            self.flacora_cancel_confirm(ui);
        }
    }

    fn flacora_sync_section(&mut self) {
        self.flacora.section = match self.flacora.app.page {
            Page::Downloads => Section::Downloads,
            Page::Catalog => Section::Catalog,
            Page::Library => Section::Library,
            Page::Extensions => Section::Extensions,
            Page::Settings => Section::Settings,
        };
    }

    fn flacora_route(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        if !self.flacora.app.loaded {
            ui.label(RichText::new("Loading extensions…").color(palette.weak_text));
            return;
        }
        let Some(host) = self.flacora.app.host() else {
            ui.label(
                RichText::new(
                    "Compatible with Tidal, Qobuz, Amazon Music, Deezer and link resolvers.",
                )
                .small()
                .color(palette.weak_text),
            );
            return;
        };
        if let Some(service) = services::detect(&host) {
            service_chip(ui, service.name, palette);
        }
        let candidates = self.flacora.app.candidates_for(&host);
        if candidates.is_empty() {
            if let Some(resolver) = self.flacora.app.resolver_for(&host) {
                ui.label(
                    RichText::new(format!(
                        "{} finds this track on an available download service.",
                        resolver.manifest.name
                    ))
                    .small()
                    .color(palette.weak_text),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "No installed extension handles {host}. Install one under Extensions."
                    ))
                    .small()
                    .color(palette.warning),
                );
            }
            return;
        }
        let selected = self
            .flacora
            .app
            .selected_for(&host)
            .map(|item| item.manifest.id.clone());
        let service_key = App::service_key(&host);
        let mut picker = None;
        if candidates.len() > 1
            && let Some(selected) = selected.as_deref()
        {
            egui::ComboBox::from_id_salt("flacora-downloader")
                .selected_text(
                    candidates
                        .iter()
                        .find(|item| item.manifest.id == selected)
                        .map_or("Downloader", |item| item.manifest.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    for candidate in candidates {
                        if ui
                            .selectable_label(
                                candidate.manifest.id == selected,
                                &candidate.manifest.name,
                            )
                            .clicked()
                        {
                            picker = Some(candidate.manifest.id.clone());
                        }
                    }
                });
        }
        if let Some(selected) = self.flacora.app.selected_for(&host).cloned() {
            let id = selected.manifest.id.clone();
            for option in &selected.manifest.options {
                let mut current = self.flacora.app.pick_index(&id, option);
                let old = current;
                egui::ComboBox::from_id_salt(format!("flacora-option-{id}-{}", option.key))
                    .selected_text(
                        option
                            .choices
                            .get(current)
                            .map_or(&option.label, |choice| &choice.label),
                    )
                    .show_ui(ui, |ui| {
                        for (index, choice) in option.choices.iter().enumerate() {
                            ui.selectable_value(&mut current, index, &choice.label);
                        }
                    });
                if current != old {
                    self.flacora.app.set_pick(&id, &option.key, current);
                }
            }
        }
        if let Some(picker) = picker {
            self.flacora.app.set_preferred(&service_key, Some(picker));
        }
    }

    fn flacora_job(&mut self, ui: &mut Ui, id: u64) {
        let Some(job) = self
            .flacora
            .app
            .jobs
            .iter()
            .find(|job| job.id == id)
            .map(clone_job)
        else {
            return;
        };
        let palette = widgets::palette(ui);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                self.flacora_artwork(ui, job.cover_request(), 54.0);
                ui.vertical(|ui| {
                    ui.set_min_width((ui.available_width() - 260.0).max(120.0));
                    ui.label(
                        RichText::new(job.title.as_deref().unwrap_or(job.url.as_str()))
                            .font(font(Weight::Semibold, 14.5)),
                    );
                    let detail = [
                        job.artist.as_deref(),
                        job.service.map(|service| service.name),
                        job.quality.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .filter(|value| !value.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                    ui.label(
                        RichText::new(if detail.is_empty() {
                            job.extension.manifest.name.clone()
                        } else {
                            detail
                        })
                        .small()
                        .color(palette.weak_text),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(
                        ui,
                        Icon::Close,
                        "Remove from Queue",
                        30.0,
                        IconLook::Plain,
                    )
                    .clicked()
                    {
                        self.flacora.app.remove_job(id);
                    }
                    if !matches!(job.status, Status::Done)
                        && widgets::icon_button(
                            ui,
                            Icon::Close,
                            "Cancel Download",
                            30.0,
                            IconLook::Plain,
                        )
                        .clicked()
                    {
                        self.flacora.app.cancel_job(id);
                    }
                });
            });
            ui.add_space(4.0);
            let (status, colour, progress) = match &job.status {
                Status::Queued => ("Queued", palette.weak_text, None),
                Status::Running => (
                    job.stage.as_deref().unwrap_or("Downloading…"),
                    palette.accent_text,
                    job.progress,
                ),
                Status::Choosing => ("Choose a download service", palette.warning, None),
                Status::Done => ("Download complete", palette.accent_text, Some(1.0)),
                Status::Failed(error) => (error.as_str(), palette.warning, None),
                Status::Cancelled => ("Cancelled", palette.weak_text, None),
            };
            ui.label(RichText::new(status).small().color(colour));
            if let Some(progress) = progress {
                ui.add(
                    ProgressBar::new(progress.clamp(0.0, 1.0))
                        .desired_height(4.0)
                        .corner_radius(2),
                );
            } else if job.status == Status::Running {
                ui.add(
                    ProgressBar::new(0.0)
                        .animate(true)
                        .desired_height(4.0)
                        .corner_radius(2),
                );
            }
            if job.status == Status::Choosing {
                ui.horizontal_wrapped(|ui| {
                    for (index, choice) in job.choices.iter().enumerate() {
                        if ui
                            .button(format!(
                                "{} · {}",
                                choice.service.name, choice.downloader_name
                            ))
                            .clicked()
                        {
                            self.flacora.app.choose(id, index);
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if matches!(job.status, Status::Failed(_) | Status::Cancelled)
                    && ui.small_button("Retry").clicked()
                {
                    self.flacora.app.retry_job(id);
                }
                if let Some(file) = job.main_file().map(ToOwned::to_owned) {
                    if ui.small_button("Play").clicked() {
                        self.flacora.play_files.push(PathBuf::from(&file));
                    }
                    if ui.small_button("Show in folder").clicked() {
                        self.flacora.app.reveal(&file);
                    }
                }
                if job.status == Status::Queued && ui.small_button("Move to Top").clicked() {
                    self.flacora.app.move_job_to_top(id);
                }
                if ui
                    .small_button(if job.show_log { "Hide Log" } else { "Show Log" })
                    .clicked()
                {
                    self.flacora.app.toggle_log(id);
                }
            });
            if job.show_log {
                ui.add_space(6.0);
                Frame::new()
                    .fill(palette.background)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("flacora-log", id))
                            .max_height(180.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(job.log.join("\n")).monospace().small(),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            }
        });
        ui.add_space(8.0);
    }

    fn flacora_cancel_confirm(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label("Cancel every active and queued download?");
            if ui.button("Cancel All").clicked() {
                self.flacora.app.cancel_all_jobs();
                self.flacora.app.confirm_action = None;
            }
            if ui.button("Keep Downloading").clicked() {
                self.flacora.app.confirm_action = None;
            }
        });
    }

    fn flacora_artwork(&mut self, ui: &mut Ui, request: Option<CoverRequest>, size: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let key = request
            .as_ref()
            .map_or("missing".to_owned(), |request| request.url.clone());
        let texture = self.flacora.texture(ui, &key, request);
        cover_at(ui, rect, texture.as_ref());
    }

    fn flacora_catalog(&mut self, ui: &mut Ui) {
        section_intro(
            ui,
            "Browse music catalogs",
            "Search installed providers, open collections and send selected tracks to Downloads.",
        );
        let providers: Vec<String> = self
            .flacora
            .app
            .catalog_providers()
            .map(|provider| provider.manifest.id.clone())
            .collect();
        if providers.is_empty() && self.flacora.app.loaded {
            empty_state(
                ui,
                "Install a catalog extension under Extensions to search and browse your services.",
            );
        } else {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for id in providers {
                        let raw_name = self
                            .flacora
                            .app
                            .installed
                            .iter()
                            .find(|item| item.manifest.id == id)
                            .map_or(id.as_str(), |item| item.manifest.name.as_str());
                        let name = raw_name.strip_suffix(" Web").unwrap_or(raw_name).to_owned();
                        let chosen = self
                            .flacora
                            .app
                            .chosen_catalog_provider()
                            .is_some_and(|provider| provider.manifest.id == id);
                        if Self::choice_chip(ui, "flacora-catalog-provider", &name, chosen)
                            .clicked()
                        {
                            self.flacora.app.catalog.select_provider(id.clone());
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let room = (ui.available_width() - 186.0).max(140.0);
                    let response = ui.add_sized(
                        [room, 36.0],
                        egui::TextEdit::singleline(&mut self.flacora.app.catalog.input.text)
                            .hint_text("Search or Paste a Music Link…"),
                    );
                    if (response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                        || ui.button("Go").clicked()
                    {
                        self.flacora.app.submit_catalog();
                    }
                    if ui.button("Home Feed").clicked() {
                        self.flacora.app.toggle_catalog_home();
                    }
                    self.flacora_sync_section();
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            if self.flacora.app.catalog.can_go_back() && ui.small_button("Back").clicked() {
                self.flacora.app.catalog.back();
            }
            if self.flacora.app.catalog.busy() {
                ui.spinner();
                ui.label(RichText::new("Loading catalog…").color(widgets::palette(ui).weak_text));
                if ui.small_button("Cancel").clicked() {
                    self.flacora.app.catalog.cancel();
                }
            }
        });
        if let Some(error) = self.flacora.app.catalog.error.clone() {
            ui.label(RichText::new(error).color(widgets::palette(ui).warning));
            if self.flacora.app.catalog.can_retry() && ui.button("Try Again").clicked() {
                self.flacora.app.retry_catalog();
            }
        }
        if let Some(result) = self.flacora.app.catalog.result.clone() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(result.title);
                if !self.flacora.app.catalog.selected.is_empty() {
                    if ui
                        .button(format!(
                            "To Downloads ({})",
                            self.flacora.app.catalog.selected.len()
                        ))
                        .clicked()
                    {
                        self.flacora.app.prepare_catalog_tracks();
                        self.flacora_sync_section();
                    }
                    if ui.small_button("Clear selection").clicked() {
                        self.flacora.app.catalog.selected.clear();
                    }
                }
            });
            if !result.note.is_empty() {
                ui.label(
                    RichText::new(result.note)
                        .small()
                        .color(widgets::palette(ui).weak_text),
                );
            }
            for (index, item) in result.items.iter().enumerate() {
                self.flacora_catalog_item(ui, index, item);
            }
            if result.next.is_some()
                && !self.flacora.app.catalog.busy()
                && ui.button("Load More").clicked()
            {
                self.flacora.app.catalog_more();
            }
        } else if !self.flacora.app.catalog.busy() && self.flacora.app.catalog.error.is_none() {
            empty_state(
                ui,
                "Choose a provider, search, paste a link, or open Home Feed.",
            );
        }
    }

    fn flacora_catalog_item(&mut self, ui: &mut Ui, index: usize, item: &Item) {
        let palette = widgets::palette(ui);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let request = item.artwork.as_ref().map(|url| CoverRequest {
                    url: url.clone(),
                    kind: CoverKind::Catalog(url.clone()),
                });
                self.flacora_artwork(ui, request, 48.0);
                ui.vertical(|ui| {
                    ui.set_min_width((ui.available_width() - 200.0).max(100.0));
                    ui.label(RichText::new(&item.title).font(font(Weight::Medium, 14.0)));
                    let detail = if item.detail.is_empty() {
                        item.kind.label()
                    } else {
                        item.detail.as_str()
                    };
                    ui.label(
                        RichText::new(format!("{} · {detail}", item.kind.label()))
                            .small()
                            .color(palette.weak_text),
                    );
                });
            });
            ui.horizontal_wrapped(|ui| {
                let selected = self.flacora.app.catalog.selected.contains(&item.url);
                if item.kind == CatalogKind::Track {
                    if ui
                        .button(if selected { "Selected" } else { "Select" })
                        .clicked()
                        && !self.flacora.app.catalog.selected.remove(&item.url)
                    {
                        self.flacora.app.catalog.selected.insert(item.url.clone());
                    }
                    if ui.small_button("Quick Queue").clicked() {
                        self.flacora
                            .app
                            .quick_queue_catalog_track(item.url.clone(), item.title.clone());
                    }
                } else if ui.button("Open Collection").clicked() {
                    self.flacora.app.open_catalog(item.url.clone(), true);
                }
            });
        });
        ui.add_space(4.0);
        let _ = index;
    }

    fn flacora_library(&mut self, ui: &mut Ui) {
        section_intro(
            ui,
            "Your downloads",
            "Play music in RustMusic, inspect files, add metadata or download a track again.",
        );
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let width = (ui.available_width() - 260.0).max(180.0);
                ui.add_sized(
                    [width, 34.0],
                    egui::TextEdit::singleline(&mut self.flacora.app.search.text)
                        .hint_text("Search the Library"),
                );
                if ui.button("Export").clicked() {
                    self.flacora.export_library();
                }
                if !self.flacora.app.history.is_empty() && ui.small_button("Clear").clicked() {
                    self.flacora.library_confirm_clear = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                let services: Vec<String> = self
                    .flacora
                    .app
                    .history
                    .iter()
                    .map(|entry| entry.service.clone())
                    .filter(|service| !service.is_empty())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect();
                if Self::choice_chip(
                    ui,
                    "flacora-library-service",
                    "All",
                    self.flacora.app.library_service.is_none(),
                )
                .clicked()
                {
                    self.flacora.app.library_service = None;
                }
                for service in services {
                    if Self::choice_chip(
                        ui,
                        "flacora-library-service",
                        &service,
                        self.flacora.app.library_service.as_deref() == Some(&service),
                    )
                    .clicked()
                    {
                        self.flacora.app.library_service = Some(service.clone());
                    }
                }
                for sort in LibrarySort::ALL {
                    if Self::choice_chip(
                        ui,
                        "flacora-library-sort",
                        sort.label(),
                        self.flacora.app.library_sort == sort,
                    )
                    .clicked()
                    {
                        self.flacora.app.library_sort = sort;
                    }
                }
            });
        });
        if self.flacora.library_confirm_clear {
            ui.horizontal(|ui| {
                ui.label("Clear the download history? Music files are kept.");
                if ui.button("Clear History").clicked() {
                    self.flacora.app.clear_history();
                    self.flacora.library_confirm_clear = false;
                }
                if ui.small_button("Cancel").clicked() {
                    self.flacora.library_confirm_clear = false;
                }
            });
        }
        ui.add_space(8.0);
        let entries: Vec<(usize, Entry)> = self
            .flacora
            .app
            .filtered_history()
            .into_iter()
            .map(|(index, entry)| (index, entry.clone()))
            .collect();
        if entries.is_empty() {
            empty_state(ui, "No downloads match this view.");
        }
        for (index, entry) in entries {
            self.flacora_library_entry(ui, index, entry);
        }
    }

    fn flacora_library_entry(&mut self, ui: &mut Ui, index: usize, entry: Entry) {
        let palette = widgets::palette(ui);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let request = entry.cover.as_ref().map(|path| CoverRequest {
                    url: path.clone(),
                    kind: CoverKind::Flacora(path.clone()),
                });
                self.flacora_artwork(ui, request, 58.0);
                ui.vertical(|ui| {
                    ui.set_min_width((ui.available_width() - 300.0).max(120.0));
                    ui.label(
                        RichText::new(if entry.title.is_empty() {
                            "Untitled"
                        } else {
                            &entry.title
                        })
                        .font(font(Weight::Semibold, 14.5)),
                    );
                    let byline = [&entry.artist, &entry.album]
                        .into_iter()
                        .filter(|text| !text.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" · ");
                    ui.label(RichText::new(byline).small().color(palette.weak_text));
                    let detail = [&entry.service, &entry.extension, &entry.quality]
                        .into_iter()
                        .filter(|text| !text.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" · ");
                    ui.label(
                        RichText::new(format!("{detail} · {}", date_label(entry.date)))
                            .small()
                            .color(palette.faint_text),
                    );
                });
            });
            ui.horizontal_wrapped(|ui| {
                if let Some(file) = entry.main_file().map(str::to_owned) {
                    if ui.small_button("Play").clicked() {
                        self.flacora.play_files.push(PathBuf::from(&file));
                    }
                    if ui.small_button("Show in folder").clicked() {
                        self.flacora.app.reveal(&file);
                    }
                    if entry.flac_file() == Some(file.as_str())
                        && ui.small_button("Inspect").clicked()
                    {
                        self.flacora
                            .app
                            .toggle_track_inspector(entry.date, file.clone());
                    }
                    if let Some(missing) = self
                        .flacora
                        .app
                        .library_files
                        .get(&file)
                        .filter(|info| !info.exists)
                    {
                        let _ = missing;
                        ui.label(RichText::new("Missing file").small().color(palette.warning));
                    }
                }
                if self
                    .flacora
                    .app
                    .installed
                    .iter()
                    .any(|item| item.manifest.supports_lookup())
                    && let Some(flac) = entry.flac_file().map(str::to_owned)
                {
                    egui::ComboBox::from_id_salt(("flacora-lookup", entry.date, &entry.url))
                        .selected_text("Metadata / Lyrics")
                        .show_ui(ui, |ui| {
                            let extensions: Vec<Installed> = self
                                .flacora
                                .app
                                .installed
                                .iter()
                                .filter(|item| item.manifest.supports_lookup())
                                .cloned()
                                .collect();
                            for extension in extensions {
                                if ui.button(extension.manifest.name.clone()).clicked() {
                                    self.flacora
                                        .app
                                        .enqueue_lookup(index, &extension.manifest.id);
                                    self.flacora_sync_section();
                                }
                            }
                        });
                    let _ = flac;
                }
                if ui.small_button("Download Again").clicked() {
                    self.flacora.app.redownload_entry(index);
                    self.flacora_sync_section();
                }
                if widgets::icon_button(
                    ui,
                    Icon::Close,
                    "Remove from Library History",
                    30.0,
                    IconLook::Plain,
                )
                .clicked()
                {
                    self.flacora.app.remove_entry(index);
                }
            });
            if self
                .flacora
                .app
                .track_inspector
                .as_ref()
                .is_some_and(|(date, _)| *date == entry.date)
            {
                group_hairline(ui, &palette);
                if let Some(file) = entry.main_file() {
                    match self.flacora.app.track_specs.get(file) {
                        None => {
                            ui.spinner();
                        }
                        Some(None) => {
                            ui.label("Could not inspect this file.");
                        }
                        Some(Some(spec)) => {
                            let mut technical =
                                vec![format!("{:.1} MB", spec.size_bytes as f64 / 1_048_576.0)];
                            if let Some(rate) = spec.sample_rate {
                                technical.push(format!("{} Hz", rate));
                            }
                            if let Some(bits) = spec.bits_per_sample {
                                technical.push(format!("{bits}-bit"));
                            }
                            if let Some(channels) = spec.channels {
                                technical.push(format!("{channels} channels"));
                            }
                            ui.label(RichText::new(technical.join(" · ")).monospace());
                            for (label, value) in &spec.tags {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(format!("{label}: ")).strong());
                                    ui.label(value);
                                });
                            }
                        }
                    }
                }
            }
        });
        ui.add_space(6.0);
    }

    fn flacora_extensions(&mut self, ui: &mut Ui) {
        section_intro(
            ui,
            "Flacora extensions",
            "Downloaders, resolvers, catalog metadata and lyrics are installed locally as .fext packages.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Install Extension").clicked() {
                self.flacora.choose_packages();
            }
            if !self.flacora.app.installed.is_empty() {
                if ui.button("Check Status").clicked() {
                    self.flacora.app.check_all();
                }
                if ui.button("Check Updates").clicked() {
                    self.flacora.app.check_extension_updates();
                }
                ui.hyperlink_to("Get Extensions on Rentry", "https://rentry.org/flacora");
            }
        });
        ui.label(
            RichText::new("You can also drop .fext packages anywhere in this window.")
                .small()
                .color(widgets::palette(ui).weak_text),
        );
        if self.flacora.app.loaded && self.flacora.app.installed.is_empty() {
            ui.add_space(24.0);
            empty_state(
                ui,
                "No extensions installed. Choose Install Extension or drop a .fext package.",
            );
        }
        let installed = self.flacora.app.installed.clone();
        for extension in installed {
            self.flacora_extension(ui, extension);
        }
    }

    fn flacora_extension(&mut self, ui: &mut Ui, extension: Installed) {
        let palette = widgets::palette(ui);
        let id = extension.manifest.id.clone();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&extension.manifest.name).font(font(Weight::Semibold, 15.0)),
                );
                badge(ui, format!("v{}", extension.manifest.version), palette);
                badge(ui, extension.manifest.kind.label(), palette);
                let (status, colour) = if self.flacora.app.is_checking(&id) {
                    ("Checking…", palette.weak_text)
                } else {
                    match self.flacora.app.extension_status.get(&id) {
                        Some(ExtensionStatus::Online) | Some(ExtensionStatus::Services(_)) => {
                            ("Online", palette.accent_text)
                        }
                        Some(ExtensionStatus::Degraded) => ("Degraded", palette.warning),
                        Some(ExtensionStatus::Offline(_)) => ("Offline", palette.warning),
                        Some(ExtensionStatus::Unknown(_)) => ("Status unknown", palette.warning),
                        None => ("Not checked", palette.faint_text),
                    }
                };
                ui.label(RichText::new(status).small().color(colour));
            });
            if !extension.manifest.description.is_empty() {
                ui.label(
                    RichText::new(&extension.manifest.description)
                        .small()
                        .color(palette.weak_text),
                );
            }
            let services = self
                .flacora
                .app
                .services_of(&id, &extension.manifest.services)
                .to_vec();
            if !services.is_empty() {
                ui.label(
                    RichText::new(services.join(" · "))
                        .small()
                        .color(palette.weak_text),
                );
            }
            if let Some(error) = match self.flacora.app.extension_status.get(&id) {
                Some(ExtensionStatus::Offline(reason) | ExtensionStatus::Unknown(reason)) => {
                    Some(reason)
                }
                _ => None,
            } {
                ui.label(RichText::new(error).small().color(palette.warning));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Check").clicked() {
                    self.flacora.app.check_extension(&id);
                }
                if !extension.manifest.options.is_empty() && ui.small_button("Options").clicked() {
                    self.flacora.app.extension_settings =
                        (self.flacora.app.extension_settings.as_deref() != Some(id.as_str()))
                            .then(|| id.clone());
                }
                if ui.small_button("Data Folder").clicked() {
                    self.flacora.app.open_extension_data(&id);
                }
                if self.flacora.app.confirm_action.as_ref()
                    == Some(&ConfirmAction::RemoveExtension(id.clone()))
                {
                    if ui.small_button("Confirm Remove").clicked() {
                        self.flacora.app.remove(&id);
                    }
                    if ui.small_button("Cancel").clicked() {
                        self.flacora.app.confirm_action = None;
                    }
                } else if ui.small_button("Remove").clicked() {
                    self.flacora.app.confirm_action =
                        Some(ConfirmAction::RemoveExtension(id.clone()));
                }
            });
            if self.flacora.app.extension_settings.as_deref() == Some(id.as_str()) {
                group_hairline(ui, &palette);
                for option in &extension.manifest.options {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&option.label);
                        let mut selected = self.flacora.app.pick_index(&id, option);
                        let old = selected;
                        egui::ComboBox::from_id_salt((
                            "flacora-extension-option",
                            &id,
                            &option.key,
                        ))
                        .selected_text(
                            option
                                .choices
                                .get(selected)
                                .map_or("", |choice| choice.label.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            for (index, choice) in option.choices.iter().enumerate() {
                                ui.selectable_value(&mut selected, index, &choice.label);
                            }
                        });
                        if selected != old {
                            self.flacora.app.set_pick(&id, &option.key, selected);
                        }
                    });
                }
            }
        });
        ui.add_space(7.0);
    }

    fn flacora_settings(&mut self, ui: &mut Ui) {
        section_intro(
            ui,
            "Download settings",
            "Flacora follows RustMusic's theme and shares settings with the standalone application.",
        );
        let palette = widgets::palette(ui);
        settings_group(ui, &palette, "Downloads", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label("Download Folder");
                    ui.add(
                        egui::Label::new(
                            RichText::new(self.flacora.app.settings.output.display().to_string())
                                .small()
                                .color(palette.weak_text),
                        )
                        .truncate(),
                    );
                });
                if ui.button("Change…").clicked() {
                    self.flacora.choose_folder();
                }
                if ui.small_button("Reset").clicked() {
                    self.flacora.app.set_use_music_folder(false, None);
                    self.flacora.app.set_output(store::default_output());
                }
                if ui.small_button("Open Folder").clicked() {
                    self.flacora.app.open_output();
                }
            });
            group_hairline(ui, &palette);
            let can_sync = self.settings.music_folder.is_some();
            let mut linked = self.flacora.app.settings.use_music_folder;
            if ui
                .add_enabled(
                    can_sync,
                    egui::Checkbox::new(&mut linked, "Use RustMusic's Music Folder"),
                )
                .changed()
            {
                self.flacora
                    .app
                    .set_use_music_folder(linked, self.settings.music_folder.clone());
            }
            ui.label(
                RichText::new(
                    "New files appear in RustMusic automatically through its folder watcher.",
                )
                .small()
                .color(palette.weak_text),
            );
            group_hairline(ui, &palette);
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("File Name");
                egui::ComboBox::from_id_salt("flacora-file-name")
                    .selected_text(self.flacora.app.settings.layout.filename.label())
                    .show_ui(ui, |ui| {
                        for filename in Filename::ALL {
                            if ui
                                .selectable_label(
                                    self.flacora.app.settings.layout.filename == filename,
                                    filename.label(),
                                )
                                .clicked()
                            {
                                self.flacora.app.set_output_layout(OutputLayout {
                                    filename,
                                    ..self.flacora.app.settings.layout
                                });
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Folder Organization");
                egui::ComboBox::from_id_salt("flacora-folder-layout")
                    .selected_text(self.flacora.app.settings.layout.folders.label())
                    .show_ui(ui, |ui| {
                        for folders in Folders::ALL {
                            if ui
                                .selectable_label(
                                    self.flacora.app.settings.layout.folders == folders,
                                    folders.label(),
                                )
                                .clicked()
                            {
                                self.flacora.app.set_output_layout(OutputLayout {
                                    folders,
                                    ..self.flacora.app.settings.layout
                                });
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            if self.flacora.app.download_tag_writers().next().is_some() {
                let mut auto_tag = self.flacora.app.settings.auto_tag;
                if ui
                    .checkbox(&mut auto_tag, "Automatically Tag Downloads")
                    .changed()
                {
                    self.flacora.app.toggle_auto_tag();
                }
            }
        });
        settings_group(ui, &palette, "Default Extensions", |ui| {
            let mut any = false;
            for service in &services::SERVICES[..services::PRIMARY_DOWNLOAD_COUNT] {
                let candidates: Vec<Installed> = self
                    .flacora
                    .app
                    .installed_downloaders_for(service.primary_host())
                    .into_iter()
                    .cloned()
                    .collect();
                if candidates.len() < 2 {
                    continue;
                }
                any = true;
                ui.horizontal_wrapped(|ui| {
                    ui.label(service.name);
                    let key = service.key.to_owned();
                    let selected = self.flacora.app.settings.preferred.get(&key).cloned();
                    egui::ComboBox::from_id_salt(("flacora-default", service.key))
                        .selected_text(selected.as_deref().unwrap_or("Automatic"))
                        .show_ui(ui, |ui| {
                            let mut chosen = selected.clone();
                            if ui.selectable_label(chosen.is_none(), "Automatic").clicked() {
                                chosen = None;
                            }
                            for candidate in &candidates {
                                if ui
                                    .selectable_label(
                                        chosen.as_deref() == Some(&candidate.manifest.id),
                                        &candidate.manifest.name,
                                    )
                                    .clicked()
                                {
                                    chosen = Some(candidate.manifest.id.clone());
                                }
                            }
                            if chosen != selected {
                                self.flacora.app.set_preferred(&key, chosen);
                            }
                        });
                });
            }
            if !any {
                ui.label(RichText::new("One extension per service. Additional choices appear when two extensions support the same service.").small().color(palette.weak_text));
            }
        });
        settings_group(ui, &palette, "Queue and Helpers", |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Concurrent Downloads · 1–4");
                let mut count = self.flacora.app.settings.max_concurrent_jobs.clamp(1, 4);
                if ui
                    .add(egui::Slider::new(&mut count, 1..=4))
                    .labelled_by(label.id)
                    .changed()
                {
                    self.flacora.app.set_max_concurrent_jobs(count);
                }
            });
            group_hairline(ui, &palette);
            let tools = self.flacora.app.tools.clone().unwrap_or_default();
            ui.label(format!(
                "FFmpeg: {}",
                tools
                    .ffmpeg
                    .as_deref()
                    .unwrap_or("Available on demand when required")
            ));
            ui.label(format!(
                "CloakBrowser: {}",
                tools
                    .browser
                    .as_deref()
                    .unwrap_or("Downloads on first use when required")
            ));
            if ui.small_button("Refresh Helpers").clicked() {
                self.flacora.app.refresh_tools();
            }
        });
        settings_group(ui, &palette, "Storage", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Shared Flacora Data Folder");
                ui.add(
                    egui::Label::new(
                        RichText::new(self.flacora.app.paths.root.display().to_string())
                            .monospace()
                            .small(),
                    )
                    .truncate(),
                );
                if ui.small_button("Open").clicked() {
                    self.flacora
                        .app
                        .open(&self.flacora.app.paths.root.to_string_lossy());
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Clean Cover Cache").clicked() {
                    self.flacora.app.clear_cover_cache();
                }
                ui.label(
                    RichText::new("Remove unused artwork; downloaded files are never deleted.")
                        .small()
                        .color(palette.weak_text),
                );
            });
            ui.label(RichText::new("Flacora 1.x · Independent open-source project. Download only content you have permission to use.").small().color(palette.faint_text));
            ui.hyperlink_to("Flacora on GitHub", "https://github.com/spotbye/Flacora");
        });
    }

    fn flacora_notifications(&mut self, ui: &mut Ui) {
        let palette = widgets::palette(ui);
        let info = self
            .flacora
            .app
            .info
            .as_ref()
            .map(|note| (note.kind, note.message.clone()));
        let notice = self
            .flacora
            .app
            .notice
            .as_ref()
            .map(|note| (note.kind, note.message.clone()));
        for (is_error, note) in [(false, info), (true, notice)] {
            let Some(note) = note else { continue };
            let color = match note.0 {
                NotificationKind::Success => palette.accent_text,
                NotificationKind::Warning | NotificationKind::Error => palette.warning,
            };
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&note.1).color(color));
                    if !is_error
                        && self.flacora.app.undo.is_some()
                        && ui.small_button("Undo").clicked()
                    {
                        self.flacora.app.undo_last();
                    }
                    if ui.small_button("Dismiss").clicked() {
                        if is_error {
                            self.flacora.app.notice = None;
                        } else {
                            self.flacora.app.dismiss_info();
                        }
                    }
                });
            });
        }
    }
}

fn section_intro(ui: &mut Ui, title: &str, detail: &str) {
    ui.label(RichText::new(title).font(font(Weight::Semibold, 19.0)));
    ui.label(RichText::new(detail).color(widgets::palette(ui).weak_text));
    ui.add_space(12.0);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let palette = widgets::palette(ui);
    Frame::new()
        .fill(palette.raised)
        .stroke(Stroke::new(1.0, palette.separator))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn group_hairline(ui: &mut Ui, palette: &Palette) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    let _ = palette;
}

fn empty_state(ui: &mut Ui, text: &str) {
    card(ui, |ui| {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(text).color(widgets::palette(ui).weak_text));
        });
        ui.add_space(20.0);
    });
}

fn badge(ui: &mut Ui, text: impl Into<String>, palette: Palette) {
    Frame::new()
        .fill(palette.raised2)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text.into()).small().color(palette.weak_text));
        });
}

fn service_chip(ui: &mut Ui, name: &str, palette: Palette) {
    badge(ui, name, palette);
}

fn cover_at(ui: &mut Ui, rect: Rect, texture: Option<&TextureHandle>) {
    let palette = widgets::palette(ui);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), palette.raised2);
    if let Some(texture) = texture {
        egui::Image::from_texture(texture)
            .corner_radius(CornerRadius::same(6))
            .paint_at(ui, rect);
    } else {
        widgets::paint_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.38)),
            Icon::Note,
            palette.faint_text,
        );
    }
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn date_label(date: u64) -> String {
    let age = now_seconds().saturating_sub(date);
    if age < 60 {
        "Just now".to_owned()
    } else if age < 3_600 {
        format!("{} min ago", age / 60)
    } else if age < 86_400 {
        format!("{} h ago", age / 3_600)
    } else {
        format!("{} d ago", age / 86_400)
    }
}

/// A cheap, detached snapshot of one job for drawing without holding a borrow into the engine.
fn clone_job(job: &Job) -> Job {
    // The queue has only one process handle and one staging directory; snapshots own neither.
    Job {
        id: job.id,
        url: job.url.clone(),
        lookup_file: job.lookup_file.clone(),
        service: job.service,
        extension: job.extension.clone(),
        picks: job.picks.clone(),
        output: job.output.clone(),
        layout: job.layout,
        auto_tag: job.auto_tag,
        staging: None,
        status: job.status.clone(),
        title: job.title.clone(),
        artist: job.artist.clone(),
        album: job.album.clone(),
        quality: job.quality.clone(),
        stage: job.stage.clone(),
        progress: job.progress,
        cover: job.cover.clone(),
        log: job.log.clone(),
        saved: job.saved.clone(),
        fallback_saved: job.fallback_saved.clone(),
        show_log: job.show_log,
        handle: None,
        cancelling: job.cancelling,
        finished: job.finished,
        links: job.links.clone(),
        choices: job.choices.clone(),
        batch_service: job.batch_service,
        resolved: job.resolved.clone(),
    }
}

trait UiCoverRequest {
    fn cover_request(&self) -> Option<CoverRequest>;
}

impl UiCoverRequest for Job {
    fn cover_request(&self) -> Option<CoverRequest> {
        self.cover.as_ref().map(|path| CoverRequest {
            url: path.clone(),
            kind: CoverKind::Flacora(path.clone()),
        })
    }
}
