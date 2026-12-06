//! `rustmusic-server`: the server on its own, for those who build RustMusic from source. The
//! releases ship one program, `rustmusic`, whose `--server` option runs the same code.

use std::process::ExitCode;

fn main() -> ExitCode {
    rustmusic_server::serve_from_environment("see .env.example for the available settings")
}
