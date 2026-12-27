//! Foreground WinEvent hook plus MRU ordering (C# `WindowTracker`).

use crate::platform::window::{enum_candidates, foreground_window, is_window, root_ancestor};
use crate::platform::*;
use crate::switcher::snapshots;
use activescreen_core::mru;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

struct TrackerData {
    last_active: HashMap<HWND, i64>,
    counter: i64,
}

static TRACKER: Mutex<Option<TrackerData>> = Mutex::new(None);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static MIN_HOOK: AtomicIsize = AtomicIsize::new(0);
const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;

unsafe extern "system" fn on_foreground(
    _hook: isize,
    _event: u32,
    hwnd: HWND,
    _obj: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd == 0 {
        return;
    }
    let root = root_ancestor(hwnd);
    let target = if root == 0 { hwnd } else { root };
    let Ok(mut guard) = TRACKER.lock() else {
        return;
    };
    let data = guard.get_or_insert_with(empty_data);
    mru::touch(&mut data.last_active, &mut data.counter, target);
    if data.last_active.len() > mru::MAX_TRACKED {
        data.last_active.retain(|&h, _| is_window(h));
    }
}

fn empty_data() -> TrackerData {
    TrackerData {
        last_active: HashMap::new(),
        counter: 0,
    }
}

pub struct WindowTracker;

impl WindowTracker {
    pub fn new() -> Self {
        let z = enum_candidates();
        if let Ok(mut guard) = TRACKER.lock() {
            let data = guard.get_or_insert_with(empty_data);
            data.last_active.clear();
            data.counter = 0;
            mru::seed_from_z_order(&mut data.last_active, &mut data.counter, &z);
        }
        let tracker = Self;
        tracker.set_active(crate::platform::monitor::multi());
        tracker
    }

    /// Watches window activations only while more than one screen is connected.
    pub fn set_active(&self, on: bool) {
        let hook = HOOK.load(Ordering::SeqCst);
        if on && hook == 0 {
            // SAFETY: static callbacks, out-of-context hooks have no lifetime constraints.
            let h = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    0,
                    on_foreground,
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            HOOK.store(h, Ordering::SeqCst);
            // Snapshot windows right as they minimize, so the switcher can show
            // a preview instead of only the app icon.
            let mh = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_MINIMIZESTART,
                    EVENT_SYSTEM_MINIMIZESTART,
                    0,
                    snapshots::minimize_event,
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            MIN_HOOK.store(mh, Ordering::SeqCst);
        } else if !on && hook != 0 {
            // SAFETY: hook handles created by us.
            unsafe {
                UnhookWinEvent(hook);
                let mh = MIN_HOOK.swap(0, Ordering::SeqCst);
                if mh != 0 {
                    UnhookWinEvent(mh);
                }
            }
            HOOK.store(0, Ordering::SeqCst);
            snapshots::clear();
        }
    }

    pub fn touch(&self, hwnd: HWND) {
        if hwnd == 0 {
            return;
        }
        if let Ok(mut guard) = TRACKER.lock() {
            let data = guard.get_or_insert_with(empty_data);
            mru::touch(&mut data.last_active, &mut data.counter, hwnd);
        }
    }

    /// Candidate windows in MRU order (foreground window always first).
    pub fn ordered_windows(&self) -> Vec<HWND> {
        let z = enum_candidates();
        let fg_root = root_ancestor(foreground_window());
        let fg = if fg_root != 0 && z.contains(&fg_root) {
            Some(fg_root)
        } else {
            None
        };
        if let Ok(mut guard) = TRACKER.lock() {
            let data = guard.get_or_insert_with(empty_data);
            mru::order_candidates(&z, &mut data.last_active, &mut data.counter, fg)
        } else {
            z
        }
    }
}

impl Drop for WindowTracker {
    fn drop(&mut self) {
        self.set_active(false);
    }
}
