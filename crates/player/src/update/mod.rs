//! Updates: looks for a newer release of RustMusic on GitHub, downloads the file made for
//! this build, checks it, and puts the new program in place of the running one for the next
//! start. Nothing restarts by itself.
//!
//! The same code serves the automatic check at start, the Check now button of the settings
//! and `rustmusic --update`:
//!
//! 1. the latest release of the repository (found by its number) counts when it is published
//!    (not a draft or a pre-release), its tag is a plain `N.N.N`, and it is newer than this
//!    program;
//! 2. only the five builds that are published install it (Windows x64, Linux x64 and arm64,
//!    macOS on Apple Silicon and on Intel); any other build only says that it exists;
//! 3. the file must have exactly the size GitHub lists, and its SHA-256 must be GitHub's own
//!    digest of it (a file without a readable SHA-256 digest is not installed);
//! 4. the new program is put in a staging folder next to what it replaces: on Windows the
//!    file is the program; on Linux it is an AppImage, which replaces the AppImage the program
//!    was started from; on macOS it is a disk image, from which the application bundle is
//!    copied. The new program must answer `--version` with the new version, and is then
//!    renamed into place; the old one is renamed to `<name>.before-update` and removed at the
//!    next start.

mod appimage;
mod dmg;
mod github;
mod install;
pub mod state;
mod version;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

pub use appimage::{APPIMAGE_MAGIC, ELF_MAGIC, is_appimage, running_appimage};
pub use dmg::{BUNDLE, DITTO, HDIUTIL, MAX_COPIED_BYTES};
pub use github::{
    DEFAULT_API, MAX_PACKAGE_BYTES, RELEASES_PAGE, REPOSITORY_ID, choose_asset, newer_version,
};
pub use install::{
    CHECK_TIME_LIMIT, LEFTOVER_SUFFIX, Location, STAGING_NAME, Target, clean_leftovers, locate,
    old_path, replaced_by,
};
pub use version::Version;

use github::{FetchError, GitHub};
use install::{NoStaging, SwapError};

/// The kind of file a release holds for a system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    /// The program itself (Windows).
    Executable,
    /// An AppImage (Linux).
    AppImage,
    /// A disk image holding `RustMusic.app` (macOS).
    DiskImage,
}

impl Package {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Executable => "exe",
            Self::AppImage => "AppImage",
            Self::DiskImage => "dmg",
        }
    }
}

/// A build that is published as a release file, and so can install new versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    /// The system, as in the file's name.
    pub system: &'static str,
    pub package: Package,
}

impl Build {
    pub const WINDOWS_X64: Self = Self {
        system: "windows-x64",
        package: Package::Executable,
    };
    pub const LINUX_X64: Self = Self {
        system: "linux-x64",
        package: Package::AppImage,
    };
    pub const LINUX_ARM64: Self = Self {
        system: "linux-arm64",
        package: Package::AppImage,
    };
    pub const MACOS_ARM64: Self = Self {
        system: "macos-arm64",
        package: Package::DiskImage,
    };
    pub const MACOS_X64: Self = Self {
        system: "macos-x64",
        package: Package::DiskImage,
    };
    /// The five published builds.
    pub const ALL: [Self; 5] = [
        Self::WINDOWS_X64,
        Self::LINUX_X64,
        Self::LINUX_ARM64,
        Self::MACOS_ARM64,
        Self::MACOS_X64,
    ];

    /// The file's name in a release, `RustMusic-<tag>-<system>.<extension>`.
    pub fn asset_name(&self, tag: &str) -> String {
        format!(
            "RustMusic-{tag}-{}.{}",
            self.system,
            self.package.extension()
        )
    }
}

/// The build of this program, when it is one of the published ones.
pub fn this_build() -> Option<Build> {
    if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
        Some(Build::WINDOWS_X64)
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        Some(Build::LINUX_X64)
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    )) {
        Some(Build::LINUX_ARM64)
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(Build::MACOS_ARM64)
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some(Build::MACOS_X64)
    } else {
        None
    }
}

/// How updates are looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// GitHub's API, normally [`DEFAULT_API`].
    pub api: String,
    /// Whether plain `http://` is allowed (test builds only).
    pub allow_http: bool,
    /// The version compared with the release.
    pub current: Version,
    /// A token sent to GitHub (test builds only).
    pub token: Option<String>,
    pub build: Option<Build>,
}

