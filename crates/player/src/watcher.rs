//! The automatic scan: the music folder is watched, and once its changes have gone quiet for a
//! few seconds (or at the latest after half a minute of continuous changes) a scan is asked
//! for. Where the folder cannot be watched (a network share, the system's limit of watched
//! folders, an error of the watcher), a scan is asked for every ten minutes instead.
//!
//! The watcher only asks: the window decides when to scan (one at a time, see
//! [`crate::app::PlayerApp`]).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use notify::event::{MetadataKind, ModifyKind};
use notify::{Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

use crate::audio::Repaint;

/// When the scans are asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanTiming {
    /// How long the folder must stay quiet after a change.
    pub quiet: Duration,
    /// Longest wait after the first of a series of changes that does not stop.
    pub longest_wait: Duration,
    /// How often the folder is scanned when it cannot be watched.
    pub fallback_every: Duration,
    /// Tests: act as if watching had failed for this reason.
    pub simulate_problem: Option<WatchProblem>,
}

impl Default for ScanTiming {
    fn default() -> Self {
        Self {
            quiet: Duration::from_secs(3),
            longest_wait: Duration::from_secs(30),
            fallback_every: Duration::from_secs(10 * 60),
            simulate_problem: None,
        }
    }
}

/// Why the folder is scanned on a timer instead of being watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchProblem {
    /// The folder is on a network share, whose changes are often not reported.
    NetworkShare,
    /// The system's limit of watched folders is reached.
    TooManyFolders,
    /// The watcher could not be started or reported an error.
    Failed,
}

impl fmt::Display for WatchProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NetworkShare => "The folder is on a network share",
            Self::TooManyFolders => "The system's limit of watched folders is reached",
            Self::Failed => "The system cannot watch this folder",
        })
    }
}

impl WatchProblem {
    /// One plain line for the settings page.
    pub fn explanation(&self, every: Duration) -> String {
        let minutes = (every.as_secs() / 60).max(1);
        let every = if minutes == 1 {
            "every minute".to_owned()
        } else {
            format!("every {minutes} minutes")
        };
        format!("{self}, so changes are looked for {every} instead.")
    }
}

/// Groups changes: a scan is due once they stop for `quiet`, or `longest` after the first.
#[derive(Debug, Clone)]
pub struct Debounce {
    quiet: Duration,
    longest: Duration,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Debounce {
    pub fn new(quiet: Duration, longest: Duration) -> Self {
        Self {
            quiet,
            longest,
            first: None,
            last: None,
        }
    }

    /// Notes a change at `now`.
    pub fn change(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    /// When the next scan is due, if changes are waiting.
    pub fn deadline(&self) -> Option<Instant> {
        let (first, last) = (self.first?, self.last?);
        Some((last + self.quiet).min(first + self.longest))
    }

    /// Whether a scan is due at `now`; when it is, the waiting changes are forgotten.
    pub fn take_due(&mut self, now: Instant) -> bool {
        if self.deadline().is_some_and(|deadline| now >= deadline) {
            self.first = None;
            self.last = None;
            true
        } else {
            false
        }
    }
}

/// Whether an event is a change of the folder's contents (not a file being read).
pub fn is_change(event: &Event) -> bool {
    if event.need_rescan() {
        return true;
    }
    !matches!(
        event.kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))
    )
}

/// What the window and the watching thread share.
struct Shared {
    requested: AtomicBool,
    stop: AtomicBool,
    problem: Mutex<Option<WatchProblem>>,
}

/// Watches a folder on its own thread and asks for scans. Dropping it stops it.
pub struct FolderWatcher {
    shared: Arc<Shared>,
    /// Kept alive while watching; `None` when the folder is scanned on a timer.
    _watcher: Option<RecommendedWatcher>,
}

