//! RustMusic, the desktop music player: start it, choose your music folder, see your albums and
//! play them. It uses the shared `rustmusic-core` library directly (scanning, tags, grouping,
//! covers and the online client); it does not need the HTTP server.
//!
//! The binary (`src/main.rs`) calls [`run`]; tests build a [`PlayerApp`] on their own context
//! with a fake audio output.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic
    )
)]

pub mod app;
pub mod audio;
pub mod bar;
pub mod cover_store;
pub mod covers;
pub mod fixture;
pub mod folder_picker;
pub mod formats;
pub mod library_cache;
pub mod loader;
pub mod pages;
pub mod playback;
pub mod queue;
pub mod selftest;
pub mod settings;
pub mod testing;
pub mod theme;
pub mod views;
pub mod widgets;

use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui;

pub use app::{AppOptions, Page, PlayerApp};

/// The window settings: title, size, icon.
pub fn native_options() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustMusic")
        .with_app_id("rustmusic")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = app::window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    eframe::NativeOptions {
        viewport,
        ..Default::default()
    }
}

/// Opens the window and runs the player until it is closed.
pub fn run() -> ExitCode {
    let result = eframe::run_native(
        "RustMusic",
        native_options(),
        Box::new(|cc| {
            let ctx = cc.egui_ctx.clone();
            let output = audio::RodioOutput::open(Arc::new(move || ctx.request_repaint()));
            let options = AppOptions::new(Box::new(output));
            Ok(Box::new(PlayerApp::new(&cc.egui_ctx, options)))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("cannot open the window: {error}");
            eprintln!("rustmusic: cannot open the window: {error}");
            ExitCode::FAILURE
        }
    }
}