impl Config {
    /// What every shipped program uses.
    pub fn shipped() -> Self {
        Self {
            api: DEFAULT_API.to_owned(),
            allow_http: false,
            current: Version::running(),
            token: None,
            build: this_build(),
        }
    }

    /// [`Self::shipped`], changed by the test variables in a build with the
    /// `update-test-hooks` feature. Without the feature, no variable is read.
    pub fn from_environment() -> Self {
        #[cfg(feature = "update-test-hooks")]
        {
            hooks::apply(Self::shipped())
        }
        #[cfg(not(feature = "update-test-hooks"))]
        {
            Self::shipped()
        }
    }
}

/// The test variables, read only by builds with the `update-test-hooks` feature (never the
/// published programs).
#[cfg(feature = "update-test-hooks")]
mod hooks {
    use super::{Config, Version};

    /// Replaces `https://api.github.com`; plain `http://` is then allowed.
    pub const API: &str = "RUSTMUSIC_UPDATE_API";
    /// The version the program compares with (what `--version` prints does not change).
    pub const PRETEND_VERSION: &str = "RUSTMUSIC_UPDATE_PRETEND_VERSION";
    /// Sent as `Authorization: Bearer …` (for the checks against the real GitHub on shared
    /// machines, which are often rate-limited).
    pub const TOKEN: &str = "RUSTMUSIC_UPDATE_TOKEN";

    pub fn apply(mut config: Config) -> Config {
        if let Some(api) = std::env::var(API).ok().filter(|api| !api.is_empty()) {
            config.api = api;
            config.allow_http = true;
        }
        if let Some(version) = std::env::var(PRETEND_VERSION)
            .ok()
            .and_then(|text| Version::parse(&text))
        {
            config.current = version;
        }
        if let Some(token) = std::env::var(TOKEN).ok().filter(|token| !token.is_empty()) {
            config.token = Some(token);
        }
        config
    }
}

/// What the update is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Looking,
    Downloading(Version),
    Installing(Version),
}

impl Progress {
    pub fn text(&self) -> String {
        match self {
            Self::Looking => "Looking for a new version…".to_owned(),
            Self::Downloading(version) => format!("Downloading {version}…"),
            Self::Installing(version) => format!("Installing {version}…"),
        }
    }
}

/// How to start the new program after an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartPlan {
    /// The program (inside the bundle on macOS).
    pub program: PathBuf,
    /// The application bundle on macOS, opened with `open`.
    pub bundle: Option<PathBuf>,
}

impl RestartPlan {
    fn of(target: &Target) -> Self {
        match target {
            Target::Executable(program) => Self {
                program: program.clone(),
                bundle: None,
            },
            Target::Bundle { bundle, program } => Self {
                program: program.clone(),
                bundle: Some(bundle.clone()),
            },
        }
    }
}

/// Why a newer version cannot be installed by the player itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotInstall {
    /// The folder of the program may not be written.
    NotWritable,
    /// macOS runs the application from the download folder (App Translocation).
    Translocated,
    /// This build is not one of the published ones.
    OtherBuild,
    /// A Linux program that was not started from its AppImage: there is no file to replace.
    NotAppImage,
    /// The release has no file for this build.
    NoPackage,
    /// Another copy of the player is installing it.
    Busy,
}

/// The end of an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// No newer published release; `latest` is the latest one, if any.
    UpToDate {
        current: Version,
        latest: Option<Version>,
    },
    /// The new version is in place; it is used from the next start.
    Installed {
        version: Version,
        restart: RestartPlan,
    },
    /// A newer version exists but the player cannot install it.
    Available {
        version: Version,
        reason: CannotInstall,
    },
    /// A newer version exists; downloading, checking or installing it failed.
    Failed { version: Version, error: String },
    /// GitHub could not be asked: no connection, a rate limit or a server error.
    CouldNotCheck { error: String },
    /// This program was already replaced by a newer one (an update renamed it while it ran):
    /// nothing was downloaded; the newer program is used from the next start.
    Replaced { restart: RestartPlan },
}

