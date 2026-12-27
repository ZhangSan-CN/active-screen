//! Starts the Windows Start menu on a chosen monitor by clicking that
//! monitor's own taskbar Start button through UI Automation.
//!
//! Runs on its own MTA thread; keyboard-hook code never calls UIA.

use crate::platform;
use crate::platform::uia::{Element, Uia};
use crate::platform::*;
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

#[derive(Clone)]
struct KnownSpot {
    x: i32,
    layout: String,
}

pub struct StartLauncher {
    tx: Sender<HMONITOR>,
}

impl StartLauncher {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<HMONITOR>();
        let _ = std::thread::Builder::new()
            .name("StartLauncher".into())
            .spawn(move || launcher_thread(rx));
        Self { tx }
    }

    pub fn open_start_on(&self, monitor: HMONITOR) {
        let _ = self.tx.send(monitor);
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

fn launcher_thread(rx: mpsc::Receiver<HMONITOR>) {
    uia::co_initialize_mta();
    let Some(uia) = Uia::new() else {
        uia::co_uninitialize();
        return;
    };
    prewarm(&uia);

    let mut known: HashMap<HMONITOR, KnownSpot> = HashMap::new();
    while let Ok(monitor) = rx.recv() {
        if monitor == 0 {
            break;
        }
        open(&uia, monitor, &mut known);
    }
    drop(uia);
    uia::co_uninitialize();
}

fn prewarm(uia: &Uia) {
    let cls = wide("Shell_SecondaryTrayWnd");
    let mut h: HWND = 0;
    loop {
        // SAFETY: valid class string.
        h = unsafe { FindWindowExW(0, h, cls.as_ptr(), std::ptr::null()) };
        if h == 0 {
            break;
        }
        let host = platform::window::find_taskbar_uia_host(h);
        if let Some(root) = uia.element_from_handle(host) {
            let _ = uia.find_start_button(&root);
        }
    }
    for w in platform::window::enum_candidates() {
        let _ = crate::switcher::icons::exe_path_for(w);
    }
}

fn open(uia: &Uia, monitor: HMONITOR, known: &mut HashMap<HMONITOR, KnownSpot>) {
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
    let t = platform::monitor::window_rect(tray);
    let original = platform::monitor::cursor_pos();
    let uia_host = platform::window::find_taskbar_uia_host(tray);
    let Some(root) = uia.element_from_handle(uia_host) else {
        crate::logging::write(&format!(
            "Start button never appeared: normal Start ({} ms)",
            total.elapsed().as_millis()
        ));
        platform::input::send_plain_win_tap();
        return;
    };

    let bottom_docked =
        t.width() >= t.height() && t.top > (mi.rc_monitor.top + mi.rc_monitor.bottom) / 2;
    let hidden = t.bottom > mi.rc_monitor.bottom;
    let layout = if bottom_docked {
        Some(layout_string(monitor, &mi, &t))
    } else {
        None
    };

    let fast = hidden
        && bottom_docked
        && known
            .get(&monitor)
            .map(|s| Some(s.layout.clone()) == layout)
            .unwrap_or(false);
    let how: &str = if fast {
        let spot = known.get(&monitor).cloned().unwrap();
        quick_open(tray, &mi, spot.x, &original);
        "fast"
    } else {
        let Some(x) = careful_open(uia, tray, &root, monitor, &original) else {
            crate::logging::write(&format!(
                "Start button never appeared: normal Start ({} ms)",
                total.elapsed().as_millis()
            ));
            platform::input::send_plain_win_tap();
            return;
        };
        if bottom_docked {
            remember(known, monitor, x, layout.clone());
        }
        "careful"
    };

    // Did Start open? A mouse or touchpad moving at the wrong moment can stop
    // the taskbar sliding in, so check and try once more instead of making the
    // user press again.
    let result = opened(uia, tray, &root, &mi);
    if result == "open" {
        crate::logging::write(&format!(
            "Start opened ({}, {} ms)",
            how,
            total.elapsed().as_millis()
        ));
        return;
    }
    crate::logging::write(&format!(
        "Start did not open ({}: {}), retrying",
        how, result
    ));
    known.remove(&monitor);
    let original2 = platform::monitor::cursor_pos();
    let x2 = careful_open(uia, tray, &root, monitor, &original2);
    if let Some(x2) = x2 {
        if bottom_docked {
            remember(known, monitor, x2, layout.clone());
        }
    }
    let retry = if x2.is_some() {
        opened(uia, tray, &root, &mi)
    } else {
        "failed".to_string()
    };
    crate::logging::write(&format!(
        "retry {} ({} ms)",
        retry,
        total.elapsed().as_millis()
    ));
}

fn remember(
    known: &mut HashMap<HMONITOR, KnownSpot>,
    monitor: HMONITOR,
    x: i32,
    layout: Option<String>,
) {
    known.insert(
        monitor,
        KnownSpot {
            x,
            layout: layout.unwrap_or_default(),
        },
    );
}

/// Reveal the taskbar (holding the cursor on the edge so a moving mouse cannot
/// cancel it), then click the real Start button. Returns the button's x
/// (which may legitimately be negative on a monitor left of the primary one).
fn careful_open(
    uia: &Uia,
    tray: HWND,
    root: &Element,
    monitor: HMONITOR,
    original: &POINT,
) -> Option<i32> {
    let mut button = visible_start_button(uia, tray, root, monitor);
    if button.is_none() {
        let edge = reveal_point(tray, monitor);
        let start = Instant::now();
        while button.is_none() && start.elapsed() < Duration::from_millis(700) {
            platform::input::set_cursor_pos(edge.x, edge.y);
            std::thread::sleep(Duration::from_millis(10));
            button = visible_start_button(uia, tray, root, monitor);
        }
    }
    let Some(button) = button else {
        platform::input::set_cursor_pos(original.x, original.y);
        return None;
    };
    click_center(&button, original)
}

/// The XAML taskbar keeps its StartButton element in the UIA tree even while
/// the taskbar is slid off-screen; only report it once the taskbar is visible
/// on this monitor so the click lands on the real button.
fn visible_start_button(
    uia: &Uia,
    tray: HWND,
    root: &Element,
    monitor: HMONITOR,
) -> Option<Element> {
    let button = uia.find_start_button(root)?;
    let mi = platform::monitor::monitor_info(monitor)?;
    let tr = platform::monitor::window_rect(tray);
    if tr.bottom > mi.rc_monitor.bottom {
        return None;
    }
    Some(button)
}

fn click_center(button: &Element, restore: &POINT) -> Option<i32> {
    let r = button.bounding_rect()?;
    let x = (r.left as f64 + r.width() as f64 / 2.0) as i32;
    let y = (r.top as f64 + r.height() as f64 / 2.0) as i32;
    platform::input::set_cursor_pos(x, y);
    platform::input::send_mouse_click();
    std::thread::sleep(Duration::from_millis(10));
    platform::input::set_cursor_pos(restore.x, restore.y);
    Some(x)
}

/// Fast path: click the remembered spot as soon as the taskbar starts sliding in.
fn quick_open(tray: HWND, mi: &MONITORINFO, x: i32, original: &POINT) {
    let bottom = mi.rc_monitor.bottom;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        platform::input::set_cursor_pos(x, bottom - 1);
        let r = platform::monitor::window_rect(tray);
        if r.top <= bottom - 8 {
            break; // a sliver is visible: the button is under the cursor
        }
        std::thread::yield_now();
    }
    platform::input::set_cursor_pos(x, bottom - 3);
    platform::input::send_mouse_click();
    std::thread::sleep(Duration::from_millis(10));
    platform::input::set_cursor_pos(original.x, original.y);
}

/// While Start is open the taskbar stays up and hides its Start button from UI
/// Automation. Taskbar back down, or button visible and off, means Start did
/// not open.
fn opened(uia: &Uia, tray: HWND, root: &Element, mi: &MONITORINFO) -> String {
    let start = Instant::now();
    let mut last = String::from("unknown");
    while start.elapsed() < Duration::from_millis(450) {
        std::thread::sleep(Duration::from_millis(30));
        let r = platform::monitor::window_rect(tray);
        if r.bottom > mi.rc_monitor.bottom {
            last = "taskbar slid back".to_string();
            continue;
        }
        match uia.find_start_button(root) {
            None => return "open".to_string(),
            Some(b) => {
                if b.is_toggled_on() {
                    return "open".to_string();
                }
                last = "button off".to_string();
            }
        }
    }
    last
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
