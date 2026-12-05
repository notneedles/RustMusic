//! Interface tests: the real application, driven through the accessibility tree with
//! `egui_kittest`, on a generated library and with a fake audio output.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rustmusic_player::app::{AppOptions, Page, PlayerApp};
use rustmusic_player::fixture;
use rustmusic_player::playback::Status;
use rustmusic_player::settings::{AppPaths, Settings, Theme};
use rustmusic_player::testing::{FakeLog, FakeOutput};
use rustmusic_player::views::TrackColumn;

/// A generated library and the folders of one test run.
struct Fixture {
    _work: tempfile::TempDir,
    music: PathBuf,
    paths: AppPaths,
    picker_start: PathBuf,
    tracks: usize,
}

fn fixture() -> Fixture {
    let work = tempfile::tempdir().unwrap();
    let music = work.path().join("library").join("My Music");
    let summary = fixture::write_library(&music, false).unwrap();
    let paths = AppPaths::in_folder(&work.path().join("config"));
    Fixture {
        picker_start: work.path().join("library"),
        music,
        paths,
        tracks: summary.tracks,
        _work: work,
    }
}

/// Writes settings with the given music folder (online extras off: tests never go online).
fn write_settings(paths: &AppPaths, folder: Option<&Path>) {
    let settings = Settings {
        music_folder: folder.map(Path::to_path_buf),
        online: false,
        ..Settings::default()
    };
    settings
        .save(paths.settings_file.as_ref().unwrap())
        .unwrap();
}

fn make_harness(fixture: &Fixture, output: FakeOutput) -> Harness<'static, PlayerApp> {
    let paths = fixture.paths.clone();
    let picker_start = fixture.picker_start.clone();
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_max_steps(64)
        .with_step_dt(1.0 / 30.0)
        .allow_missing_glyphs()
        .build_eframe(move |cc| {
            PlayerApp::new(
                &cc.egui_ctx,
                AppOptions {
                    paths,
                    output: Box::new(output),
                    music_folder: None,
                    picker_start: Some(picker_start),
                    online_allowed: false,
                    shuffle_seed: Some(7),
                },
            )
        })
}

/// A harness on the fixture library, scanned and ready.
fn loaded() -> (Fixture, Harness<'static, PlayerApp>, Arc<Mutex<FakeLog>>) {
    let fixture = fixture();
    write_settings(&fixture.paths, Some(&fixture.music));
    let (output, log) = FakeOutput::with_log();
    let mut harness = make_harness(&fixture, output);
    wait_for(&mut harness, "the library", |app| {
        app.library().is_some() && !app.is_scanning()
    });
    (fixture, harness, log)
}

/// Steps the harness until `condition` holds, then lets it settle.
fn wait_for(
    harness: &mut Harness<'_, PlayerApp>,
    what: &str,
    condition: impl Fn(&PlayerApp) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !condition(harness.state()) {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_ok();
}

/// Steps the harness until a button named `label` is shown.
fn wait_for_button(harness: &mut Harness<'_, PlayerApp>, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while harness
        .query_by_role_and_label(Role::Button, label)
        .is_none()
    {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the button {label}"
        );
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_ok();
}

fn calls(log: &Arc<Mutex<FakeLog>>) -> Vec<String> {
    std::mem::take(&mut log.lock().unwrap().calls)
}

fn button<'a>(harness: &'a Harness<'_, PlayerApp>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Button, label)
}

/// Opens one of the pages of the sidebar.
fn open_page(harness: &mut Harness<'_, PlayerApp>, label: &str) {
    button(harness, label).click();
    harness.run_ok();
}

/// The titles of the tracks after the current one.
fn upcoming(harness: &Harness<'_, PlayerApp>) -> Vec<String> {
    harness
        .state()
        .playback()
        .queue()
        .upcoming()
        .map(|track| track.title.clone())
        .collect()
}