impl FolderWatcher {
    /// Starts watching `folder` (with its sub-folders). When it cannot be watched, scans are
    /// asked for every `timing.fallback_every`, and [`Self::problem`] says why.
    pub fn start(folder: &Path, timing: &ScanTiming, repaint: Repaint) -> Self {
        let shared = Arc::new(Shared {
            requested: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            problem: Mutex::new(None),
        });
        let (sender, events) = mpsc::channel();
        let mut problem = timing.simulate_problem.clone();
        if problem.is_none() && is_network_folder(folder) {
            problem = Some(WatchProblem::NetworkShare);
        }
        let watcher = if problem.is_some() {
            None
        } else {
            match watch(folder, sender) {
                Ok(watcher) => Some(watcher),
                Err(error) => {
                    problem = Some(problem_of(&error));
                    log::warn!(
                        "cannot watch {}: {error}; it is scanned every {} s instead",
                        folder.display(),
                        timing.fallback_every.as_secs()
                    );
                    None
                }
            }
        };
        if let Some(problem) = &problem {
            log::info!("{}", problem.explanation(timing.fallback_every));
        }
        *shared
            .problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = problem;

        let thread_shared = Arc::clone(&shared);
        let timing = timing.clone();
        let spawned = std::thread::Builder::new()
            .name("rustmusic-watch".to_owned())
            .spawn(move || run(&events, &thread_shared, &timing, &repaint));
        if let Err(error) = spawned {
            log::error!("cannot start watching the folder: {error}");
        }
        Self {
            shared,
            _watcher: watcher,
        }
    }

    /// Whether a scan was asked for since the last call.
    pub fn take_request(&self) -> bool {
        self.shared.requested.swap(false, Ordering::Relaxed)
    }

