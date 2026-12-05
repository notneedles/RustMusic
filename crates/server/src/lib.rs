//! RustMusic: a local music library server. It reads a folder of music files and serves their
//! tags, their cover images and the files themselves over HTTP. It works fully offline; when
//! online extras are on, it can also fetch a missing album cover from the Cover Art Archive and
//! look up details of a track on MusicBrainz.
//!
//! The binary (`src/main.rs`, the `rustmusic-server` program) reads the [`Config`] and calls
//! [`run`]; tests call [`run`] or [`run_with_state`] with their own listener to start the app
//! in-process.
//!
//! Scanning, tags, grouping, covers and the online client live in the shared `rustmusic-core`
//! library, which the desktop player uses too; its modules are re-exported here.

pub mod host;
pub mod routes;

pub use rustmusic_core::{cache, config, covers, error, grouping, library, models, online, text};

use std::io;
use std::net::TcpListener;

use actix_cors::Cors;
use actix_web::dev::Server;
use actix_web::http::header;
use actix_web::middleware::{DefaultHeaders, Logger, from_fn};
use actix_web::{App, HttpServer, web};

pub use config::Config;
pub use error::AppError;
pub use routes::AppState;

use host::{HostPolicy, host_guard};

/// Starts the server on `listener`. The returned [`Server`] must be awaited or spawned.
pub fn run(config: Config, listener: TcpListener) -> io::Result<Server> {
    let state = web::Data::new(AppState::new(&config).map_err(io::Error::other)?);
    run_with_state(&config, state, listener)
}

/// Starts the server on `listener` with an existing state, which the caller may keep to look
/// at the caches. The returned [`Server`] must be awaited or spawned.
pub fn run_with_state(
    config: &Config,
    state: web::Data<AppState>,
    listener: TcpListener,
) -> io::Result<Server> {
    let address = listener.local_addr()?;
    let host_policy = web::Data::new(HostPolicy::for_bound_addr(address));
    let origins = config.allowed_origins.clone();

    let server = HttpServer::new(move || {
        let cors = origins
            .iter()
            .fold(Cors::default(), |cors, origin| cors.allowed_origin(origin))
            .allowed_methods(["GET"])
            .allowed_headers([
                header::ACCEPT,
                header::CONTENT_TYPE,
                header::AUTHORIZATION,
                header::RANGE,
            ])
            .expose_headers([
                header::CONTENT_RANGE,
                header::ACCEPT_RANGES,
                header::CONTENT_LENGTH,
            ])
            .max_age(3600);

        App::new()
            .app_data(state.clone())
            .app_data(host_policy.clone())
            .app_data(routes::query_config())
            .wrap(cors)
            .wrap(from_fn(host_guard))
            .wrap(Logger::default())
            // Outermost, so that every answer carries it, refusals and errors included.
            .wrap(DefaultHeaders::new().add((header::X_CONTENT_TYPE_OPTIONS, "nosniff")))
            .configure(routes::configure)
            .default_service(web::to(routes::not_found))
    })
    .listen(listener)?
    .run();

    Ok(server)
}
