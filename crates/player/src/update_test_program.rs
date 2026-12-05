//! A stand-in for "the new version" in the update tests, built only with the
//! `update-test-hooks` feature and never published: it answers `--version` with
//! `rustmusic 9.9.9`, as a newer RustMusic would, and does nothing else.

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("rustmusic 9.9.9");
            ExitCode::SUCCESS
        }
        _ => ExitCode::FAILURE,
    }
}
