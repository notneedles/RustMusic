//! `rustmusic --self-test`: opens the real window on a small library generated in a temporary
//! folder, visits the pages, draws a number of frames, closes, and reports. Used by the release
//! workflow to check that a built program really starts.

use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::app::{AppOptions, Page, PlayerApp};
use crate::media::SystemMediaControls;
use crate::settings::AppPaths;
use crate::watcher::ScanTiming;
use crate::{audio, fixture, media, native_options};

/// Longest time the self-test may take.
const TIME_LIMIT: Duration = Duration::from_secs(90);
/// Frames drawn on each page.
const FRAMES_PER_PAGE: u32 = 15;

type Outcome = Arc<Mutex<Option<Result<String, String>>>>;
/// The line saying whether the system's media controls were set up.
type MediaLine = Arc<Mutex<Option<String>>>;

/// Runs the self-test and returns the exit status.
pub fn run() -> ExitCode {
    match self_test() {
        Ok(summary) => {
            println!("rustmusic self-test passed: {summary}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("rustmusic self-test failed: {message}");
            ExitCode::FAILURE
        }
    }
}

fn self_test() -> Result<String, String> {
    let work = tempfile::tempdir().map_err(|error| format!("no temporary folder: {error}"))?;
    let music = work.path().join("music");
    let summary = fixture::write_library(&music, false)?;
    let paths = AppPaths::in_folder(&work.path().join("config"));
    let outcome: Outcome = Arc::new(Mutex::new(None));
    let app_outcome = Arc::clone(&outcome);
    let media_line: MediaLine = Arc::new(Mutex::new(None));
    let app_media_line = Arc::clone(&media_line);
    let expected = summary.tracks;
    let mut options = native_options(&paths);
    options.viewport = options.viewport.with_title("RustMusic self-test");
    eframe::run_native(
        "RustMusic self-test",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let output = audio::RodioOutput::open(Arc::new(move || ctx.request_repaint()));
            let cache = paths.cache_folder().map(std::path::Path::to_path_buf);
            let (media, line) =
                media::start_for_window(cc, cache.map(|folder| folder.join("now-playing")), None);
            *app_media_line
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(line);
            let app = PlayerApp::new(
                &cc.egui_ctx,
                AppOptions {
                    paths: paths.clone(),
                    output: Box::new(output),
                    music_folder: Some(music),
                    picker_start: None,
                    online_allowed: false,
                    shuffle_seed: Some(1),
                    media: media.map(|media| Box::new(media) as Box<dyn SystemMediaControls>),
                    scan_timing: ScanTiming::default(),
                    updates_allowed: false,
                    discord_allowed: false,
                    flacora_home: Some(
                        paths
                            .settings_file
                            .as_ref()
                            .unwrap()
                            .parent()
                            .unwrap()
                            .join("flacora"),
                    ),
                },
            );
            Ok(Box::new(SelfTest {
                app,
                expected,
                frames: 0,
                step: 0,
                step_frames: 0,
                started: Instant::now(),
                outcome: app_outcome,
            }))
        }),
    )
    .map_err(|error| format!("the window could not be opened: {error}"))?;
    if let Some(line) = media_line
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        println!("rustmusic self-test: {line}");
    }
    // Whether this build can install new versions; nothing is looked for online here.
    println!("rustmusic self-test: {}", crate::update::self_test_line());
    // Discord Rich Presence is built in; the self-test never connects to Discord.
    println!(
        "rustmusic self-test: Discord Rich Presence is built in (not exercised: the self-test never \
         connects to Discord)"
    );
    let result = outcome
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_else(|| Err("the window closed before the test finished".to_owned()));
    drop(work);
    result
}

struct SelfTest {
    app: PlayerApp,
    expected: usize,
    frames: u32,
    /// Which page is being shown (see `pages`).
    step: usize,
    step_frames: u32,
    started: Instant,
    outcome: Outcome,
}

impl SelfTest {
    fn finish(&self, ctx: &egui::Context, result: Result<String, String>) {
        let mut outcome = self.outcome.lock().unwrap_or_else(PoisonError::into_inner);
        if outcome.is_none() {
            *outcome = Some(result);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn done(&self) -> bool {
        self.outcome
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// The pages visited, in order, once the library is loaded.
    fn pages(&self) -> Vec<Page> {
        let first_album = self
            .app
            .library()
            .and_then(|loaded| loaded.library.albums.first())
            .map(|album| Page::Album(album.id.clone()));
        let first_artist = self
            .app
            .library()
            .and_then(|loaded| loaded.library.artists.first())
            .map(|artist| Page::Artist(artist.id.clone()));
        [
            Some(Page::Albums),
            first_album,
            Some(Page::Home),
            Some(Page::RecentlyAdded),
            Some(Page::Artists),
            first_artist,
            Some(Page::Tracks),
            Some(Page::Flacora),
            Some(Page::Settings),
            Some(Page::Search),
            Some(Page::Home),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl eframe::App for SelfTest {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.app.draw(ui);
        self.frames += 1;
        if self.done() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ctx.request_repaint();
        if self.started.elapsed() > TIME_LIMIT {
            self.finish(&ctx, Err(format!("timed out after {} frames", self.frames)));
            return;
        }
        let Some(loaded) = self.app.library() else {
            if !self.app.is_scanning() {
                self.finish(&ctx, Err("the library could not be loaded".to_owned()));
            }
            return;
        };
        if self.app.is_scanning() {
            return;
        }
        let tracks = loaded.library.tracks.len();
        let albums = loaded.library.albums.len();
        if tracks != self.expected {
            self.finish(
                &ctx,
                Err(format!(
                    "{tracks} tracks loaded, {} expected",
                    self.expected
                )),
            );
            return;
        }
        self.step_frames += 1;
        if self.step_frames < FRAMES_PER_PAGE {
            return;
        }
        self.step_frames = 0;
        let pages = self.pages();
        if self.step == 1 {
            // On the album page: start the first track (it is skipped quietly without a device).
            if let Page::Album(id) = self.app.page().clone() {
                self.app.play_from(&crate::app::ListId::Album(id), 0);
            }
            // And queue the newest track next, as the "more" menu does.
            if let Some(track) = self
                .app
                .library_view()
                .and_then(|view| view.recent_tracks().next())
                .cloned()
            {
                self.app.play_next(track);
            }
        }
        match pages.get(self.step) {
            Some(page) => {
                if *page == Page::Search {
                    // The search page with results: the field is filled as if typed.
                    self.app.set_search_text("night");
                }
                self.app.open_root(page.clone());
                self.step += 1;
            }
            None => {
                if self.app.covers_pending() > 0 && self.started.elapsed() < TIME_LIMIT / 2 {
                    return;
                }
                let device = if self.app.playback().has_output() {
                    "an audio device was found"
                } else {
                    "no audio device (playback unavailable)"
                };
                let summary = format!(
                    "{} frames drawn on {} pages; {tracks} tracks in {albums} albums; {} covers shown; {device}",
                    self.frames,
                    pages.len(),
                    self.app.cover_textures()
                );
                self.finish(&ctx, Ok(summary));
            }
        }
    }

    fn on_exit(&mut self) {
        self.app.shutdown();
    }
}
