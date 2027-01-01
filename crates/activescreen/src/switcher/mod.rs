//! Switcher controller (C# `Switcher`): delayed panel show, Alt release
//! watchdog, gesture session, window activation, and the WinEvent MRU tracker.

pub mod icons;
pub mod mru;
pub mod snapshots;
pub mod ui;

pub use ui::WindowItem;

use crate::app::{
    TIMER_ALTWATCH, TIMER_GESTURE_HIDE, TIMER_NATIVE_SWITCH, TIMER_SHOW, kill_main_timer,
    set_main_timer,
};
use crate::platform::input::{activate_window, key_down, send_native_alt_tab};
use crate::platform::monitor;
use crate::platform::window;
use crate::platform::*;
use icons::IconCache;
use mru::WindowTracker;
use std::time::{Duration, Instant};

pub struct Switcher {
    tracker: WindowTracker,
    icons: IconCache,
    items: Vec<WindowItem>,
    items_id: u64,
    monitor: HMONITOR,
    selected: i32,
    active: bool,
    gesture_mode: bool,
    gesture_last: Option<Instant>,
    native_switch_start: Option<Instant>,
}

impl Switcher {
    pub fn new() -> Self {
        let mut switcher = Self {
            tracker: WindowTracker::new(),
            icons: IconCache::new(),
            items: Vec::new(),
            items_id: 0,
            monitor: 0,
            selected: -1,
            active: false,
            gesture_mode: false,
            gesture_last: None,
            native_switch_start: None,
        };
        switcher.prewarm();
        switcher
    }

    /// Loads the switcher window and the shell icons of the windows that are
    /// already open at startup, so the first Alt+Tab is as quick as later ones.
    fn prewarm(&mut self) {
        ui::prewarm();
        for h in crate::platform::window::enum_candidates() {
            let _ = self.icons.get(h);
        }
    }

    pub fn begin(&mut self, reverse: bool) {
        self.gesture_mode = false;
        kill_main_timer(TIMER_GESTURE_HIDE);
        ui::hide();
        self.monitor = monitor::cursor_monitor();
        self.items = self.build_list(self.monitor, true);
        let fg = window::root_ancestor(window::foreground_window());
        let fg_first = !self.items.is_empty() && self.items[0].hwnd == fg;
        if self.items.is_empty() {
            self.selected = -1;
        } else if reverse {
            self.selected = self.items.len() as i32 - 1;
        } else {
            self.selected = if fg_first && self.items.len() > 1 {
                1
            } else {
                0
            };
        }
        self.active = true;
        kill_main_timer(TIMER_SHOW);
        set_main_timer(TIMER_SHOW, 50);
        set_main_timer(TIMER_ALTWATCH, 60);
        crate::logging::write(&format!(
            "Alt+Tab: own switcher ({} windows on cursor screen)",
            self.items.len()
        ));
    }

    pub fn step(&mut self, d: i32) {
        if !self.active || self.items.is_empty() {
            return;
        }
        let len = self.items.len() as i32;
        self.selected = ((self.selected + d) % len + len) % len;
        if ui::is_visible() {
            ui::set_selected(self.selected);
        }
    }

    pub fn commit(&mut self) {
        if !self.active {
            return;
        }
        self.stop();
        if self.selected >= 0 && (self.selected as usize) < self.items.len() {
            let hwnd = self.items[self.selected as usize].hwnd;
            self.switch_to(hwnd);
        }
    }

    pub fn cancel(&mut self) {
        if !self.active {
            return;
        }
        self.stop();
    }

    fn stop(&mut self) {
        self.active = false;
        kill_main_timer(TIMER_SHOW);
        kill_main_timer(TIMER_ALTWATCH);
        ui::hide();
        crate::input::reset_switching();
    }

    fn switch_to(&mut self, hwnd: HWND) {
        activate_window(hwnd);
        self.tracker.touch(hwnd);
    }

    fn ended(&self) {
        crate::input::reset_switching();
    }

