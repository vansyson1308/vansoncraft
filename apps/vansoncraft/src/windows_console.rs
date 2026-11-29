//! Windows: the desktop app is a GUI program (`windows_subsystem = "windows"` in release builds),
//! so Windows gives it no console and what `--help` and `--version` print went nowhere when they
//! were typed in a terminal (VC-18). Before printing, the app attaches to the console of the program
//! that started it (cmd, PowerShell, Windows Terminal), so the text shows there. Output redirected
//! to a file or a pipe already has a handle and is left as it is. The errors of the command line
//! (an unknown option, a bad control port or folder) print there too.
//!
//! cmd doesn't wait for a GUI program typed at its prompt, so the text comes after the next prompt;
//! `start /wait vansoncraft --help` or `vansoncraft --help | more` keeps the order.
//!
//! `AttachConsole` is a C API with no safe binding, hence the scoped `unsafe_code` allowance.
#![allow(unsafe_code)]

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// Attach to the console of the parent process, when it has one. Nothing happens when it has none
/// (the app was started from Explorer or a shortcut) or the process already has a console.
pub fn attach_parent() {
    // SAFETY: `AttachConsole` takes a process id and no pointers; failure (no console to attach to,
    // one attached already, or a parent that has exited) changes nothing and is the right outcome
    // to ignore.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
