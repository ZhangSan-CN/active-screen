//! Starts the Windows Start menu on a chosen monitor through that monitor's
//! own taskbar Start button.
//!
//! Runs on its own MTA thread; keyboard-hook code never calls UIA.
//!
//! Primary path: `IUIAutomationTogglePattern::Toggle` on the taskbar's
//! `StartButton` (cached per monitor at startup). That asks the shell to open
//! Start on that taskbar's own monitor directly — measured 5-15 ms — with no
//! taskbar reveal, no cursor movement and no injected mouse click. Earlier
//! versions revealed the auto-hidden taskbar (200-350 ms) and clicked it via
//! UIA, which additionally stalls on the taskbar's animating XAML thread for
//! 150-250 ms, so the secondary screen felt slow and stuttery.
//!
//! Fallback (if TogglePattern is unavailable or the cached element goes
//! stale): reveal the taskbar while polling only its window rect, read the
//! Start button once, click it, and confirm through the foreground process
//! instead of UIA.

use crate::platform;
use crate::platform::uia::{Element, Uia};
use crate::platform::*;
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

struct KnownSpot {
    /// Cached taskbar Start button; `Toggle` opens Start on its monitor.
    button: Option<Element>,
    /// Start button centre x, relative to the taskbar window's left edge.
    dx: i32,
    /// Start button centre y, relative to the taskbar window's top edge.
    dy: i32,
    layout: String,
}

enum LauncherMsg {
    /// Open Start on this monitor (Win tap on a secondary screen).
    Open(HMONITOR),
    /// Dismiss the open Start menu and give focus back (second Win tap).
    CloseStart,
}

pub struct StartLauncher {
    tx: Sender<LauncherMsg>,
}

impl StartLauncher {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<LauncherMsg>();
        let _ = std::thread::Builder::new()
            .name("StartLauncher".into())
            .spawn(move || launcher_thread(rx));
        Self { tx }
    }

    pub fn open_start_on(&self, monitor: HMONITOR) {
        let _ = self.tx.send(LauncherMsg::Open(monitor));
    }

    pub fn close_start(&self) {
        let _ = self.tx.send(LauncherMsg::CloseStart);
    }
}

pub fn find_secondary_taskbar(monitor: HMONITOR) -> HWND {
    let cls = wide("Shell_SecondaryTrayWnd");
    let mut after: HWND = 0;
    loop {
        // SAFETY: NUL-terminated class name; valid handles.
        after = unsafe { FindWindowExW(0, after, cls.as_ptr(), std::ptr::null()) };
        if after == 0 {
            return 0;
        }
        // SAFETY: any HWND accepted.
        let m = unsafe { MonitorFromWindow(after, MONITOR_DEFAULTTONEAREST) };
        if m == monitor {
            return after;
        }
    }
}

fn launcher_thread(rx: mpsc::Receiver<LauncherMsg>) {
    uia::co_initialize_mta();
    let Some(uia) = Uia::new() else {
        uia::co_uninitialize();
        return;
    };
    let mut known = prewarm(&uia);
    // Window the user was in before Start opened: Start must be handed back
    // to it when the second Win tap closes the menu.
    let mut last_foreground: Option<HWND> = None;
    while let Ok(msg) = rx.recv() {
        match msg {
            LauncherMsg::Open(monitor) => {
                if monitor == 0 {
                    break;
                }
                open(&uia, monitor, &mut known, &mut last_foreground);
            }
            LauncherMsg::CloseStart => close_start(&mut last_foreground),
        }
    }
    drop(known);
    drop(uia);
    uia::co_uninitialize();
}