    /// One step per swipe: switch straight away and show the panel.
    pub fn gesture_step(&mut self, d: i32) {
        if self.active {
            return;
        }
        if !monitor::multi() {
            self.native_switch_when_released();
            return;
        }
        let fresh = !self.gesture_mode
            || self
                .gesture_last
                .map(|t| t.elapsed() > Duration::from_millis(1500))
                .unwrap_or(true);
        self.gesture_last = Some(Instant::now());
        if fresh {
            self.gesture_mode = true;
            self.monitor = monitor::cursor_monitor();
            self.items = self.build_list(self.monitor, false);
            let fg = window::root_ancestor(window::foreground_window());
            self.selected = if !self.items.is_empty() && self.items[0].hwnd == fg {
                0
            } else {
                -1
            };
        }
        if self.items.is_empty() {
            return;
        }
        let len = self.items.len() as i32;
        if self.selected < 0 {
            self.selected = if d > 0 { 0 } else { len - 1 };
        } else {
            self.selected = ((self.selected + d) % len + len) % len;
        }
        let hwnd = self.items[self.selected as usize].hwnd;
        self.switch_to(hwnd);
        if fresh {
            let mut filled: Vec<(usize, Option<icons::IconRef>)> = Vec::new();
            for (i, it) in self.items.iter().enumerate() {
                if it.icon.is_none() {
                    filled.push((i, self.icons.get(it.hwnd)));
                }
            }
            for (i, icon) in filled {
                self.items[i].icon = icon;
            }
        }
        self.items_id = self.items_id.wrapping_add(1);
        ui::show_on(self.monitor, &self.items, self.selected, self.items_id);
        kill_main_timer(TIMER_GESTURE_HIDE);
        set_main_timer(TIMER_GESTURE_HIDE, 800);
    }

    /// Windows' own quick Alt+Tab, sent once the swipe's Win/Ctrl/Alt keys are released.
    fn native_switch_when_released(&mut self) {
        self.native_switch_start = Some(Instant::now());
        set_main_timer(TIMER_NATIVE_SWITCH, 10);
    }

    pub fn on_show_timer(&mut self) {
        kill_main_timer(TIMER_SHOW);
        if self.active {
            ui::show_on(self.monitor, &self.items, self.selected, self.items_id);
        }
    }

    pub fn on_alt_watch_timer(&mut self) {
        // Safety net: if Alt is up but we never heard about it, finish anyway.
        if self.active && !key_down(0x12) {
            self.commit();
            self.ended();
        }
    }

    pub fn on_gesture_hide_timer(&mut self) {
        kill_main_timer(TIMER_GESTURE_HIDE);
        self.gesture_mode = false;
        ui::fade_out();
    }

    pub fn on_native_switch_timer(&mut self) {
        let Some(start) = self.native_switch_start else {
            kill_main_timer(TIMER_NATIVE_SWITCH);
            return;
        };
        let held = key_down(0x5B) || key_down(0x5C) || key_down(0x11) || key_down(0x12);
        if held && start.elapsed() < Duration::from_millis(1000) {
            return;
        }
        kill_main_timer(TIMER_NATIVE_SWITCH);
        self.native_switch_start = None;
        if held {
            return;
        }
        send_native_alt_tab();
    }

    pub fn on_item_clicked(&mut self, i: i32) {
        if !self.active && !self.gesture_mode {
            return;
        }
        if i < 0 || (i as usize) >= self.items.len() {
            return;
        }
        self.selected = i;
        if self.active {
            self.commit();
            self.ended();
        } else {
            let hwnd = self.items[i as usize].hwnd;
            self.switch_to(hwnd);
            ui::hide();
        }
    }

    pub fn set_active(&mut self, on: bool) {
        if !on {
            self.cancel();
            self.gesture_mode = false;
            ui::hide();
        }
        self.tracker.set_active(on);
    }

    fn build_list(&mut self, monitor: HMONITOR, with_icons: bool) -> Vec<WindowItem> {
        let mut result = Vec::new();
        for h in self.tracker.ordered_windows() {
            // SAFETY: any HWND accepted.
            let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
            if m != monitor {
                continue;
            }
            let icon = if with_icons { self.icons.get(h) } else { None };
            let snapshot = if window::is_iconic(h) {
                snapshots::get(h)
            } else {
                None
            };
            result.push(WindowItem {
                hwnd: h,
                title: window::get_title(h).into(),
                icon,
                snapshot,
            });
        }
        result
    }
}

impl Drop for Switcher {
    fn drop(&mut self) {
        ui::hide();
    }
}