impl Outcome {
    /// The status line of the settings.
    pub fn text(&self) -> String {
        match self {
            Self::UpToDate { current, .. } => format!("RustMusic {current} is up to date."),
            Self::Installed { version, .. } => {
                format!("{version} is installed. Restart RustMusic to use it.")
            }
            Self::Available { version, reason } => match reason {
                CannotInstall::NotWritable => {
                    format!("{version} is available, but RustMusic cannot write to its folder.")
                }
                CannotInstall::Translocated => format!(
                    "{version} is available. Move RustMusic to the Applications folder first, \
                     then check again."
                ),
                CannotInstall::OtherBuild => format!(
                    "{version} is available. This build of RustMusic cannot install it by \
                     itself."
                ),
                CannotInstall::NotAppImage => format!(
                    "{version} is available. This copy of RustMusic does not update itself: it \
                     was not started from its AppImage."
                ),
                CannotInstall::NoPackage => {
                    format!("{version} is available, but not yet for this system. Try again later.")
                }
                CannotInstall::Busy => {
                    format!("{version} is being installed by another copy of RustMusic.")
                }
            },
            Self::Failed { version, .. } => format!("{version} could not be installed."),
            Self::Replaced { .. } => {
                "A newer RustMusic is already installed. Restart RustMusic to use it.".to_owned()
            }
            Self::CouldNotCheck { .. } => {
                "Could not look for a new version. Is this computer online?".to_owned()
            }
        }
    }

    /// The one line `rustmusic --update` prints: the status line, with the reason of a failure.
    pub fn report(&self) -> String {
        match self {
            Self::UpToDate {
                current,
                latest: Some(latest),
            } => format!("RustMusic {current} is up to date (latest release: {latest})."),
            Self::Failed { version, error } => {
                format!("{version} could not be installed: {error}")
            }
            Self::CouldNotCheck { error } => {
                format!("Could not look for a new version: {error}")
            }
            _ => self.text(),
        }
    }

    /// The exit status of `rustmusic --update`: 0 up to date or updated, 2 could not check,
    /// 1 found but not installed.
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::UpToDate { .. } | Self::Installed { .. } | Self::Replaced { .. } => 0,
            Self::CouldNotCheck { .. } => 2,
            Self::Available { .. } | Self::Failed { .. } => 1,
        }
    }

    /// The version found, when newer than this program.
    pub fn new_version(&self) -> Option<Version> {
        match self {
            Self::Installed { version, .. }
            | Self::Available { version, .. }
            | Self::Failed { version, .. } => Some(*version),
            Self::UpToDate { .. } | Self::CouldNotCheck { .. } | Self::Replaced { .. } => None,
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.report())
    }
}

