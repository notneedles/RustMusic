//! The update from start to end: a copy of the built player, in a temporary folder, is run
//! with `--update` against a fake GitHub, through the test variables that only builds with
//! the `update-test-hooks` feature read. The new version in the fake releases is the small
//! test program `rustmusic-update-test-program`, which answers `rustmusic 9.9.9`.
//!
//! On Windows, the copy that runs replaces its own `.exe` while it runs: this is the proof
//! that a running program is renamed, never written over.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use rustmusic_player::update::{
    ArchiveKind, Build, LEFTOVER_SUFFIX, REPOSITORY_ID, STAGING_NAME, clean_leftovers, old_path,
    this_build,
};
use sha2::{Digest, Sha256};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const PLAYER: &str = env!("CARGO_BIN_EXE_rustmusic");
const NEW_PROGRAM: &str = env!("CARGO_BIN_EXE_rustmusic-update-test-program");
const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// The program's file name on this system.
fn program_name() -> &'static str {
    if cfg!(windows) {
        "rustmusic.exe"
    } else {
        "rustmusic"
    }
}

/// A folder with a copy of the player, and files that must never be touched.
struct Installed {
    _dir: tempfile::TempDir,
    program: PathBuf,
    sum: String,
}

impl Installed {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("RustMusic");
        std::fs::create_dir(&folder).unwrap();
        let program = folder.join(program_name());
        std::fs::copy(PLAYER, &program).unwrap();
        std::fs::write(folder.join("README.md"), b"readme").unwrap();
        std::fs::write(folder.join("rustmusic-server"), b"server").unwrap();
        let program = dunce::canonicalize(program).unwrap();
        let sum = file_sum(&program);
        Self {
            _dir: dir,
            program,
            sum,
        }
    }

    fn folder(&self) -> &Path {
        self.program.parent().unwrap()
    }

    /// The names in the program's folder, sorted.
    fn listing(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The program is the one copied, and nothing was added next to it.
    fn assert_unchanged(&self, case: &str) {
        assert_eq!(file_sum(&self.program), self.sum, "{case}: program changed");
        let mut expected = vec![
            "README.md".to_owned(),
            program_name().to_owned(),
            "rustmusic-server".to_owned(),
        ];
        expected.sort();
        assert_eq!(self.listing(), expected, "{case}: leftovers");
    }
}

fn file_sum(path: &Path) -> String {
    use std::io::Read as _;
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path).unwrap();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer).unwrap();
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    hex(hasher.finalize().as_slice())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What `program --version` prints.
fn version_of(program: &Path) -> String {
    let output = Command::new(program).arg("--version").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

/// Runs `program --update` with the fake GitHub at `api`; returns the exit status and what
/// it printed.
async fn run_update(program: &Path, api: &str, pretend: Option<&str>) -> (i32, String) {
    let mut command = Command::new(program);
    command
        .arg("--update")
        .env("RUSTMUSIC_UPDATE_API", api)
        .env_remove("RUSTMUSIC_UPDATE_TOKEN")
        .env_remove("RUSTMUSIC_UPDATE_PRETEND_VERSION");
    if let Some(version) = pretend {
        command.env("RUSTMUSIC_UPDATE_PRETEND_VERSION", version);
    }
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap(), text)
}

