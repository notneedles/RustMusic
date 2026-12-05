use std::net::TcpListener;
use std::process::ExitCode;

use rustmusic_server::Config;

fn main() -> ExitCode {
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
            eprintln!("rustmusic-server: see .env.example for the available settings");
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

    let result = actix_web::rt::System::new()
        .block_on(async move { rustmusic_server::run(config, listener)?.await });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rustmusic-server: server error: {error}");
            ExitCode::FAILURE
        }
    }
}
