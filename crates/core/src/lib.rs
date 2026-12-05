//! The library shared by the two RustMusic programs, the desktop player (`rustmusic`) and the
//! HTTP server (`rustmusic-server`): walking a music folder, reading tags, grouping tracks into
//! albums and artists, finding cover images (embedded, next to the music, or online from the
//! Cover Art Archive) and looking up tracks on MusicBrainz.
//!
//! Nothing here knows about HTTP, a window or sound. The `http` feature only adds the HTTP
//! answer of [`AppError`] for the server.

pub mod cache;
pub mod config;
pub mod covers;
pub mod error;
pub mod grouping;
pub mod library;
pub mod models;
pub mod online;
pub mod text;

pub use config::Config;
pub use error::AppError;