/// Looks up every secondary taskbar once at startup: the UIA tree is warmed
/// and each Start button is cached (plus its offset inside the taskbar for the
/// click fallback), so the very first Win press is already instant.
fn prewarm(uia: &Uia) -> HashMap<HMONITOR, KnownSpot> {
    let mut known = HashMap::new();
    let cls = wide("Shell_SecondaryTrayWnd");
    let mut h: HWND = 0;
    loop {
        // SAFETY: valid class string.
        h = unsafe { FindWindowExW(0, h, cls.as_ptr(), std::ptr::null()) };
        if h == 0 {
            break;
        }
        let monitor = platform::monitor::monitor_from_window(h);
        let Some((button, dx, dy)) = find_button(uia, h) else {
            continue;
        };
        let layout = platform::monitor::monitor_info(monitor)
            .map(|mi| layout_string(monitor, &mi, &platform::monitor::window_rect(h)))
            .unwrap_or_default();
        known.insert(
            monitor,
            KnownSpot {
                button: Some(button),
                dx,
                dy,
                layout,
            },
        );
    }
    for w in platform::window::enum_candidates() {
        let _ = crate::switcher::icons::exe_path_for(w);
    }
    known
}

/// Finds the Start button of `tray` and returns the element plus its centre as
/// an offset inside the taskbar window (valid whether the taskbar is visible
/// or auto-hidden, because button and window move together).
fn find_button(uia: &Uia, tray: HWND) -> Option<(Element, i32, i32)> {
    let host = platform::window::find_taskbar_uia_host(tray);
    let root = uia.element_from_handle(host)?;
    let button = uia.find_start_button(&root)?;
    let r = button.bounding_rect()?;
    if r.right <= r.left || r.bottom <= r.top {
        return None;
    }
    let t = platform::monitor::window_rect(tray);
    let dx = (r.left + r.right) / 2 - t.left;
    let dy = (r.top + r.bottom) / 2 - t.top;
    Some((button, dx, dy))
}

