#![windows_subsystem = "windows"]

//! ActiveScreen — make each monitor behave like its own screen on Windows 11.
//! Rust port of `src/ActiveScreen.cs` (v1.14.0.0) with identical behavior and
//! compatibility contracts; see `docs/RUST_REFACTORING_PLAN.md` in the repo.

mod app;
mod input;
mod integrations;
mod logging;
mod platform;
mod settings;
mod start_launcher;
mod switcher;
mod tray;

use platform::*;

fn main() {
    // Single-instance named mutex, same name as the C# version.
    let mutex_name = platform::wide("ActiveScreen.SingleInstance");
    // SAFETY: valid NUL-terminated name; returned handle closed at exit.
    let mutex = unsafe {
        SetLastError(0);
        CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr())
    };
    if mutex == 0 {
        return;
    }
    if unsafe { GetLastError() } == platform::ERROR_ALREADY_EXISTS as u32 {
        // SAFETY: close our reference to the existing mutex.
        unsafe {
            CloseHandle(mutex);
        }
        return;
    }

    // Single-monitor simulation for development without a second screen.
    if std::env::args().any(|a| a == "--force-single-monitor")
        || std::env::var("ACTIVESCREEN_FORCE_SINGLE_MONITOR")
            .map(|v| v == "1")
            .unwrap_or(false)
    {
        platform::monitor::FORCE_SINGLE.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    // Must run before any window/tray icon is created (PerMonitorV2 = -4).
    // SAFETY: no preconditions; failure is non-fatal.
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
    }

    app::run();

    // SAFETY: release the single-instance mutex.
    unsafe {
        CloseHandle(mutex);
    }
}
