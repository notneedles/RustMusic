//! RustMusic: a local music library server. It reads a folder of music files and serves their
//! tags, their cover images and the files themselves over HTTP. It works fully offline; when
//! online extras are on, it can also fetch a missing album cover from the Cover Art Archive and
//! look up details of a track on MusicBrainz.
//!
//! [`serve_from_environment`] is the whole server program: it reads the `.env` file and the
//! [`Config`], listens and calls [`run`]. Both `rustmusic-server` (`src/main.rs`, for those
//! who build from source) and `rustmusic --server` (the desktop player's program, which is what
//! the releases ship) call it. Tests call [`run`] or [`run_with_state`] with their own listener
//! to start the app in-process.
//!
//! Scanning, tags, grouping, covers and the online client live in the shared `rustmusic-core`
//! library, which the desktop player uses too; its modules are re-exported here.

pub mod host;
pub mod routes;

pub use rustmusic_core::{cache, config, covers, error, grouping, library, models, online, text};

use std::io;
use std::net::TcpListener;
use std::process::ExitCode;

use actix_cors::Cors;
use actix_web::dev::Server;
use actix_web::http::header;
use actix_web::middleware::{DefaultHeaders, Logger, from_fn};
use actix_web::{App, HttpServer, web};

pub use config::Config;
pub use error::AppError;
pub use routes::AppState;

use host::{HostPolicy, host_guard};

/// The settings of the server, for a `--help` text: the variables it reads (from the
/// environment, or from a `.env` file in the folder it is started from) and their defaults.
pub const SETTINGS_HELP: &str = "\
Settings (environment variables, or lines VARIABLE=value in a .env file in the folder the
server is started from; variables already set in the environment win; all are optional):
  RUSTMUSIC_HOST             address to listen on (default 127.0.0.1)
  RUSTMUSIC_PORT             port to listen on (default 8080)
  RUSTMUSIC_ALLOWED_ORIGINS  comma-separated origins allowed by CORS
                             (default http://localhost:3000)
  RUSTMUSIC_LIBRARY_ROOT     when set, only folders and files inside it may be read
  RUSTMUSIC_ONLINE           true or false (default true): missing album covers from the
                             Cover Art Archive and track details from MusicBrainz; with false,
                             no outgoing request is made at all
  RUST_LOG                   log filter: error, warn, info, debug or trace (default info)
  RUSTMUSIC_MUSICBRAINZ_URL  base address of MusicBrainz (only useful for tests)
  RUSTMUSIC_COVERART_URL     base address of the Cover Art Archive (only useful for tests)";

/// The server program: reads the `.env` file of the current folder (variables already set
/// win), starts the log (`RUST_LOG`, `info` by default), reads the [`Config`], listens and
/// serves until it is stopped. Problems are printed on standard error with the
/// `rustmusic-server:` prefix, followed by `settings_hint` after an invalid configuration
/// (where to read about the settings). Exit status 0 after a normal stop, 1 on any error.
pub fn serve_from_environment(settings_hint: &str) -> ExitCode {
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        eprintln!("rustmusic-server: cannot read the .env file: {error}");
        return ExitCode::FAILURE;
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("rustmusic-server: invalid configuration: {error}");
            eprintln!("rustmusic-server: {settings_hint}");
            return ExitCode::FAILURE;
        }
    };

    let listener = match TcpListener::bind((config.host.as_str(), config.port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "rustmusic-server: cannot listen on {}:{}: {error}",
                config.host, config.port
            );
            return ExitCode::FAILURE;
        }
    };
    match listener.local_addr() {
        Ok(address) => log::info!(
            "RustMusic {} listening on http://{address}",
            env!("CARGO_PKG_VERSION")
        ),
        Err(error) => log::warn!("cannot read the listening address: {error}"),
    }
    if config.online {
        log::info!(
            "online extras are on: missing covers and lookups may ask MusicBrainz and the Cover Art Archive (set RUSTMUSIC_ONLINE=false to turn them off)"
        );
    } else {
        log::info!("online extras are off: no outgoing requests are made");
    }

    let result = actix_web::rt::System::new().block_on(async move { run(config, listener)?.await });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rustmusic-server: server error: {error}");
            ExitCode::FAILURE
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_help_names_every_variable_and_its_default() {
        use config::vars;
        for variable in [
            vars::HOST,
            vars::PORT,
            vars::ALLOWED_ORIGINS,
            vars::LIBRARY_ROOT,
            vars::ONLINE,
            vars::MUSICBRAINZ_URL,
            vars::COVERART_URL,
            "RUST_LOG",
        ] {
            assert!(SETTINGS_HELP.contains(variable), "{variable}");
        }
        for default in [
            config::DEFAULT_HOST.to_owned(),
            config::DEFAULT_PORT.to_string(),
            config::DEFAULT_ALLOWED_ORIGINS.to_owned(),
        ] {
            assert!(SETTINGS_HELP.contains(&default), "{default}");
        }
    }
}