#[test]
fn the_welcome_screen_chooses_a_folder() {
    let fixture = fixture();
    let (output, _log) = FakeOutput::with_log();
    let mut harness = make_harness(&fixture, output);
    harness.run();
    assert!(harness.state().library().is_none());
    harness.get_by_label("Welcome to RustMusic");

    button(&harness, "Choose music folder…").click();
    harness.run();
    assert!(harness.state().is_picker_open());
    wait_for_button(&mut harness, "My Music");
    button(&harness, "My Music").click();
    harness.run_ok();
    // Inside the folder, its sub-folders are listed.
    wait_for_button(&mut harness, "Aurora Fields");
    button(&harness, "Use this folder").click();
    harness.run_ok();
    wait_for(&mut harness, "the library", |app| {
        app.library().is_some() && !app.is_scanning()
    });
    let app = harness.state();
    assert!(!app.is_picker_open());
    assert_eq!(
        app.settings()
            .music_folder
            .as_deref()
            .map(|p| p.file_name().unwrap().to_owned()),
        Some("My Music".into())
    );
    assert_eq!(app.library().unwrap().library.tracks.len(), fixture.tracks);

    // The choice is remembered.
    let (settings, _) = Settings::load(fixture.paths.settings_file.as_ref().unwrap());
    assert!(settings.music_folder.unwrap().ends_with("My Music"));
}

#[test]
fn albums_show_as_cards_and_open_an_album_page() {
    let (_fixture, mut harness, _log) = loaded();
    assert_eq!(harness.state().page(), &Page::Home, "the first page");
    open_page(&mut harness, "Albums");
    assert_eq!(harness.state().page(), &Page::Albums);
    for name in [
        "Northern Lights",
        "Midnight Avenue",
        "東京の夜",
        "Electric Garden",
    ] {
        button(&harness, name);
    }
    button(&harness, "Northern Lights").click();
    harness.run_ok();
    assert!(matches!(harness.state().page(), Page::Album(_)));
    button(&harness, "Play album");
    for title in ["Polar Night", "Glass Harbour", "Afterglow"] {
        button(&harness, title);
    }
    harness.get_by_label("2019 · 5 tracks · 0 min");
    button(&harness, "Back").click();
    harness.run_ok();
    assert_eq!(harness.state().page(), &Page::Albums);
}

#[test]
fn playing_a_track_updates_the_player_and_the_queue() {
    let (_fixture, mut harness, log) = loaded();
    harness.get_by_label("Nothing playing");
    open_page(&mut harness, "Albums");
    button(&harness, "Northern Lights").click();
    harness.run_ok();
    button(&harness, "Play album").click();
    harness.run_ok();
    assert_eq!(calls(&log), ["start 01.wav"]);
    assert_eq!(harness.state().playback().status(), Status::Playing);
    button(&harness, "Now playing: Polar Night by Aurora Fields");
    button(&harness, "Pause");

    button(&harness, "Show the queue").click();
    harness.run_ok();
    button(&harness, "Playing: Polar Night");
    for next in ["Glass Harbour", "Snowfield", "Lanterns", "Afterglow"] {
        button(&harness, &format!("Up next: {next}"));
    }

    // Space pauses and resumes.
    harness.key_press(Key::Space);
    harness.run_ok();
    assert_eq!(harness.state().playback().status(), Status::Paused);
    button(&harness, "Play");
    harness.key_press(Key::Space);
    harness.run_ok();
    assert_eq!(harness.state().playback().status(), Status::Playing);

    button(&harness, "Next").click();
    harness.run_ok();
    button(&harness, "Now playing: Glass Harbour by Aurora Fields");
    assert_eq!(calls(&log), ["pause", "resume", "start 02.wav"]);

    // The end of a track starts the next one by itself.
    log.lock()
        .unwrap()
        .events
        .push(rustmusic_player::playback::OutputEvent::Finished);
    harness.step();
    harness.run_ok();
    button(&harness, "Now playing: Snowfield by Aurora Fields");

    // Selecting a row and pressing Enter plays it, and queues the rest of its list.
    button(&harness, "Lanterns").click();
    harness.run_ok();
    harness.key_press(Key::Enter);
    harness.run_ok();
    button(&harness, "Now playing: Lanterns by Aurora Fields");
    button(&harness, "Up next: Afterglow");
    assert!(harness.query_by_label("Up next: Polar Night").is_none());

    // Shuffle and repeat are switches of the player.
    button(&harness, "Shuffle: off").click();
    harness.run_ok();
    assert!(harness.state().playback().shuffle());
    button(&harness, "Repeat: off").click();
    harness.run_ok();
    button(&harness, "Repeat: all").click();
    harness.run_ok();
    button(&harness, "Repeat: one");
    let settings = harness.state().settings();
    assert!(settings.shuffle);
    assert_eq!(settings.repeat, rustmusic_player::queue::RepeatMode::One);
}