/// Looks for a new version and installs it. `progress` hears what is being done. Blocks until
/// the end (call it from a background thread).
pub fn check_and_install(config: &Config, progress: &dyn Fn(Progress)) -> Outcome {
    progress(Progress::Looking);
    if config.build.map(|build| build.package) == Some(Package::AppImage) {
        match install::running_program()
            .map_err(|error| error.to_string())
            .and_then(|program| appimage::this_appimage(&program))
        {
            Ok(path) => log::info!(
                "updates: this copy runs from the AppImage {}",
                path.display()
            ),
            Err(reason) => {
                log::info!("updates: this copy does not run from an AppImage: {reason}");
            }
        }
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            return Outcome::CouldNotCheck {
                error: format!("cannot start the network runtime: {error}"),
            };
        }
    };
    let github = match GitHub::new(&config.api, config.allow_http, config.token.clone()) {
        Ok(github) => github,
        Err(error) => return Outcome::CouldNotCheck { error },
    };
    let release = match runtime.block_on(github.latest_release()) {
        Ok(Some(release)) => release,
        Ok(None) => {
            return Outcome::UpToDate {
                current: config.current,
                latest: None,
            };
        }
        Err(error) => {
            // Something GitHub sent that cannot be read is as good as no answer.
            return Outcome::CouldNotCheck {
                error: error.to_string(),
            };
        }
    };
    let Some(version) = newer_version(&release, config.current) else {
        return Outcome::UpToDate {
            current: config.current,
            latest: Version::parse(&release.tag_name),
        };
    };
    let available = |reason| Outcome::Available { version, reason };
    let failed = |error: String| Outcome::Failed { version, error };
    let program = match install::running_program() {
        Ok(program) => program,
        Err(error) => return failed(format!("the running program cannot be found: {error}")),
    };
    // On Linux, the file to replace is the AppImage the program was started from, if any.
    let appimage = (config.build.map(|build| build.package) == Some(Package::AppImage))
        .then(|| appimage::this_appimage(&program));
    // A copy whose program an update already renamed (this copy earlier, or another one) sees
    // its own path as the leftover: it never updates that, it points at what replaced it.
    let replacement =
        replaced_by(&program, cfg!(target_os = "macos")).or_else(|| match &appimage {
            Some(Ok(path)) => replaced_by(path, false).or_else(|| {
                appimage::replaced_since_start(path).then(|| Target::Executable(path.clone()))
            }),
            _ => None,
        });
    if let Some(replacement) = replacement {
        return if replacement.item().exists() {
            Outcome::Replaced {
                restart: RestartPlan::of(&replacement),
            }
        } else {
            failed(format!(
                "this program was replaced by an update, but nothing is at {} any more",
                replacement.item().display()
            ))
        };
    }
    let Some(build) = config.build else {
        return available(CannotInstall::OtherBuild);
    };
    let Some(asset) = choose_asset(&release, &build) else {
        return available(CannotInstall::NoPackage);
    };

    let target = match appimage {
        Some(Ok(path)) => Target::Executable(path),
        Some(Err(_)) => return available(CannotInstall::NotAppImage),
        None => match locate(&program, cfg!(target_os = "macos")) {
            Location::Found(target) => target,
            Location::Translocated => return available(CannotInstall::Translocated),
        },
    };
    let Some(folder) = target.item().parent() else {
        return failed(format!("{} has no folder", target.item().display()));
    };
    // The leftover of an earlier update goes first: when it cannot be removed (on Windows, an
    // older copy still runs from it), nothing is downloaded for nothing.
    match install::remove_leftover(target.item()) {
        Ok(()) => {}
        Err(SwapError::NotWritable) => return available(CannotInstall::NotWritable),
        Err(SwapError::Failed(error)) => return failed(error),
    }
    let staging = match install::prepare_staging(folder, SystemTime::now()) {
        Ok(staging) => staging,
        Err(NoStaging::Busy) => return available(CannotInstall::Busy),
        Err(NoStaging::NotWritable) => return available(CannotInstall::NotWritable),
        Err(NoStaging::Failed(error)) => {
            return failed(format!("cannot make a folder next to the program: {error}"));
        }
    };

    // There is no other list of sums: without GitHub's digest, the file cannot be checked.
    let expected = match github::digest_sha256(asset) {
        Ok(expected) => expected,
        Err(error) => return failed(error),
    };
    progress(Progress::Downloading(version));
    // The name was built from the release's tag, which is a plain version: a safe file name.
    let download = staging.path().join(&asset.name);
    let actual = match runtime.block_on(github.download_package(asset, &download)) {
        Ok(actual) => actual,
        Err(error) => return failed(fetch_failure(&asset.name, &error)),
    };
    if actual != expected {
        return failed(format!(
            "the SHA-256 of {} is {}, but GitHub's digest says {}",
            asset.name,
            github::to_hex(&actual),
            github::to_hex(&expected)
        ));
    }
    drop(github);
    drop(runtime);

    progress(Progress::Installing(version));
    let (new_item, new_program) = match build.package {
        Package::Executable | Package::AppImage => (download.clone(), download.clone()),
        Package::DiskImage => match copy_from_disk_image(&download, staging.path(), &target) {
            Ok(copied) => copied,
            Err(error) => return failed(error),
        },
    };
    if let Err(error) = install::make_executable(&new_program) {
        return failed(format!(
            "the new program cannot be made executable: {error}"
        ));
    }
    if let Err(error) = install::check_program(
        &new_program,
        version,
        CHECK_TIME_LIMIT,
        build.package == Package::AppImage,
    ) {
        return failed(error);
    }
    match install::swap(target.item(), &new_item) {
        Ok(()) => {
            // Windows keeps what it read from the old program (its icon); the new one is there.
            #[cfg(windows)]
            crate::windows_shell::notify_changed(target.item());
        }
        Err(SwapError::NotWritable) => return available(CannotInstall::NotWritable),
        Err(SwapError::Failed(error)) => return failed(error),
    }
    drop(staging);
    log::info!(
        "RustMusic {version} installed in place of {}",
        target.item().display()
    );
    Outcome::Installed {
        version,
        restart: RestartPlan::of(&target),
    }
}

