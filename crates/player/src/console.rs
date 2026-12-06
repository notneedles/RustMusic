//! The console of the command-line options on Windows, where `rustmusic.exe` is a window
//! program: Windows gives it no console, so what it prints would go nowhere.
//!
//! Output that is already redirected (to a file or a pipe, as in scripts and CI) is left
//! alone. Otherwise the program attaches to the console of the program that started it (cmd,
//! PowerShell, Windows Terminal), and, when `allocate` is set and there is none (started from a
//! shortcut), opens a console window of its own. Ctrl+C in that console, or closing it, stops
//! the program.

use std::fs::OpenOptions;
use std::os::windows::io::IntoRawHandle as _;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AllocConsole, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
    STD_OUTPUT_HANDLE, SetConsoleCtrlHandler, SetStdHandle,
};

/// Whether a standard handle already leads to a file or a pipe.
fn redirected(which: STD_HANDLE) -> bool {
    // SAFETY: GetStdHandle and GetFileType only read the handle table and the handle's kind;
    // an invalid or null handle gives FILE_TYPE_UNKNOWN.
    unsafe {
        let handle: HANDLE = GetStdHandle(which);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return false;
        }
        matches!(GetFileType(handle), FILE_TYPE_DISK | FILE_TYPE_PIPE)
    }
}

/// Gives standard output and standard error a console when they are not redirected; see the
/// module's description. Returns whether a console is in use.
pub fn attach(allocate: bool) -> bool {
    let missing: Vec<STD_HANDLE> = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE]
        .into_iter()
        .filter(|which| !redirected(*which))
        .collect();
    if missing.is_empty() {
        return false;
    }
    // SAFETY: plain calls without pointers; failure is reported by the return value.
    let attached = unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS) != 0
            || (allocate && missing.len() == 2 && AllocConsole() != 0)
    };
    if !attached {
        return false;
    }
    // Ctrl+C stops the program (a program started in a new process group may ignore it).
    // SAFETY: a null handler with FALSE restores the normal processing of Ctrl+C.
    unsafe {
        SetConsoleCtrlHandler(None, 0);
    }
    for which in missing {
        // The console's output, opened by name; the handle stays open for the program's life.
        match OpenOptions::new().read(true).write(true).open("CONOUT$") {
            Ok(file) => {
                let handle: HANDLE = file.into_raw_handle();
                // SAFETY: the handle is a valid, open console handle that is never closed.
                unsafe {
                    SetStdHandle(which, handle);
                }
            }
            Err(_) => return false,
        }
    }
    true
}