#[test]
fn search_narrows_the_lists() {
    let (_fixture, mut harness, _log) = loaded();
    harness.get_by_role(Role::TextInput).click();
    harness.run_ok();
    harness.get_by_role(Role::TextInput).type_text("aurora");
    harness.run_ok();
    assert_eq!(harness.state().search_text(), "aurora");
    harness.get_by_label("Search");
    harness.get_by_label("Artists (1)");
    harness.get_by_label("Albums (1)");
    harness.get_by_label("Tracks (6)");
    button(&harness, "Northern Lights");
    button(&harness, "Demo Take 3");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Midnight Avenue")
            .is_none()
    );

    // Non-Latin names are found too.
    harness.get_by_role(Role::TextInput).click();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_role(Role::TextInput).type_text("ветер");
    harness.run_ok();
    button(&harness, "Сибирский ветер");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Northern Lights")
            .is_none()
    );

    // Nothing found.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_role(Role::TextInput).type_text("zzzz");
    harness.run_ok();
    harness.get_by_label("Nothing matches “zzzz”.");
}

#[test]
fn ctrl_f_focuses_the_search_box() {
    let (_fixture, mut harness, _log) = loaded();
    assert!(!harness.get_by_role(Role::TextInput).is_focused());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_ok();
    harness.step();
    assert!(harness.get_by_role(Role::TextInput).is_focused());
}

#[test]
fn the_tracks_table_sorts_by_a_clicked_column() {
    let (fixture, mut harness, _log) = loaded();
    button(&harness, "Tracks").click();
    harness.run_ok();
    assert_eq!(harness.state().page(), &Page::Tracks);
    assert_eq!(harness.state().track_sort().column, TrackColumn::Artist);
    button(&harness, "Sort by title").click();
    harness.run_ok();
    assert_eq!(harness.state().track_sort().column, TrackColumn::Title);
    assert!(harness.state().track_sort().ascending);
    button(&harness, "Sort by title").click();
    harness.run_ok();
    assert!(!harness.state().track_sort().ascending);
    button(&harness, "Sort by duration").click();
    harness.run_ok();
    assert_eq!(harness.state().track_sort().column, TrackColumn::Duration);
    assert!(fixture.tracks > 20);
}

#[test]
fn the_artists_view_lists_artists_and_opens_their_page() {
    let (_fixture, mut harness, _log) = loaded();
    button(&harness, "Artists").click();
    harness.run_ok();
    button(&harness, "Aurora Fields").click();
    harness.run_ok();
    assert!(matches!(harness.state().page(), Page::Artist(_)));
    button(&harness, "Play all");
    harness.get_by_label("Tracks without an album");
    button(&harness, "Demo Take 3");
    button(&harness, "Northern Lights");
}