fn open(
    uia: &Uia,
    monitor: HMONITOR,
    known: &mut HashMap<HMONITOR, KnownSpot>,
    last_foreground: &mut Option<HWND>,
) {
    let total = Instant::now();
    let tray = find_secondary_taskbar(monitor);
    if tray == 0 {
        crate::logging::write("no taskbar on that screen: normal Start");
        platform::input::send_plain_win_tap();
        return;
    }

    let Some(mi) = platform::monitor::monitor_info(monitor) else {
        return;
    };
    // Remember the window the user came from. A Start menu opened through the
    // UIA Toggle hands foreground back to the taskbar's input site when it
    // closes, which leaves the taskbar focused (stays up with a focus ring on
    // Start); CloseStart reactivates this window to clear that.
    let previous = platform::window::foreground_window();
    if previous != 0 && !foreground_is_start_host() {
        *last_foreground = Some(previous);
    }

    // Instant path: toggle the cached Start button of this monitor's taskbar.
    // The shell opens Start on that taskbar's monitor directly (no reveal, no
    // cursor movement, no mouse click); measured 5-15 ms. Never toggle twice:
    // a second toggle would close Start again.
    let cached_hr = known
        .get(&monitor)
        .and_then(|s| s.button.as_ref())
        .map(|b| b.toggle());
    if let Some(hr) = cached_hr {
        if hr >= 0 {
            log_toggle_result(monitor, total);
            return;
        }
        known.remove(&monitor); // stale element (e.g. explorer restarted)
    }

    let t = platform::monitor::window_rect(tray);
    let original = platform::monitor::cursor_pos();
    let bottom_docked =
        t.width() >= t.height() && t.top > (mi.rc_monitor.top + mi.rc_monitor.bottom) / 2;
    let hidden = t.bottom > mi.rc_monitor.bottom;
    let layout = if bottom_docked {
        Some(layout_string(monitor, &mi, &t))
    } else {
        None
    };

    // Fresh lookup: first Win press on a monitor, or the taskbar was recreated.
    if let Some((button, dx, dy)) = find_button(uia, tray) {
        let hr = button.toggle();
        if hr >= 0 {
            if bottom_docked {
                if let Some(layout) = layout.clone() {
                    remember(known, monitor, Some(button), dx, dy, layout);
                }
            }
            log_toggle_result(monitor, total);
            return;
        }
        // TogglePattern refused: fall through to the coordinate-click path
        // but keep the found button for a later try.
        if bottom_docked {
            if let Some(layout) = layout.clone() {
                remember(known, monitor, Some(button), dx, dy, layout);
            }
        }
    }

    // Fallback: click the Start button. Use the cached spot when the taskbar
    // layout (screen, scale, taskbar size, windows on it) is unchanged.
    if bottom_docked {
        let spot = known
            .get(&monitor)
            .filter(|s| layout.as_deref() == Some(s.layout.as_str()))
            .map(|s| (s.dx, s.dy));
        if let Some((dx, dy)) = spot {
            click_spot(tray, &mi, dx, dy, hidden, &original);
            if confirm_opened(tray, &mi, monitor) {
                crate::logging::write(&format!(
                    "Start opened (fast, {} ms)",
                    total.elapsed().as_millis()
                ));
                return;
            }
            crate::logging::write("Start did not open (fast), retrying");
            known.remove(&monitor);
        }
    }

    // Careful path: reveal the taskbar first, then read the real Start button
    // once (the taskbar is idle by then, so UIA answers quickly).
    let Some((button, dx, dy)) = careful_open(uia, tray, &mi, monitor, &original) else {
        crate::logging::write(&format!(
            "Start button never appeared: normal Start ({} ms)",
            total.elapsed().as_millis()
        ));
        platform::input::send_plain_win_tap();
        return;
    };
    if bottom_docked {
        if let Some(layout) = layout.clone() {
            remember(known, monitor, Some(button), dx, dy, layout);
        }
    }
    if confirm_opened(tray, &mi, monitor) {
        crate::logging::write(&format!(
            "Start opened (careful, {} ms)",
            total.elapsed().as_millis()
        ));
        return;
    }
    crate::logging::write("Start did not open (careful), retrying");
    known.remove(&monitor);
    let original2 = platform::monitor::cursor_pos();
    let Some((button2, dx2, dy2)) = careful_open(uia, tray, &mi, monitor, &original2) else {
        crate::logging::write(&format!(
            "retry failed ({} ms)",
            total.elapsed().as_millis()
        ));
        return;
    };
    if bottom_docked {
        if let Some(layout) = layout {
            remember(known, monitor, Some(button2), dx2, dy2, layout);
        }
    }
    let retry = if confirm_opened(tray, &mi, monitor) {
        "open"
    } else {
        "failed"
    };
    crate::logging::write(&format!(
        "retry {} ({} ms)",
        retry,
        total.elapsed().as_millis()
    ));
}

fn log_toggle_result(monitor: HMONITOR, total: Instant) {
    if confirm_opened_toggle(monitor) {
        crate::logging::write(&format!(
            "Start opened (toggle, {} ms)",
            total.elapsed().as_millis()
        ));
    } else {
        crate::logging::write(&format!(
            "Start toggle sent but Start did not show ({} ms)",
            total.elapsed().as_millis()
        ));
    }
}

fn remember(
    known: &mut HashMap<HMONITOR, KnownSpot>,
    monitor: HMONITOR,
    button: Option<Element>,
    dx: i32,
    dy: i32,
    layout: String,
) {
    known.insert(
        monitor,
        KnownSpot {
            button,
            dx,
            dy,
            layout,
        },
    );
}

