//! Windows only: after an update has replaced the player's program in place, tells the shell to
//! read again what it remembered about that path. Everything here is best effort and silent.
//!
//! * The picture: the shell keeps icons in a cache. `SHChangeNotify` with `SHCNE_UPDATEITEM` and
//!   the program's path is the documented way to say that an existing item changed, so that
//!   what was read from it is read again.
//! * The name of a running, unpinned program: Explorer keeps it per path in the per-user
//!   `MuiCache` key (`<path>.FriendlyAppName`, taken from the file's `FileDescription`, next to
//!   `<path>.ApplicationCompany`), writes it only when no entry exists, and is reported to skip
//!   the update while `.ApplicationCompany` is there. When the cached name differs from the
//!   program's, both values of this one path are removed, so that Explorer writes them again.
//!   Nothing is ever written, and nothing else is touched.
//!
//! The name of a pinned taskbar item is the pinned shortcut's own name, which Windows chose when
//! it was pinned; it is not changed here (only unpinning and pinning again renames it).

use std::path::Path;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows_sys::Win32::UI::Shell::{
    SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_PATHW, SHChangeNotify,
};

/// The per-user cache of program names, under `HKEY_CURRENT_USER`.
pub const MUI_CACHE: &str =
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

/// The player's `FileDescription`, as `build.rs` writes it into the program (the Windows release
/// job checks that the built program says exactly this).
pub const FILE_DESCRIPTION: &str = "RustMusic";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Tells the shell that the item at `path` changed (so that its icon is read again). It does
/// not wait for the shell.
pub fn notify_changed(path: &Path) {
    let path = wide(&path.to_string_lossy());
    // SAFETY: `path` is a NUL-terminated UTF-16 path that outlives the call (SHCNF_PATHW);
    // the second item is unused and null, as the documentation asks for SHCNE_UPDATEITEM.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM as i32,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            path.as_ptr().cast(),
            std::ptr::null(),
        );
    }
    log::debug!("told the shell that {} changed", path_text(&path));
}

fn path_text(wide: &[u16]) -> String {
    String::from_utf16_lossy(wide.strip_suffix(&[0]).unwrap_or(wide))
}

/// What was done about the cached name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CachedName {
    /// No key, or no cached name for this path: nothing to do.
    Absent,
    /// The cached name is the program's: kept.
    Kept,
    /// The cached name was different: the two values of this path were removed.
    Removed,
    /// Something failed (only logged by the caller).
    Failed(String),
}

/// An open registry key, closed when dropped.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `RegOpenKeyExW` and is closed once.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

/// When the name cached under `HKEY_CURRENT_USER\<key_path>` for `program` differs from
/// `description`, removes `<program>.FriendlyAppName` and `<program>.ApplicationCompany` from
/// that key; nothing else is read, removed or written.
pub fn refresh_cached_name(key_path: &str, program: &Path, description: &str) -> CachedName {
    let key_name = wide(key_path);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: `key_name` is NUL-terminated and outlives the call; `key` receives the handle.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            key_name.as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &raw mut key,
        )
    };
    if opened != ERROR_SUCCESS {
        return CachedName::Absent;
    }
    let key = Key(key);
    let program = program.to_string_lossy();
    let name_value = wide(&format!("{program}.FriendlyAppName"));
    let Some(cached) = read_string(&key, &name_value) else {
        return CachedName::Absent;
    };
    if cached == description {
        return CachedName::Kept;
    }
    let company_value = wide(&format!("{program}.ApplicationCompany"));
    for value in [&name_value, &company_value] {
        // SAFETY: the key is open; `value` is NUL-terminated and outlives the call.
        let deleted = unsafe { RegDeleteValueW(key.0, value.as_ptr()) };
        // A missing `.ApplicationCompany` (error 2) is fine.
        if deleted != ERROR_SUCCESS && deleted != 2 {
            return CachedName::Failed(format!(
                "cannot remove {}: error {deleted}",
                path_text(value)
            ));
        }
    }
    CachedName::Removed
}

/// The text value `name` of `key`, if it exists and is a string.
fn read_string(key: &Key, name: &[u16]) -> Option<String> {
    let mut kind: u32 = 0;
    let mut size: u32 = 0;
    // SAFETY: the key is open; `name` is NUL-terminated; no buffer is given, so only the type
    // and size are written.
    let asked = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null(),
            &raw mut kind,
            std::ptr::null_mut(),
            &raw mut size,
        )
    };
    if asked != ERROR_SUCCESS || kind != REG_SZ || size > 64 * 1024 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut bytes = size;
    // SAFETY: `buffer` holds `size` bytes; `bytes` says so and receives what was written.
    let read = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null(),
            &raw mut kind,
            buffer.as_mut_ptr().cast(),
            &raw mut bytes,
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    buffer.truncate((bytes as usize) / 2);
    while buffer.last() == Some(&0) {
        buffer.pop();
    }
    Some(String::from_utf16_lossy(&buffer))
}