/// Copies the new version out of the downloaded disk image into `staging/new`: the whole
/// bundle when a bundle is replaced, or only its program when the running program is not in
/// a bundle. Returns the new item and the new program.
fn copy_from_disk_image(
    image: &Path,
    staging: &Path,
    target: &Target,
) -> Result<(PathBuf, PathBuf), String> {
    let new = staging.join("new");
    std::fs::create_dir(&new).map_err(|error| format!("cannot make a staging folder: {error}"))?;
    let in_bundle = Path::new(BUNDLE)
        .join("Contents")
        .join("MacOS")
        .join("rustmusic");
    let (wanted, item, program) = match target {
        Target::Bundle { .. } => {
            let bundle = new.join(BUNDLE);
            let program = bundle.join("Contents").join("MacOS").join("rustmusic");
            (PathBuf::from(BUNDLE), bundle, program)
        }
        Target::Executable(current) => {
            let name = current.file_name().unwrap_or_else(|| "rustmusic".as_ref());
            let program = new.join(name);
            (in_bundle, program.clone(), program)
        }
    };
    dmg::copy_out(image, &staging.join("mount"), &wanted, &item)?;
    if !program.is_file() {
        return Err(format!(
            "the disk image does not hold {}",
            Path::new(BUNDLE).join("Contents/MacOS/rustmusic").display()
        ));
    }
    Ok((item, program))
}

/// A download that failed, for the report.
fn fetch_failure(what: &str, error: &FetchError) -> String {
    format!("{what} could not be downloaded: {error}")
}

/// `rustmusic --update`: looks for a new version now, installs it, prints one line and returns
/// the exit status (see [`Outcome::exit_code`]).
pub fn run_command_line() -> ExitCode {
    let config = Config::from_environment();
    let outcome = check_and_install(&config, &|_| {});
    println!("rustmusic: {}", outcome.report());
    ExitCode::from(outcome.exit_code())
}

/// The line of the self-test about updates (no network is used).
pub fn self_test_line() -> String {
    match this_build() {
        Some(build) if build.package == Package::AppImage => {
            match install::running_program()
                .map_err(|error| error.to_string())
                .and_then(|program| appimage::this_appimage(&program))
            {
                Ok(path) => format!(
                    "updates: this AppImage can update itself (from the {} file): {}",
                    build.asset_name("<version>"),
                    path.display()
                ),
                Err(reason) => format!(
                    "updates: this copy only reports new versions; it does not run from an \
                     AppImage ({reason})"
                ),
            }
        }
        Some(build) => format!(
            "updates: this build can update itself (from the {} file)",
            build.asset_name("<version>")
        ),
        None => format!(
            "updates: this build ({}-{}) only reports new versions; it has no release file",
            std::env::consts::ARCH,
            std::env::consts::OS
        ),
    }
}