    /// Why the folder is scanned on a timer, if it is.
    pub fn problem(&self) -> Option<WatchProblem> {
        self.shared
            .problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Drop for FolderWatcher {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

fn watch(
    folder: &Path,
    sender: mpsc::Sender<notify::Result<Event>>,
) -> notify::Result<RecommendedWatcher> {
    // Only changes: reading a file (as the scan and playback do) must not count as one.
    let config = Config::default().with_event_kinds(EventKindMask::CORE);
    let mut watcher = RecommendedWatcher::new(sender, config)?;
    watcher.watch(folder, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn problem_of(error: &notify::Error) -> WatchProblem {
    match error.kind {
        notify::ErrorKind::MaxFilesWatch => WatchProblem::TooManyFolders,
        _ => WatchProblem::Failed,
    }
}

/// How long the thread sleeps at most between two looks at the stop flag.
const TICK: Duration = Duration::from_millis(500);

fn run(
    events: &Receiver<notify::Result<Event>>,
    shared: &Shared,
    timing: &ScanTiming,
    repaint: &Repaint,
) {
    let mut debounce = Debounce::new(timing.quiet, timing.longest_wait);
    let mut fallback = shared
        .problem
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some();
    let mut next_timed_scan = Instant::now() + timing.fallback_every;
    let request = || {
        shared.requested.store(true, Ordering::Relaxed);
        repaint();
    };
    while !shared.stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        let mut wait = TICK;
        if let Some(deadline) = debounce.deadline() {
            wait = wait.min(deadline.saturating_duration_since(now));
        }
        if fallback {
            wait = wait.min(next_timed_scan.saturating_duration_since(now));
        }
        match events.recv_timeout(wait) {
            Ok(Ok(event)) => {
                if is_change(&event) {
                    debounce.change(Instant::now());
                }
            }
            Ok(Err(error)) => {
                log::warn!("watching the music folder failed: {error}");
                if !fallback {
                    let problem = problem_of(&error);
                    log::info!("{}", problem.explanation(timing.fallback_every));
                    *shared
                        .problem
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = Some(problem);
                    fallback = true;
                    next_timed_scan = Instant::now() + timing.fallback_every;
                    // What changed before the error may not have been reported.
                    debounce.change(Instant::now());
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // No watcher (scans on a timer) or the watcher is gone: only the timer is left.
            Err(RecvTimeoutError::Disconnected) => {
                if !fallback {
                    return;
                }
                std::thread::sleep(wait);
            }
        }
        let now = Instant::now();
        if debounce.take_due(now) {
            request();
        }
        if fallback && now >= next_timed_scan {
            next_timed_scan = now + timing.fallback_every;
            request();
        }
    }
}

/// Whether `folder` is on a network file system, whose changes are often not reported.
pub fn is_network_folder(folder: &Path) -> bool {
    let folder = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    network_folder(&folder)
}

#[cfg(target_os = "linux")]
fn network_folder(folder: &Path) -> bool {
    std::fs::read_to_string("/proc/self/mounts")
        .map(|mounts| mount_type(&mounts, folder).is_some_and(|kind| is_network_type(&kind)))
        .unwrap_or(false)
}

#[cfg(windows)]
fn network_folder(folder: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::{Component, Prefix};
    let root: Option<PathBuf> = match folder.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::UNC(..) | Prefix::VerbatimUNC(..) => return true,
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                Some(PathBuf::from(format!("{}:\\", char::from(letter))))
            }
            _ => None,
        },
        _ => None,
    };
    let Some(root) = root else {
        return false;
    };
    let wide: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 string that lives for the call.
    let kind = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide.as_ptr()) };
    // DRIVE_REMOTE: a network drive.
    kind == 4
}

#[cfg(target_os = "macos")]
fn network_folder(folder: &Path) -> bool {
    use std::ffi::{CStr, CString};
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(path) = CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: `path` is NUL-terminated and `stats` is a writable `statfs`.
    let result = unsafe { libc::statfs(path.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return false;
    }
    // SAFETY: `statfs` succeeded, so it filled the structure.
    let stats = unsafe { stats.assume_init() };
    // SAFETY: the type name is a NUL-terminated string inside the structure.
    let kind = unsafe { CStr::from_ptr(stats.f_fstypename.as_ptr()) };
    is_network_type(&kind.to_string_lossy())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn network_folder(_folder: &Path) -> bool {
    false
}

/// File system types whose changes are not (or not reliably) reported to a watcher.
pub fn is_network_type(kind: &str) -> bool {
    let kind = kind.to_ascii_lowercase();
    matches!(
        kind.as_str(),
        "nfs"
            | "nfs4"
            | "cifs"
            | "smb"
            | "smb2"
            | "smb3"
            | "smbfs"
            | "afpfs"
            | "webdav"
            | "davfs"
            | "9p"
            | "afs"
            | "ceph"
            | "glusterfs"
            | "fuse.sshfs"
            | "fuse.rclone"
            | "fuse.gvfsd-fuse"
    )
}

/// The file system type of the mount that holds `folder`, from the text of `/proc/mounts`.
pub fn mount_type(mounts: &str, folder: &Path) -> Option<String> {
    mounts
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let _device = fields.next()?;
            let point = PathBuf::from(unescape_mount(fields.next()?));
            let kind = fields.next()?;
            folder
                .starts_with(&point)
                .then(|| (point.components().count(), kind.to_owned()))
        })
        // The deepest mount point that holds the folder; the last one wins among equals.
        .fold(
            None,
            |best: Option<(usize, String)>, (depth, kind)| match best {
                Some((best_depth, _)) if best_depth > depth => best,
                _ => Some((depth, kind)),
            },
        )
        .map(|(_, kind)| kind)
}

/// Undoes the octal escapes of `/proc/mounts` (`\040` for a space, and so on).
fn unescape_mount(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let digits = bytes.get(index + 1..index + 4);
        if byte == b'\\'
            && let Some(digits) = digits
            && digits.iter().all(|digit| (b'0'..=b'7').contains(digit))
            && let Ok(text) = std::str::from_utf8(digits)
            && let Ok(value) = u8::from_str_radix(text, 8)
        {
            out.push(value);
            index += 4;
        } else {
            out.push(byte);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn changes_are_grouped_until_they_go_quiet() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut debounce = Debounce::new(Duration::from_secs(3), Duration::from_secs(30));
        assert!(!debounce.take_due(at(0)));
        assert_eq!(debounce.deadline(), None);
        // An album copied file after file, for two seconds.
        for ms in (0..2000).step_by(100) {
            debounce.change(at(ms));
            assert!(!debounce.take_due(at(ms)));
        }
        assert_eq!(debounce.deadline(), Some(at(1900 + 3000)));
        assert!(!debounce.take_due(at(4800)));
        assert!(debounce.take_due(at(4900)), "quiet for three seconds");
        assert!(!debounce.take_due(at(10_000)), "once");
        assert_eq!(debounce.deadline(), None);
    }

    #[test]
    fn continuous_changes_are_scanned_every_half_minute() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut debounce = Debounce::new(Duration::from_secs(3), Duration::from_secs(30));
        let mut scans = Vec::new();
        // A change every second for 70 seconds.
        for s in 0..70 {
            debounce.change(at(s));
            if debounce.take_due(at(s)) {
                scans.push(s);
            }
        }
        assert_eq!(scans, [30, 61], "at the latest 30 s after the first change");
        assert!(debounce.take_due(at(72)), "and once more when they stop");
    }