/// At a normal start: refreshes the cached name of the running program, and when an update has
/// just replaced it (`updated`), tells the shell that it changed. Errors are only logged.
pub fn refresh_after_update(program: &Path, updated: bool) {
    match refresh_cached_name(MUI_CACHE, program, FILE_DESCRIPTION) {
        CachedName::Removed => log::debug!("removed the stale cached name of the program"),
        CachedName::Failed(error) => log::debug!("cannot refresh the cached name: {error}"),
        CachedName::Absent | CachedName::Kept => {}
    }
    if updated {
        notify_changed(program);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Registry::{
        KEY_ALL_ACCESS, REG_OPTION_NON_VOLATILE, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
    };

    /// A throw-away key under `HKEY_CURRENT_USER\Software`, removed when dropped.
    struct TestKey {
        path: String,
    }

    impl TestKey {
        fn new() -> Self {
            let path = format!(
                r"Software\RustMusicTest-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let name = wide(&path);
            let mut key: HKEY = std::ptr::null_mut();
            let created = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    name.as_ptr(),
                    0,
                    std::ptr::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_ALL_ACCESS,
                    std::ptr::null(),
                    &raw mut key,
                    std::ptr::null_mut(),
                )
            };
            assert_eq!(created, ERROR_SUCCESS);
            drop(Key(key));
            Self { path }
        }

        fn set(&self, name: &str, value: &str) {
            let key_name = wide(&self.path);
            let mut key: HKEY = std::ptr::null_mut();
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    key_name.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &raw mut key,
                )
            };
            assert_eq!(opened, ERROR_SUCCESS);
            let key = Key(key);
            let name = wide(name);
            let data = wide(value);
            let set = unsafe {
                RegSetValueExW(
                    key.0,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr().cast(),
                    u32::try_from(data.len() * 2).unwrap(),
                )
            };
            assert_eq!(set, ERROR_SUCCESS);
        }

        fn get(&self, name: &str) -> Option<String> {
            let key_name = wide(&self.path);
            let mut key: HKEY = std::ptr::null_mut();
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    key_name.as_ptr(),
                    0,
                    KEY_QUERY_VALUE,
                    &raw mut key,
                )
            };
            assert_eq!(opened, ERROR_SUCCESS);
            read_string(&Key(key), &wide(name))
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            let name = wide(&self.path);
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, name.as_ptr());
            }
            // The (now empty) key itself.
            unsafe {
                windows_sys::Win32::System::Registry::RegDeleteKeyW(
                    HKEY_CURRENT_USER,
                    name.as_ptr(),
                );
            }
        }
    }

    const PROGRAM: &str = r"C:\Users\someone\RustMusic\rustmusic.exe";
    const OTHER: &str = r"C:\Program Files\Other\other.exe";

    #[test]
    fn a_stale_cached_name_of_this_program_is_removed_and_nothing_else() {
        let key = TestKey::new();
        key.set(
            &format!("{PROGRAM}.FriendlyAppName"),
            "RustMusic music player",
        );
        key.set(&format!("{PROGRAM}.ApplicationCompany"), "Needles");
        key.set(&format!("{OTHER}.FriendlyAppName"), "Other music player");
        key.set(&format!("{OTHER}.ApplicationCompany"), "Other");
        let outcome = refresh_cached_name(&key.path, Path::new(PROGRAM), "RustMusic");
        assert_eq!(outcome, CachedName::Removed);
        assert_eq!(key.get(&format!("{PROGRAM}.FriendlyAppName")), None);
        assert_eq!(key.get(&format!("{PROGRAM}.ApplicationCompany")), None);
        assert_eq!(
            key.get(&format!("{OTHER}.FriendlyAppName")).as_deref(),
            Some("Other music player")
        );
        assert_eq!(
            key.get(&format!("{OTHER}.ApplicationCompany")).as_deref(),
            Some("Other")
        );
    }

    #[test]
    fn a_cached_name_that_is_right_is_kept() {
        let key = TestKey::new();
        key.set(&format!("{PROGRAM}.FriendlyAppName"), "RustMusic");
        key.set(&format!("{PROGRAM}.ApplicationCompany"), "Needles");
        assert_eq!(
            refresh_cached_name(&key.path, Path::new(PROGRAM), "RustMusic"),
            CachedName::Kept
        );
        assert_eq!(
            key.get(&format!("{PROGRAM}.FriendlyAppName")).as_deref(),
            Some("RustMusic")
        );
        assert_eq!(
            key.get(&format!("{PROGRAM}.ApplicationCompany")).as_deref(),
            Some("Needles")
        );
    }

    #[test]
    fn without_a_key_or_a_cached_name_nothing_is_done() {
        let key = TestKey::new();
        key.set(&format!("{OTHER}.FriendlyAppName"), "Other");
        assert_eq!(
            refresh_cached_name(&key.path, Path::new(PROGRAM), "RustMusic"),
            CachedName::Absent
        );
        assert_eq!(
            key.get(&format!("{OTHER}.FriendlyAppName")).as_deref(),
            Some("Other")
        );
        assert_eq!(
            refresh_cached_name(
                r"Software\RustMusicTest-does-not-exist",
                Path::new(PROGRAM),
                "RustMusic"
            ),
            CachedName::Absent
        );
    }

    #[test]
    fn the_change_notification_can_be_sent() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rustmusic.exe");
        std::fs::write(&file, b"x").unwrap();
        notify_changed(&file);
    }
}