/// Fast fallback: click the cached Start button position. When the taskbar is
/// auto-hidden the cursor is parked on the screen edge under the button column
/// until the taskbar has finished sliding out (rect polling only), so the
/// click lands on the real button.
fn click_spot(tray: HWND, mi: &MONITORINFO, dx: i32, dy: i32, hidden: bool, original: &POINT) {
    let bottom = mi.rc_monitor.bottom;
    if hidden {
        let x = platform::monitor::window_rect(tray).left + dx;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(700) {
            platform::input::set_cursor_pos(x, bottom - 1);
            if platform::monitor::window_rect(tray).bottom <= bottom {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let r = platform::monitor::window_rect(tray);
    platform::input::set_cursor_pos(r.left + dx, r.top + dy);
    platform::input::send_mouse_click();
    std::thread::sleep(Duration::from_millis(10));
    platform::input::set_cursor_pos(original.x, original.y);
}

/// Careful fallback: reveal the taskbar if it is auto-hidden (polling only the
/// taskbar window rect, never UIA), read the Start button once, click it.
fn careful_open(
    uia: &Uia,
    tray: HWND,
    mi: &MONITORINFO,
    monitor: HMONITOR,
    original: &POINT,
) -> Option<(Element, i32, i32)> {
    let start = Instant::now();
    let mut revealed = false;
    loop {
        if !revealed {
            revealed = reveal_tray(tray, mi, monitor);
            if !revealed {
                if start.elapsed() >= Duration::from_millis(700) {
                    platform::input::set_cursor_pos(original.x, original.y);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
        }
        // Taskbar is fully up and idle: a single UIA lookup is fast here.
        if platform::monitor::window_rect(tray).bottom > mi.rc_monitor.bottom {
            // The taskbar slid away again (cursor moved): reveal it once more.
            revealed = false;
            continue;
        }
        if let Some((button, dx, dy)) = find_button(uia, tray) {
            let tr = platform::monitor::window_rect(tray);
            platform::input::set_cursor_pos(tr.left + dx, tr.top + dy);
            platform::input::send_mouse_click();
            std::thread::sleep(Duration::from_millis(10));
            platform::input::set_cursor_pos(original.x, original.y);
            return Some((button, dx, dy));
        }
        if start.elapsed() >= Duration::from_millis(700) {
            platform::input::set_cursor_pos(original.x, original.y);
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Brings an auto-hidden taskbar out by holding the cursor on the screen edge
/// and waits until it has finished sliding (bottom back inside the monitor).
fn reveal_tray(tray: HWND, mi: &MONITORINFO, monitor: HMONITOR) -> bool {
    let bottom = mi.rc_monitor.bottom;
    if platform::monitor::window_rect(tray).bottom <= bottom {
        return true; // already fully visible
    }
    let edge = reveal_point(tray, monitor);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        platform::input::set_cursor_pos(edge.x, edge.y);
        if platform::monitor::window_rect(tray).bottom <= bottom {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    false
}

/// After a toggle there is nothing to wait for on the taskbar: the shell
/// brings the Start menu up within a few milliseconds and Start takes the
/// foreground. Cheap foreground checks never block the Start animation.
fn confirm_opened_toggle(monitor: HMONITOR) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(900) {
        if start_host_foreground_on(monitor) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    false
}

/// After a mouse click Start takes the foreground while the taskbar stays up;
/// a missed click lets an auto-hidden taskbar slide back down.
fn confirm_opened(tray: HWND, mi: &MONITORINFO, monitor: HMONITOR) -> bool {
    let start = Instant::now();
    loop {
        if start_host_foreground_on(monitor) {
            return true;
        }
        let elapsed = start.elapsed();
        if elapsed >= Duration::from_millis(120)
            && platform::monitor::window_rect(tray).bottom > mi.rc_monitor.bottom
        {
            return false; // taskbar went back down: the click missed
        }
        if elapsed >= Duration::from_millis(900) {
            // Taskbar still up: Start is just slow to take the foreground.
            // Never click again, or the second click would close it.
            return true;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Second Win tap while Start is open: dismiss Start with Escape, then put the
/// window the user came from back in front.
///
/// Start opened through `TogglePattern` dismisses to the taskbar's input site
/// instead of the previous app, leaving keyboard focus on the Start button:
/// an auto-hidden taskbar then stays up with a focus rectangle until another
/// window is activated. Reactivating the previous window clears the focus and
/// lets the taskbar slide back down. It also dismisses Start if Escape did not.
fn close_start(last_foreground: &mut Option<HWND>) {
    platform::input::send_escape();
    let previous = last_foreground.take();
    // The Start host keeps the foreground until its close animation finishes;
    // activating the previous window while it is still animating out is
    // ignored by the shell, so retry until it is really back in front.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(900) {
        if !foreground_is_start_host() {
            let Some(previous) = previous else {
                return;
            };
            if !platform::window::is_window(previous) {
                return;
            }
            if platform::window::foreground_window() != previous {
                platform::input::activate_window(previous);
            }
            if platform::window::foreground_window() == previous {
                // A second activation after a short pause nudges the shell to
                // re-evaluate its auto-hidden taskbar (otherwise the revealed
                // taskbar can linger after Start closes).
                std::thread::sleep(Duration::from_millis(60));
                platform::input::activate_window(previous);
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// True when Start (or Search) owns the foreground window.
fn foreground_is_start_host() -> bool {
    let fg = platform::window::foreground_window();
    if fg == 0 {
        return false;
    }
    let pid = platform::window::window_pid(fg);
    let path = platform::process::process_path(pid).unwrap_or_default();
    let name = platform::process::image_file_name_lower(&path);
    matches!(
        name.as_str(),
        "startmenuexperiencehost.exe"
            | "searchhost.exe"
            | "searchapp.exe"
            | "shellexperiencehost.exe"
    )
}

/// True when Start (or Search) owns the foreground window and that window is
/// on `monitor`, which proves the menu opened on the screen the user asked.
fn start_host_foreground_on(monitor: HMONITOR) -> bool {
    foreground_is_start_host()
        && platform::monitor::monitor_from_window(platform::window::foreground_window()) == monitor
}

fn reveal_point(tray: HWND, monitor: HMONITOR) -> POINT {
    let Some(mi) = platform::monitor::monitor_info(monitor) else {
        return POINT::default();
    };
    let m = mi.rc_monitor;
    let t = platform::monitor::window_rect(tray);
    let cx = (m.left + m.right) / 2;
    let cy = (m.top + m.bottom) / 2;
    let tcx = (t.left + t.right) / 2;
    let tcy = (t.top + t.bottom) / 2;
    if t.width() >= t.height() {
        POINT {
            x: cx,
            y: if tcy < cy { m.top } else { m.bottom - 1 },
        }
    } else {
        POINT {
            x: if tcx < cx { m.left } else { m.right - 1 },
            y: cy,
        }
    }
}

/// Everything that moves a centered Start button: screen, scale, taskbar size,
/// and which windows (so which taskbar buttons) are on that screen.
fn layout_string(monitor: HMONITOR, mi: &MONITORINFO, tray: &RECT) -> String {
    let dpi_x = platform::monitor::dpi_for_monitor(monitor)
        .map(|d| d.0)
        .unwrap_or(0);
    let labels = crate::settings::taskbar_setting("MMTaskbarGlomLevel") > 0;
    let mut parts: Vec<String> = Vec::new();
    for h in platform::window::enum_candidates() {
        // SAFETY: any HWND accepted.
        let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
        if m != monitor {
            continue;
        }
        let p = crate::switcher::icons::exe_path_for(h).unwrap_or_else(|| "?".to_string());
        if labels {
            parts.push(format!("{}|{}", p, platform::window::get_title_string(h)));
        } else {
            parts.push(p);
        }
    }
    parts.sort();
    let mut sb = format!(
        "{};{},{};{}x{};{};",
        dpi_x,
        mi.rc_monitor.left,
        mi.rc_monitor.right,
        tray.width(),
        tray.height(),
        crate::settings::taskbar_setting("TaskbarAl")
    );
    for s in &parts {
        sb.push_str(s);
        sb.push('\n');
    }
    sb
}