    #[test]
    fn reading_a_file_is_not_a_change() {
        use notify::event::{AccessKind, CreateKind, DataChange, RemoveKind};
        assert!(is_change(&Event::new(EventKind::Create(CreateKind::File))));
        assert!(is_change(&Event::new(EventKind::Remove(RemoveKind::Any))));
        assert!(is_change(&Event::new(EventKind::Modify(ModifyKind::Data(
            DataChange::Content
        )))));
        assert!(is_change(&Event::new(EventKind::Modify(
            ModifyKind::Metadata(MetadataKind::WriteTime)
        ))));
        assert!(!is_change(&Event::new(EventKind::Access(AccessKind::Read))));
        assert!(!is_change(&Event::new(EventKind::Modify(
            ModifyKind::Metadata(MetadataKind::AccessTime)
        ))));
        assert!(is_change(
            &Event::new(EventKind::Access(AccessKind::Read)).set_flag(notify::event::Flag::Rescan)
        ));
    }

    fn quick_timing() -> ScanTiming {
        ScanTiming {
            quiet: Duration::from_millis(400),
            longest_wait: Duration::from_secs(5),
            fallback_every: Duration::from_millis(300),
            simulate_problem: None,
        }
    }

    /// A watcher and a counter of the repaints it asked for.
    fn watcher(folder: &Path, timing: &ScanTiming) -> (FolderWatcher, Arc<AtomicUsize>) {
        let repaints = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&repaints);
        let repaint: Repaint = Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        (FolderWatcher::start(folder, timing, repaint), repaints)
    }

    /// Waits (generously, for slow machines) until the watcher asks for a scan.
    fn wait_for_request(watcher: &FolderWatcher, what: &str) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !watcher.take_request() {
            assert!(Instant::now() < deadline, "no scan asked for after {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Lets the watcher settle and forgets what it asked for so far.
    fn settle(watcher: &FolderWatcher, timing: &ScanTiming) {
        std::thread::sleep(timing.quiet * 3);
        watcher.take_request();
    }

    #[test]
    fn files_created_changed_and_deleted_lead_to_a_scan() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dunce::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(folder.join("Album")).unwrap();
        let timing = ScanTiming {
            fallback_every: Duration::from_secs(3600),
            ..quick_timing()
        };
        let (watcher, repaints) = watcher(&folder, &timing);
        assert_eq!(watcher.problem(), None, "a local folder is watched");
        settle(&watcher, &timing);

        let song = folder.join("Album").join("song.mp3");
        std::fs::write(&song, b"first").unwrap();
        wait_for_request(&watcher, "a new file in a sub-folder");
        settle(&watcher, &timing);

        std::fs::write(&song, b"changed contents").unwrap();
        wait_for_request(&watcher, "a changed file");
        settle(&watcher, &timing);

        std::fs::remove_file(&song).unwrap();
        wait_for_request(&watcher, "a deleted file");
        assert!(repaints.load(Ordering::Relaxed) >= 3, "the window is woken");

        // Reading files is not a change.
        settle(&watcher, &timing);
        let other = folder.join("other.flac");
        std::fs::write(&other, b"x").unwrap();
        wait_for_request(&watcher, "another new file");
        settle(&watcher, &timing);
        for _ in 0..5 {
            std::fs::read(&other).unwrap();
        }
        std::thread::sleep(timing.quiet * 3);
        assert!(!watcher.take_request(), "reading asked for a scan");
    }

    #[test]
    fn copying_an_album_asks_for_one_or_two_scans() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dunce::canonicalize(dir.path()).unwrap();
        let timing = ScanTiming {
            quiet: Duration::from_secs(1),
            longest_wait: Duration::from_secs(30),
            fallback_every: Duration::from_secs(3600),
            simulate_problem: None,
        };
        let (watcher, _) = watcher(&folder, &timing);
        settle(&watcher, &timing);
        let album = folder.join("Copied Album");
        std::fs::create_dir(&album).unwrap();
        for number in 1..=40 {
            std::fs::write(album.join(format!("{number:02}.flac")), vec![0u8; 4096]).unwrap();
        }
        wait_for_request(&watcher, "copying an album");
        let mut scans = 1;
        let until = Instant::now() + timing.quiet * 4;
        while Instant::now() < until {
            if watcher.take_request() {
                scans += 1;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(scans <= 2, "{scans} scans for one album");
    }

    #[test]
    fn a_folder_that_cannot_be_watched_is_scanned_on_a_timer() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("not there");
        let timing = quick_timing();
        let (watcher, _) = watcher(&missing, &timing);
        assert_eq!(watcher.problem(), Some(WatchProblem::Failed));
        wait_for_request(&watcher, "the first period");
        wait_for_request(&watcher, "the second period");

        let simulated = ScanTiming {
            simulate_problem: Some(WatchProblem::NetworkShare),
            ..quick_timing()
        };
        let (watcher, _) = self::watcher(dir.path(), &simulated);
        assert_eq!(watcher.problem(), Some(WatchProblem::NetworkShare));
        wait_for_request(&watcher, "a period on a network share");
        drop(watcher);
    }

    #[test]
    fn the_explanation_is_one_plain_line() {
        let ten = Duration::from_secs(600);
        assert_eq!(
            WatchProblem::NetworkShare.explanation(ten),
            "The folder is on a network share, so changes are looked for every 10 minutes instead."
        );
        assert_eq!(
            WatchProblem::TooManyFolders.explanation(Duration::from_secs(60)),
            "The system's limit of watched folders is reached, so changes are looked for every \
             minute instead."
        );
        assert!(!WatchProblem::Failed.explanation(ten).contains('\n'));
    }

    #[test]
    fn network_file_systems_are_recognised() {
        let mounts = "\
/dev/sda1 / ext4 rw,relatime 0 0
server:/export /mnt/nas nfs4 rw 0 0
//box/music /media/My\\040Music cifs rw 0 0
/dev/sdb1 /mnt/nas/local ext4 rw 0 0
";
        let kind = |path: &str| mount_type(mounts, Path::new(path));
        assert_eq!(kind("/home/me/Music").as_deref(), Some("ext4"));
        assert_eq!(kind("/mnt/nas/Albums").as_deref(), Some("nfs4"));
        assert_eq!(kind("/media/My Music/Jazz").as_deref(), Some("cifs"));
        assert_eq!(kind("/mnt/nas/local/x").as_deref(), Some("ext4"), "deepest");
        assert!(is_network_type("nfs4"));
        assert!(is_network_type("CIFS"));
        assert!(is_network_type("fuse.sshfs"));
        assert!(!is_network_type("ext4"));
        assert!(!is_network_type("apfs"));
        assert!(!is_network_folder(&std::env::temp_dir()), "a local folder");
    }
}
