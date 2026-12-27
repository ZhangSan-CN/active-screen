//! Monitor count and geometry helpers.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by `--force-single-monitor` or `ACTIVESCREEN_FORCE_SINGLE_MONITOR=1`.
pub static FORCE_SINGLE: AtomicBool = AtomicBool::new(false);

/// Same as C# `Monitors.Multi()`: true when two or more monitors are attached.
pub fn multi() -> bool {
    if FORCE_SINGLE.load(Ordering::Relaxed) {
        return false;
    }
    // SAFETY: GetSystemMetrics has no preconditions.
    unsafe { GetSystemMetrics(SM_CMONITORS) > 1 }
}

pub fn cursor_pos() -> POINT {
    let mut pt = POINT::default();
    // SAFETY: valid out pointer.
    unsafe {
        GetCursorPos(&mut pt);
    }
    pt
}

pub fn cursor_monitor() -> HMONITOR {
    let pt = cursor_pos();
    // SAFETY: plain value + flags.
    unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) }
}

pub fn primary_monitor() -> HMONITOR {
    // SAFETY: MonitorFromPoint with a valid point.
    unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) }
}

pub fn monitor_from_window(hwnd: HWND) -> HMONITOR {
    if hwnd == 0 {
        return 0;
    }
    // SAFETY: any HWND value is accepted; invalid ones return a default monitor.
    unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
}

pub fn monitor_info(hmon: HMONITOR) -> Option<MONITORINFO> {
    if hmon == 0 {
        return None;
    }
    let mut mi = MONITORINFO {
        cb_size: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: cb_size set as required; out pointer valid.
    let ok = unsafe { GetMonitorInfoW(hmon, &mut mi) };
    if ok != 0 { Some(mi) } else { None }
}

pub fn work_rect(hmon: HMONITOR) -> RECT {
    monitor_info(hmon).map(|mi| mi.rc_work).unwrap_or(RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    })
}

pub fn dpi_for_monitor(hmon: HMONITOR) -> Option<(u32, u32)> {
    let mut x = 0u32;
    let mut y = 0u32;
    // SAFETY: out pointers valid.
    let hr = unsafe { GetDpiForMonitor(hmon, 0, &mut x, &mut y) };
    if hr == 0 && x > 0 { Some((x, y)) } else { None }
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: out pointer valid.
    unsafe {
        GetWindowRect(hwnd, &mut r);
    }
    r
}