#[test]
fn settings_switches_are_remembered() {
    let (fixture, mut harness, _log) = loaded();
    button(&harness, "Settings").click();
    harness.run_ok();
    assert_eq!(harness.state().page(), &Page::Settings);
    harness.get_by_label("Online extras");
    harness
        .get_by_role_and_label(Role::CheckBox, "Find missing album covers online")
        .click();
    harness.run_ok();
    assert!(
        harness.state().settings().online,
        "the test settings had it off"
    );
    harness.get_by_label("Light").click();
    harness.run_ok();
    assert_eq!(harness.state().settings().theme, Theme::Light);
    let (saved, _) = Settings::load(fixture.paths.settings_file.as_ref().unwrap());
    assert!(saved.online);
    assert_eq!(saved.theme, Theme::Light);
    harness.get_by_label(&format!("RustMusic {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn a_missing_folder_leads_back_to_the_welcome_screen() {
    let fixture = fixture();
    write_settings(&fixture.paths, Some(&fixture.music.join("gone")));
    let (output, _log) = FakeOutput::with_log();
    let mut harness = make_harness(&fixture, output);
    wait_for(&mut harness, "the scan to fail", |app| !app.is_scanning());
    harness.get_by_label("Welcome to RustMusic");
    harness.get_by_label_contains("cannot be found");
    button(&harness, "Choose music folder…");
}

#[test]
fn without_an_audio_device_the_player_says_so() {
    let fixture = fixture();
    write_settings(&fixture.paths, Some(&fixture.music));
    let (mut output, log) = FakeOutput::with_log();
    output.available = false;
    let mut harness = make_harness(&fixture, output);
    wait_for(&mut harness, "the library", |app| {
        app.library().is_some() && !app.is_scanning()
    });
    harness.get_by_label("No audio device found");
    open_page(&mut harness, "Albums");
    button(&harness, "Play Northern Lights").click();
    harness.run_ok();
    assert_eq!(harness.state().playback().status(), Status::Stopped);
    assert!(calls(&log).is_empty());
    assert!(
        harness
            .state()
            .notices()
            .iter()
            .any(|notice| notice.contains("No audio device"))
    );
}

#[test]
fn unreadable_files_are_counted_quietly() {
    let (_fixture, mut harness, _log) = loaded();
    assert_eq!(harness.state().library().unwrap().skipped.len(), 1);
    harness.get_by_label("1 file could not be read").click();
    harness.run_ok();
    harness.get_by_label_contains("They are left out of the library");
    harness.get_by_label_contains("damaged download.mp3");
}

#[test]
fn home_shows_what_was_added_last_first() {
    let (_fixture, mut harness, _log) = loaded();
    assert_eq!(harness.state().page(), &Page::Home);
    harness.get_by_role_and_label(Role::Label, "Home");
    // The album shelf: the newest album on the left.
    let lefts: Vec<f32> = fixture::RECENTLY_ADDED
        .iter()
        .map(|name| button(&harness, name).rect().left())
        .collect();
    assert!(lefts.windows(2).all(|pair| pair[0] < pair[1]), "{lefts:?}");
    // The tracks shelf starts with the newest track; the artists shelf with the artist of the
    // newest album.
    button(&harness, "Neon Rain");
    let first_track = button(&harness, "Neon Rain").rect();
    let second_track = button(&harness, "Slow Dance").rect();
    assert!(
        first_track.top() < second_track.top(),
        "filled column by column"
    );
    button(&harness, "The Velvet Hours");
    // Nothing older than the shelves show.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Demo Take 3")
            .is_none()
    );

    // Enter on a selected shelf track plays the recent tracks from it.
    button(&harness, "Slow Dance").click();
    harness.run_ok();
    harness.key_press(Key::Enter);
    harness.run_ok();
    let app = harness.state();
    assert_eq!(app.playback().current().unwrap().title, "Slow Dance");
    assert_eq!(
        upcoming(&harness).first().map(String::as_str),
        Some("Taxi Lights")
    );

    // The artists shelf is further down: scrolled to the end, it clears the floating player.
    for _ in 0..6 {
        button(&harness, "Show all artists").scroll_down();
        harness.run_ok();
    }
    let artist = button(&harness, "The Velvet Hours").rect();
    let player_top = 800.0 - rustmusic_player::bar::PILL_SPACE;
    assert!(artist.bottom() < player_top, "{artist:?}");
    // An artist opens their page; the headings open the full pages.
    button(&harness, "The Velvet Hours").click();
    harness.run_ok();
    assert!(matches!(harness.state().page(), Page::Artist(_)));
    open_page(&mut harness, "Home");
    button(&harness, "Show all tracks").click();
    harness.run_ok();
    assert_eq!(harness.state().page(), &Page::Tracks);
    button(&harness, "Back").click();
    harness.run_ok();
    for _ in 0..6 {
        button(&harness, "Show all tracks").scroll_up();
        harness.run_ok();
    }
    button(&harness, "Show all recently added albums").click();
    harness.run_ok();
    assert_eq!(harness.state().page(), &Page::RecentlyAdded);
}

#[test]
fn recently_added_lists_the_newest_albums_first() {
    let (_fixture, mut harness, _log) = loaded();
    open_page(&mut harness, "Recently Added");
    assert_eq!(harness.state().page(), &Page::RecentlyAdded);
    harness.get_by_role_and_label(Role::Label, "Recently Added");
    let rects: Vec<egui::Rect> = fixture::RECENTLY_ADDED
        .iter()
        .map(|name| button(&harness, name).rect())
        .collect();
    for pair in rects.windows(2) {
        assert!(pair[0].left() < pair[1].left(), "{rects:?}");
        assert!((pair[0].top() - pair[1].top()).abs() < 1.0, "{rects:?}");
    }
    // The albums page keeps its own order (by artist).
    open_page(&mut harness, "Albums");
    let desert = button(&harness, "Desert Bloom").rect();
    let midnight = button(&harness, "Midnight Avenue").rect();
    assert!(desert.left() < midnight.left() || desert.top() < midnight.top());
}

#[test]
fn the_more_menu_plays_next_and_adds_to_the_queue() {
    let (_fixture, mut harness, log) = loaded();
    open_page(&mut harness, "Albums");
    button(&harness, "Northern Lights").click();
    harness.run_ok();
    button(&harness, "Play album").click();
    harness.run_ok();
    assert_eq!(calls(&log), ["start 01.wav"]);
    assert_eq!(
        upcoming(&harness),
        ["Glass Harbour", "Snowfield", "Lanterns", "Afterglow"]
    );

    button(&harness, "More options for Lanterns").click();
    harness.run_ok();
    button(&harness, "Play Next").click();
    harness.run_ok();
    assert_eq!(
        upcoming(&harness),
        [
            "Lanterns",
            "Glass Harbour",
            "Snowfield",
            "Lanterns",
            "Afterglow"
        ]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Play Next")
            .is_none(),
        "closed"
    );
    assert!(
        harness
            .state()
            .notices()
            .iter()
            .any(|notice| notice.contains("will play next"))
    );

    // A right click on a row opens the same menu.
    button(&harness, "Glass Harbour").click_secondary();
    harness.run_ok();
    button(&harness, "Add to Queue").click();
    harness.run_ok();
    assert_eq!(
        upcoming(&harness).last().map(String::as_str),
        Some("Glass Harbour")
    );
    assert_eq!(upcoming(&harness).len(), 6);
    assert_eq!(
        calls(&log),
        Vec::<String>::new(),
        "playback was not interrupted"
    );

    // Next plays the track queued next.
    button(&harness, "Next").click();
    harness.run_ok();
    assert_eq!(calls(&log), ["start 04.wav"]);
    button(&harness, "Now playing: Lanterns by Aurora Fields");

    // The menu leads to the artist.
    button(&harness, "More options for Snowfield").click();
    harness.run_ok();
    button(&harness, "Go to Artist").click();
    harness.run_ok();
    assert!(matches!(harness.state().page(), Page::Artist(_)));
}

#[test]
fn play_next_with_an_empty_queue_plays_at_once() {
    let (_fixture, mut harness, log) = loaded();
    open_page(&mut harness, "Tracks");
    button(&harness, "More options for Voice Memo").click();
    harness.run_ok();
    button(&harness, "Play Next").click();
    harness.run_ok();
    assert_eq!(calls(&log), ["start Voice Memo.wav"]);
    assert_eq!(harness.state().playback().status(), Status::Playing);
    assert!(upcoming(&harness).is_empty());

    // A track without an album has no "Go to Album"; Escape closes the menu without leaving
    // the page.
    button(&harness, "More options for Demo Take 3").click();
    harness.run_ok();
    button(&harness, "Go to Artist");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Go to Album")
            .is_none()
    );
    harness.key_press(Key::Escape);
    harness.run_ok();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Go to Artist")
            .is_none()
    );
    assert_eq!(harness.state().page(), &Page::Tracks);
}