/// A release archive for `build` in the layout of `release.yml`, with `program` as the new
/// player (and an `Info.plist` saying `plist` in the macOS bundle).
fn archive(build: &Build, tag: &str, program: &[u8], plist: &[u8]) -> Vec<u8> {
    let top = build.top_folder(tag);
    let mut files: Vec<(String, Vec<u8>, u32)> = vec![
        (format!("{top}/README.md"), b"new readme".to_vec(), 0o644),
        (format!("{top}/LICENSE"), b"licence".to_vec(), 0o644),
        (format!("{top}/{}", build.program), program.to_vec(), 0o755),
    ];
    if build.kind == ArchiveKind::Zip {
        files.push((
            format!("{top}/rustmusic-server.exe"),
            b"new server".to_vec(),
            0o755,
        ));
    } else {
        files.push((
            format!("{top}/rustmusic-server"),
            b"new server".to_vec(),
            0o755,
        ));
    }
    if build.program.starts_with("RustMusic.app/") {
        files.push((
            format!("{top}/RustMusic.app/Contents/Info.plist"),
            plist.to_vec(),
            0o644,
        ));
        files.push((
            format!("{top}/RustMusic.app/Contents/_CodeSignature/CodeResources"),
            b"seal".to_vec(),
            0o644,
        ));
    }
    match build.kind {
        ArchiveKind::TarGz => {
            let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            let mut builder = tar::Builder::new(encoder);
            let mut folders: Vec<String> = Vec::new();
            for (name, _, _) in &files {
                let parts: Vec<&str> = name.split('/').collect();
                let mut folder = String::new();
                for part in &parts[..parts.len() - 1] {
                    folder.push_str(part);
                    folder.push('/');
                    if !folders.contains(&folder) {
                        folders.push(folder.clone());
                    }
                }
            }
            for folder in &folders {
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(tar::EntryType::Directory);
                header.set_mode(0o755);
                header.set_size(0);
                builder
                    .append_data(&mut header, folder, std::io::empty())
                    .unwrap();
            }
            for (name, data, mode) in &files {
                let mut header = tar::Header::new_gnu();
                header.set_mode(*mode);
                header.set_size(data.len() as u64);
                builder
                    .append_data(&mut header, name, data.as_slice())
                    .unwrap();
            }
            builder.into_inner().unwrap().finish().unwrap()
        }
        ArchiveKind::Zip => {
            use zip::write::SimpleFileOptions;
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            writer
                .add_directory(format!("{top}/"), SimpleFileOptions::default())
                .unwrap();
            for (name, data, mode) in &files {
                let options = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(*mode);
                writer.start_file(name.as_str(), options).unwrap();
                writer.write_all(data).unwrap();
            }
            writer.finish().unwrap().into_inner()
        }
    }
}

/// A release on the fake GitHub.
struct FakeRelease {
    tag: String,
    draft: bool,
    prerelease: bool,
    /// The archive's name and bytes.
    archive: Option<(String, Vec<u8>)>,
    /// The size listed for the archive, when not its real size.
    listed_size: Option<u64>,
    /// GitHub's digest of the archive, when not the right one.
    digest: Option<String>,
    /// The sums file, when not the right one; `Some(None)` leaves it out.
    sums: Option<Option<String>>,
}

impl FakeRelease {
    /// A release `tag` whose archive for this build holds `program`.
    fn new(tag: &str, program: &[u8]) -> Self {
        let build = this_build().unwrap_or(Build::LINUX);
        Self {
            tag: tag.to_owned(),
            draft: false,
            prerelease: false,
            archive: Some((
                build.asset_name(tag),
                archive(&build, tag, program, b"new plist"),
            )),
            listed_size: None,
            digest: None,
            sums: None,
        }
    }

    /// The release with the new test program.
    fn with_new_program(tag: &str) -> Self {
        Self::new(tag, &std::fs::read(NEW_PROGRAM).unwrap())
    }

    /// Puts the release on `server`: its description, the archive and the sums file, each
    /// asset served as GitHub does (a redirect to the file host).
    async fn serve(&self, server: &MockServer) {
        let mut assets = Vec::new();
        let mut files: Vec<(u64, String, Vec<u8>)> = Vec::new();
        if let Some((name, bytes)) = &self.archive {
            let sum = hex(Sha256::digest(bytes).as_slice());
            let digest = self
                .digest
                .clone()
                .unwrap_or_else(|| format!("sha256:{sum}"));
            assets.push(serde_json::json!({
                "id": 11,
                "name": name,
                "size": self.listed_size.unwrap_or(bytes.len() as u64),
                "digest": digest,
            }));
            files.push((11, name.clone(), bytes.clone()));
            let sums = match &self.sums {
                Some(sums) => sums.clone(),
                None => Some(format!(
                    "{sum}  {name}\n{}  rustmusic-x-other.tar.gz\n",
                    "0".repeat(64)
                )),
            };
            if let Some(sums) = sums {
                assets.push(serde_json::json!({
                    "id": 12,
                    "name": "SHA256SUMS.txt",
                    "size": sums.len(),
                    "digest": null,
                }));
                files.push((12, "SHA256SUMS.txt".to_owned(), sums.into_bytes()));
            }
        }
        let release = serde_json::json!({
            "tag_name": self.tag,
            "draft": self.draft,
            "prerelease": self.prerelease,
            "assets": assets,
        });
        Mock::given(method("GET"))
            .and(path(format!(
                "/repositories/{REPOSITORY_ID}/releases/latest"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(release))
            .mount(server)
            .await;
        for (id, name, bytes) in files {
            Mock::given(method("GET"))
                .and(path(format!(
                    "/repositories/{REPOSITORY_ID}/releases/assets/{id}"
                )))
                .respond_with(
                    ResponseTemplate::new(302)
                        .insert_header("location", format!("{}/download/{name}", server.uri())),
                )
                .mount(server)
                .await;
            Mock::given(method("GET"))
                .and(path(format!("/download/{name}")))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
                .mount(server)
                .await;
        }
    }
}

async fn requests(server: &MockServer) -> Vec<Request> {
    server.received_requests().await.unwrap()
}

/// Whether anything but the release description was asked for.
async fn downloaded_anything(server: &MockServer) -> bool {
    requests(server).await.iter().any(|request| {
        let path = request.url.path();
        path.contains("/releases/assets/") || path.starts_with("/download/")
    })
}

fn header<'a>(request: &'a Request, name: &str) -> &'a str {
    request
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
}

