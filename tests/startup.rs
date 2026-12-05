//! Start-up behaviour of the `rustmusic` binary.

use std::process::{Command, Output};

/// Runs the binary in an empty folder (so no `.env` is loaded) with only `vars` set.
fn run_binary(vars: &[(&str, &str)]) -> Output {
    let folder = tempfile::tempdir().expect("temporary folder");
    Command::new(env!("CARGO_BIN_EXE_rustmusic"))
        .current_dir(folder.path())
        .env_clear()
        .envs(vars.iter().copied())
        .output()
        .expect("run the binary")
}

#[test]
fn missing_credentials_stop_the_program() {
    let output = run_binary(&[]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("SPOTIFY_CLIENT_ID is required"), "{stderr}");
    assert!(
        stderr.contains("SPOTIFY_CLIENT_SECRET is required"),
        "{stderr}"
    );
}

#[test]
fn invalid_values_are_reported_at_start() {
    let output = run_binary(&[
        ("SPOTIFY_CLIENT_ID", "id"),
        ("SPOTIFY_CLIENT_SECRET", "secret"),
        ("RUSTMUSIC_PORT", "99999"),
        ("RUSTMUSIC_ALLOWED_ORIGINS", "http://localhost:3000,"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("RUSTMUSIC_PORT is invalid"), "{stderr}");
    assert!(
        stderr.contains("RUSTMUSIC_ALLOWED_ORIGINS is invalid"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("secret"),
        "the secret is never printed: {stderr}"
    );
}

#[test]
fn credentials_from_a_dotenv_file_are_used() {
    let folder = tempfile::tempdir().expect("temporary folder");
    std::fs::write(
        folder.path().join(".env"),
        "SPOTIFY_CLIENT_ID=id\nSPOTIFY_CLIENT_SECRET=secret\nRUSTMUSIC_PORT=not-a-port\n",
    )
    .expect("write .env");
    let output = Command::new(env!("CARGO_BIN_EXE_rustmusic"))
        .current_dir(folder.path())
        .env_clear()
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("is required"), "{stderr}");
    assert!(stderr.contains("RUSTMUSIC_PORT is invalid"), "{stderr}");
}