#[test]
fn the_floating_player_seeks_mutes_and_opens_the_album() {
    let (_fixture, mut harness, log) = loaded();
    open_page(&mut harness, "Albums");
    button(&harness, "Play Northern Lights").click();
    harness.run_ok();
    assert_eq!(calls(&log), ["start 01.wav"]);
    open_page(&mut harness, "Home");

    // A click on the line seeks.
    harness.get_by_role_and_label(Role::Slider, "Seek").click();
    harness.run_ok();
    let seeks = calls(&log);
    assert_eq!(seeks.len(), 1, "{seeks:?}");
    assert!(seeks[0].starts_with("seek "), "{seeks:?}");

    // Mute and unmute.
    button(&harness, "Mute").click();
    harness.run_ok();
    assert!(harness.state().playback().muted());
    button(&harness, "Unmute").click();
    harness.run_ok();
    assert!(!harness.state().playback().muted());
    harness.get_by_role_and_label(Role::Slider, "Volume");

    // Previous restarts the album's first track; play/pause.
    button(&harness, "Pause").click();
    harness.run_ok();
    assert_eq!(harness.state().playback().status(), Status::Paused);
    button(&harness, "Play").click();
    harness.run_ok();
    assert_eq!(harness.state().playback().status(), Status::Playing);

    // The playing track opens its album.
    button(&harness, "Now playing: Polar Night by Aurora Fields").click();
    harness.run_ok();
    let app = harness.state();
    let Page::Album(id) = app.page() else {
        panic!("{:?}", app.page());
    };
    let album = app.library_view().unwrap().album(id).unwrap();
    assert_eq!(album.name, "Northern Lights");

    // The queue opens and closes from the player.
    button(&harness, "Show the queue").click();
    harness.run_ok();
    harness.get_by_label("Playing Next");
    button(&harness, "Hide the queue").click();
    harness.run_ok();
    assert!(harness.query_by_label("Playing Next").is_none());
}
