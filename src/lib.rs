//! RustMusic: an HTTP API that scans a local music folder, reads the audio tags, looks each
//! track up on the Spotify Web API and returns tracks, albums and artists as JSON.
//!
//! The binary (`src/main.rs`) reads the [`Config`] and calls [`run`]; tests call [`run`] with
//! their own listener to start the app in-process.

pub mod config;
pub mod error;
pub mod grouping;
pub mod host;
pub mod library;
pub mod matching;
pub mod models;
pub mod routes;
pub mod spotify;

use std::io;
use std::net::TcpListener;

use actix_cors::Cors;
use actix_web::dev::Server;
use actix_web::http::header;
use actix_web::middleware::{Logger, from_fn};
use actix_web::{App, HttpServer, web};

pub use config::Config;
pub use error::AppError;

use host::{HostPolicy, host_guard};
use routes::AppState;
use spotify::SpotifyClient;

/// Starts the server on `listener`. The returned [`Server`] must be awaited or spawned.
pub fn run(config: Config, listener: TcpListener) -> io::Result<Server> {
    let address = listener.local_addr()?;
    let spotify = SpotifyClient::new(&config).map_err(io::Error::other)?;
    let state = web::Data::new(AppState {
        spotify,
        library_root: config.library_root.clone(),
    });
    let host_policy = web::Data::new(HostPolicy::for_bound_addr(address));
    let origins = config.allowed_origins;

    let server = HttpServer::new(move || {
        let cors = origins
            .iter()
            .fold(Cors::default(), |cors, origin| cors.allowed_origin(origin))
            .allowed_methods(["GET"])
            .allowed_headers([header::ACCEPT, header::CONTENT_TYPE, header::AUTHORIZATION])
            .max_age(3600);

        App::new()
            .app_data(state.clone())
            .app_data(host_policy.clone())
            .app_data(routes::query_config())
            .wrap(cors)
            .wrap(from_fn(host_guard))
            .wrap(Logger::default())
            .configure(routes::configure)
            .default_service(web::to(routes::not_found))
    })
    .listen(listener)?
    .run();

    Ok(server)
}