/// Removes the `.before-update` copy as a normal start would (Windows may hold a program that has just
/// exited for a moment).
fn clean_up_as_at_start(program: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        clean_leftovers(program, SystemTime::now());
        if !old_path(program).exists() || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn skip_without_build() -> bool {
    if this_build().is_none() {
        eprintln!("this build has no release archive: it cannot install updates");
        return true;
    }
    false
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_newer_release_replaces_the_program() {
    if skip_without_build() {
        return;
    }
    let installed = Installed::new();
    let server = MockServer::start().await;
    FakeRelease::with_new_program("9.9.9").serve(&server).await;

    let (status, output) = run_update(&installed.program, &server.uri(), None).await;
    assert_eq!(status, 0, "{output}");
    assert!(
        output.contains("9.9.9 is installed. Restart RustMusic to use it."),
        "{output}"
    );
    assert_eq!(version_of(&installed.program), "rustmusic 9.9.9");
    // The old program waits next to it, untouched, for the next start.
    let old = old_path(&installed.program);
    assert_eq!(file_sum(&old), installed.sum);
    if !cfg!(windows) {
        assert_eq!(version_of(&old), format!("rustmusic {RUNNING}"));
    }
    // Nothing else changed, and the staging folder is gone.
    let folder = installed.folder();
    assert_eq!(std::fs::read(folder.join("README.md")).unwrap(), b"readme");
    assert_eq!(
        std::fs::read(folder.join("rustmusic-server")).unwrap(),
        b"server"
    );
    assert!(!folder.join(STAGING_NAME).exists());

    // What was asked of GitHub, and how.
    let requests = requests(&server).await;
    let release = requests
        .iter()
        .find(|request| request.url.path().ends_with("/releases/latest"))
        .unwrap();
    assert_eq!(header(release, "accept"), "application/vnd.github+json");
    assert_eq!(header(release, "x-github-api-version"), "2022-11-28");
    assert!(
        header(release, "user-agent").starts_with(&format!("RustMusic/{RUNNING} (")),
        "{}",
        header(release, "user-agent")
    );
    assert_eq!(header(release, "authorization"), "");
    for id in [11, 12] {
        let asset = requests
            .iter()
            .find(|request| {
                request
                    .url
                    .path()
                    .ends_with(&format!("/releases/assets/{id}"))
            })
            .unwrap();
        assert_eq!(header(asset, "accept"), "application/octet-stream");
    }

    // The next start removes the old program.
    clean_up_as_at_start(&installed.program);
    assert!(!old.exists());
    assert_eq!(version_of(&installed.program), "rustmusic 9.9.9");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_same_or_an_older_release_is_up_to_date() {
    let installed = Installed::new();
    for (tag, pretend) in [(RUNNING, None), ("5.0.0", None), ("9.9.9", Some("9.9.9"))] {
        let server = MockServer::start().await;
        FakeRelease::with_new_program(tag).serve(&server).await;
        let (status, output) = run_update(&installed.program, &server.uri(), pretend).await;
        assert_eq!(status, 0, "{tag}: {output}");
        assert!(output.contains("is up to date"), "{tag}: {output}");
        assert!(!downloaded_anything(&server).await, "{tag}: downloaded");
        installed.assert_unchanged(tag);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drafts_pre_releases_and_other_tags_are_ignored() {
    let installed = Installed::new();
    let mut draft = FakeRelease::with_new_program("9.9.9");
    draft.draft = true;
    let mut prerelease = FakeRelease::with_new_program("9.9.9");
    prerelease.prerelease = true;
    let named = FakeRelease::with_new_program("v9.9.9");
    let beta = FakeRelease::with_new_program("9.9.9-beta");
    for (case, release) in [
        ("draft", draft),
        ("pre-release", prerelease),
        ("v9.9.9", named),
        ("beta", beta),
    ] {
        let server = MockServer::start().await;
        release.serve(&server).await;
        let (status, output) = run_update(&installed.program, &server.uri(), None).await;
        assert_eq!(status, 0, "{case}: {output}");
        assert!(output.contains("is up to date"), "{case}: {output}");
        assert!(!downloaded_anything(&server).await, "{case}: downloaded");
        installed.assert_unchanged(case);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bad_download_changes_nothing() {
    if skip_without_build() {
        return;
    }
    let build = this_build().unwrap();
    let new_program = std::fs::read(NEW_PROGRAM).unwrap();
    let mut cases: Vec<(&str, FakeRelease, &str)> = Vec::new();

    let mut wrong_sum = FakeRelease::with_new_program("9.9.9");
    wrong_sum.sums = Some(Some(format!(
        "{}  {}\n",
        "ab".repeat(32),
        build.asset_name("9.9.9")
    )));
    cases.push(("wrong checksum", wrong_sum, "SHA256SUMS.txt says"));

    let mut no_line = FakeRelease::with_new_program("9.9.9");
    no_line.sums = Some(Some(format!("{}  other.zip\n", "ab".repeat(32))));
    cases.push(("no line for the archive", no_line, "has no sum for"));

    let mut no_sums = FakeRelease::with_new_program("9.9.9");
    no_sums.sums = Some(None);
    cases.push(("no sums file", no_sums, "has no SHA256SUMS.txt"));

    let mut wrong_digest = FakeRelease::with_new_program("9.9.9");
    wrong_digest.digest = Some(format!("sha256:{}", "cd".repeat(32)));
    cases.push(("wrong digest", wrong_digest, "GitHub's digest says"));

    let mut wrong_size = FakeRelease::with_new_program("9.9.9");
    let real = wrong_size.archive.as_ref().unwrap().1.len() as u64;
    wrong_size.listed_size = Some(real + 1);
    cases.push(("size not as listed", wrong_size, "instead of the"));

    // The program in the archive says it is 9.9.9, but the release is 9.9.8.
    cases.push((
        "wrong version",
        FakeRelease::new("9.9.8", &new_program),
        "the new program says",
    ));

    // A damaged archive, whose sums are those of the damaged file.
    let mut damaged = FakeRelease::with_new_program("9.9.9");
    if let Some((_, bytes)) = &mut damaged.archive {
        bytes.truncate(bytes.len() / 2);
    }
    cases.push(("damaged archive", damaged, "the archive is damaged"));

    for (case, release, reason) in cases {
        let installed = Installed::new();
        let server = MockServer::start().await;
        release.serve(&server).await;
        let (status, output) = run_update(&installed.program, &server.uri(), None).await;
        assert_eq!(status, 1, "{case}: {output}");
        assert!(
            output.contains("could not be installed"),
            "{case}: {output}"
        );
        assert!(output.contains(reason), "{case}: {output}");
        installed.assert_unchanged(case);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_an_archive_for_this_system_the_new_version_is_only_reported() {
    let installed = Installed::new();
    let mut release = FakeRelease::with_new_program("9.9.9");
    // Only an archive for a system nobody uses.
    if let Some((name, _)) = &mut release.archive {
        *name = "rustmusic-9.9.9-riscv64gc-unknown-linux-gnu.tar.gz".to_owned();
    }
    let server = MockServer::start().await;
    release.serve(&server).await;
    let (status, output) = run_update(&installed.program, &server.uri(), None).await;
    assert_eq!(status, 1, "{output}");
    assert!(output.contains("9.9.9 is available"), "{output}");
    assert!(!downloaded_anything(&server).await);
    installed.assert_unchanged("no archive");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_github_cannot_be_asked_nothing_changes() {
    let installed = Installed::new();

    let limited = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(403)
                .insert_header("x-ratelimit-limit", "60")
                .insert_header("x-ratelimit-remaining", "0")
                .set_body_string(r#"{"message": "API rate limit exceeded"}"#),
        )
        .mount(&limited)
        .await;
    let (status, output) = run_update(&installed.program, &limited.uri(), None).await;
    assert_eq!(status, 2, "{output}");
    assert!(
        output.contains("Could not look for a new version"),
        "{output}"
    );
    assert!(output.contains("rate limit"), "{output}");
    installed.assert_unchanged("rate limit");

    let broken = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&broken)
        .await;
    let (status, output) = run_update(&installed.program, &broken.uri(), None).await;
    assert_eq!(status, 2, "{output}");
    installed.assert_unchanged("server error");

    // Nobody listening.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (status, output) = run_update(
        &installed.program,
        &format!("http://127.0.0.1:{port}"),
        None,
    )
    .await;
    assert_eq!(status, 2, "{output}");
    installed.assert_unchanged("no server");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_cannot_be_written_is_reported_quietly() {
    use std::os::unix::fs::PermissionsExt as _;
    if skip_without_build() {
        return;
    }
    let installed = Installed::new();
    let folder = installed.folder().to_path_buf();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    // The superuser writes anyway: then there is nothing to test.
    let probe = folder.join("probe");
    if std::fs::write(&probe, b"x").is_ok() {
        std::fs::remove_file(&probe).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("running as the superuser: the folder is always writable");
        return;
    }
    let server = MockServer::start().await;
    FakeRelease::with_new_program("9.9.9").serve(&server).await;
    let (status, output) = run_update(&installed.program, &server.uri(), None).await;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(status, 1, "{output}");
    assert!(
        output.contains("9.9.9 is available, but RustMusic cannot write to its folder."),
        "{output}"
    );
    assert!(!downloaded_anything(&server).await);
    installed.assert_unchanged("read-only folder");
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bundle_is_replaced_whole_and_keeps_its_name() {
    if skip_without_build() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("My Player.app");
    let macos = bundle.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).unwrap();
    std::fs::copy(PLAYER, macos.join("rustmusic")).unwrap();
    std::fs::write(bundle.join("Contents/Info.plist"), b"old plist").unwrap();
    std::fs::write(dir.path().join("rustmusic-server"), b"server").unwrap();
    let program = dunce::canonicalize(macos.join("rustmusic")).unwrap();
    let bundle = dunce::canonicalize(&bundle).unwrap();

    let server = MockServer::start().await;
    FakeRelease::with_new_program("9.9.9").serve(&server).await;
    let (status, output) = run_update(&program, &server.uri(), None).await;
    assert_eq!(status, 0, "{output}");
    assert_eq!(version_of(&program), "rustmusic 9.9.9");
    assert_eq!(
        std::fs::read(bundle.join("Contents/Info.plist")).unwrap(),
        b"new plist"
    );
    assert!(
        bundle
            .join("Contents/_CodeSignature/CodeResources")
            .exists()
    );
    let old = old_path(&bundle);
    assert_eq!(
        std::fs::read(old.join("Contents/Info.plist")).unwrap(),
        b"old plist"
    );
    assert!(!dir.path().join("RustMusic.app").exists());
    assert_eq!(
        std::fs::read(dir.path().join("rustmusic-server")).unwrap(),
        b"server"
    );
    clean_up_as_at_start(&bundle);
    assert!(!old.exists());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_already_replaced_by_an_update_does_not_update_its_leftover() {
    if skip_without_build() {
        return;
    }
    // What an update leaves while the old copy still runs: the old program renamed with the
    // leftover suffix, and the new one under the program's name.
    let dir = tempfile::tempdir().unwrap();
    let new = dir.path().join("rustmusic");
    std::fs::copy(NEW_PROGRAM, &new).unwrap();
    let leftover = dunce::canonicalize(dir.path())
        .unwrap()
        .join(format!("rustmusic{LEFTOVER_SUFFIX}"));
    std::fs::copy(PLAYER, &leftover).unwrap();
    let (new_sum, leftover_sum) = (file_sum(&new), file_sum(&leftover));

    let server = MockServer::start().await;
    FakeRelease::with_new_program("9.9.9").serve(&server).await;
    let (status, output) = run_update(&leftover, &server.uri(), None).await;
    assert_eq!(status, 0, "{output}");
    assert!(
        output.contains("A newer RustMusic is already installed. Restart RustMusic to use it."),
        "{output}"
    );
    assert!(!downloaded_anything(&server).await);
    assert_eq!(file_sum(&new), new_sum);
    assert_eq!(file_sum(&leftover), leftover_sum);
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["rustmusic", "rustmusic.before-update"]);

    // Nothing in its place any more: said plainly, and nothing changes.
    std::fs::remove_file(&new).unwrap();
    let (status, output) = run_update(&leftover, &server.uri(), None).await;
    assert_eq!(status, 1, "{output}");
    assert!(output.contains("nothing is at"), "{output}");
    assert_eq!(file_sum(&leftover), leftover_sum);
    assert!(!new.exists());
}
