// A window program on Windows: no console window opens with it.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

const USAGE: &str = "\
Usage: rustmusic [OPTION]

Opens the RustMusic music player.

Options:
  --self-test   open the window on a small generated library, draw a few frames, close,
                and exit with status 0 when everything worked
  --version     print the version
  --help        print this help";

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => rustmusic_player::run(),
        ["--self-test"] => rustmusic_player::selftest::run(),
        ["--version" | "-V"] => {
            println!("rustmusic {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("rustmusic: unknown arguments: {}", arguments.join(" "));
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
