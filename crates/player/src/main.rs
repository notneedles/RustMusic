// A window program on Windows: no console window opens with it. The command-line options
// attach to the console they are started from (see `console`).
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

const USAGE: &str = "\
Usage: rustmusic [OPTION]

Opens the RustMusic music player.

Options:
  --server      run the RustMusic HTTP server instead of the player, until it is stopped
                (Ctrl+C); `rustmusic --server --help` lists its settings
  --self-test   open the window on a small generated library, draw a few frames, close,
                and exit with status 0 when everything worked
  --update      look for a new version on GitHub now, install it, say what happened and
                exit: status 0 when up to date or updated, 2 when GitHub could not be
                asked, 1 when a new version was found but could not be installed
  --licences    print the licences of RustMusic and of its interface font
  --version     print the version
  --help        print this help";

const SERVER_USAGE: &str = "\
Usage: rustmusic --server

Runs the RustMusic HTTP server: it serves the tags, the cover images and the audio files of
a music folder over HTTP, on this computer only unless RUSTMUSIC_HOST says otherwise. It runs
until it is stopped (Ctrl+C, or closing its console window). Exit status 0 after a normal
stop, 1 on any error.";

// `BUNDLED_EXTENSIONS`: the extension packages of vendor/extensions, listed by build.rs. Only
// this program carries them, not the library or its tests.
include!(concat!(env!("OUT_DIR"), "/bundled_extensions.rs"));

/// On Windows, gives the command-line options a console to print to; nothing elsewhere.
fn console(allocate: bool) {
    #[cfg(windows)]
    rustmusic_player::console::attach(allocate);
    #[cfg(not(windows))]
    let _ = allocate;
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // The server starts its own log (`info` by default), exactly as `rustmusic-server` does.
    match arguments.as_slice() {
        ["--server"] => {
            console(true);
            return rustmusic_server::serve_from_environment(
                "see `rustmusic --server --help` for the available settings",
            );
        }
        ["--server", "--help" | "-h"] => {
            console(false);
            println!("{SERVER_USAGE}\n\n{}", rustmusic_server::SETTINGS_HELP);
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    match arguments.as_slice() {
        [] => rustmusic_player::run(BUNDLED_EXTENSIONS),
        ["--self-test"] => rustmusic_player::selftest::run(),
        ["--update"] => {
            console(false);
            rustmusic_player::update::run_command_line()
        }
        ["--licences" | "--licenses"] => {
            console(false);
            print!("{}", rustmusic_player::licences::text());
            ExitCode::SUCCESS
        }
        ["--version" | "-V"] => {
            console(false);
            println!("rustmusic {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["--help" | "-h"] => {
            console(false);
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            console(false);
            eprintln!("rustmusic: unknown arguments: {}", arguments.join(" "));
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