/// At a normal start: removes, without a word, what earlier updates left next to the running
/// program (its `.before-update` copy and an abandoned staging folder), on a background thread. The old
/// program may still be closing (Windows does not remove a running program), so removing it
/// is tried a few times.
pub fn clean_leftovers_in_background() {
    let spawned = std::thread::Builder::new()
        .name("rustmusic-update-cleanup".to_owned())
        .spawn(|| {
            let Ok(program) = install::running_program() else {
                return;
            };
            // The AppImage this program was started from is what an update replaces on Linux.
            let target = match appimage::this_appimage(&program) {
                Ok(path) if cfg!(target_os = "linux") => {
                    appimage::remember_at_start(&path);
                    Target::Executable(path)
                }
                _ => match locate(&program, cfg!(target_os = "macos")) {
                    Location::Found(target) => target,
                    Location::Translocated => return,
                },
            };
            // An update replaced the program when its leftover is there: on Windows the shell is
            // told to read the new program again (its icon), and a stale cached name is dropped.
            let updated = old_path(target.item()).exists();
            #[cfg(windows)]
            crate::windows_shell::refresh_after_update(&program, updated);
            #[cfg(not(windows))]
            let _ = updated;
            for _ in 0..10 {
                clean_leftovers(target.item(), SystemTime::now());
                if !old_path(target.item()).exists() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the cleanup of earlier updates: {error}");
    }
}

/// Starts the new program after the window has closed: the program itself, or the bundle with
/// `open -n` on macOS. It runs on its own; this program is about to exit.
pub fn restart(plan: &RestartPlan) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut command = match &plan.bundle {
        Some(bundle) if cfg!(target_os = "macos") => {
            let mut command = Command::new("/usr/bin/open");
            command.arg("-n").arg(bundle);
            command
        }
        _ => Command::new(&plan.program),
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // Its own process group: not stopped with the terminal this one may have been run from.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`.
        const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
        command.creation_flags(DETACHED);
    }
    command.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_follow_the_release_workflow() {
        let names: Vec<String> = Build::ALL
            .iter()
            .map(|build| build.asset_name("5.5.0"))
            .collect();
        assert_eq!(
            names,
            [
                "RustMusic-5.5.0-windows-x64.exe",
                "RustMusic-5.5.0-linux-x64.AppImage",
                "RustMusic-5.5.0-linux-arm64.AppImage",
                "RustMusic-5.5.0-macos-arm64.dmg",
                "RustMusic-5.5.0-macos-x64.dmg",
            ]
        );
    }

    #[test]
    fn a_copy_that_is_not_its_appimage_says_so() {
        let outcome = Outcome::Available {
            version: Version::new(5, 5, 0),
            reason: CannotInstall::NotAppImage,
        };
        assert_eq!(
            outcome.text(),
            "5.5.0 is available. This copy of RustMusic does not update itself: it was not \
             started from its AppImage."
        );
        assert_eq!(outcome.exit_code(), 1);
        let none = Outcome::Available {
            version: Version::new(5, 5, 0),
            reason: CannotInstall::NoPackage,
        };
        assert_eq!(
            none.text(),
            "5.5.0 is available, but not yet for this system. Try again later."
        );
    }

    #[test]
    fn outcomes_give_their_line_and_exit_status() {
        let v = Version::new(5, 4, 0);
        let up = Outcome::UpToDate {
            current: Version::new(5, 3, 0),
            latest: Some(Version::new(5, 2, 0)),
        };
        assert_eq!(up.text(), "RustMusic 5.3.0 is up to date.");
        assert_eq!(
            up.report(),
            "RustMusic 5.3.0 is up to date (latest release: 5.2.0)."
        );
        assert_eq!(up.exit_code(), 0);
        let installed = Outcome::Installed {
            version: v,
            restart: RestartPlan {
                program: PathBuf::from("/a/rustmusic"),
                bundle: None,
            },
        };
        assert_eq!(
            installed.text(),
            "5.4.0 is installed. Restart RustMusic to use it."
        );
        assert_eq!(installed.exit_code(), 0);
        let offline = Outcome::CouldNotCheck {
            error: "no route".to_owned(),
        };
        assert_eq!(
            offline.text(),
            "Could not look for a new version. Is this computer online?"
        );
        assert!(offline.report().contains("no route"));
        assert_eq!(offline.exit_code(), 2);
        let cannot = Outcome::Available {
            version: v,
            reason: CannotInstall::NotWritable,
        };
        assert_eq!(
            cannot.text(),
            "5.4.0 is available, but RustMusic cannot write to its folder."
        );
        assert_eq!(cannot.exit_code(), 1);
        let failed = Outcome::Failed {
            version: v,
            error: "bad sum".to_owned(),
        };
        assert_eq!(failed.exit_code(), 1);
        assert!(failed.report().contains("bad sum"));
        assert_eq!(failed.new_version(), Some(v));
        assert_eq!(up.new_version(), None);
    }

    #[test]
    fn the_shipped_configuration_talks_to_github_over_https() {
        let config = Config::shipped();
        assert_eq!(config.api, "https://api.github.com");
        assert!(!config.allow_http);
        assert_eq!(config.token, None);
        assert_eq!(config.current, Version::running());
        assert_eq!(config.build, this_build());
        assert_eq!(REPOSITORY_ID, 1_484_461_827);
    }

    #[test]
    fn the_self_test_says_whether_this_build_updates_itself() {
        let line = self_test_line();
        match this_build() {
            // The tests do not run from an AppImage.
            Some(build) if build.package == Package::AppImage => {
                assert!(line.contains("does not run from an AppImage"), "{line}");
            }
            Some(build) => assert!(line.contains(&build.asset_name("<version>")), "{line}"),
            None => assert!(line.contains("only reports"), "{line}"),
        }
    }

    #[test]
    fn a_replaced_program_points_at_its_replacement() {
        let replaced = Outcome::Replaced {
            restart: RestartPlan {
                program: PathBuf::from("/a/rustmusic"),
                bundle: None,
            },
        };
        assert_eq!(
            replaced.text(),
            "A newer RustMusic is already installed. Restart RustMusic to use it."
        );
        assert_eq!(replaced.report(), replaced.text());
        assert_eq!(replaced.exit_code(), 0);
        assert_eq!(replaced.new_version(), None);
        assert_eq!(LEFTOVER_SUFFIX, ".before-update");
    }

    #[test]
    fn the_up_to_date_report_wraps_the_latest_version() {
        let up = Outcome::UpToDate {
            current: Version::new(5, 3, 0),
            latest: None,
        };
        assert_eq!(up.report(), "RustMusic 5.3.0 is up to date.");
    }
}
