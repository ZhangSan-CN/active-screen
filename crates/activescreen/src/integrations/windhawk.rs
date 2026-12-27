//! Windhawk integration: read mod state and trigger the two SYSTEM scheduled
//! tasks created by `windhawk-tasks.ps1` (tasks v5).

use crate::platform::registry::RegKey;
use crate::platform::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MODS_KEY: &str = r"SOFTWARE\Windhawk\Engine\Mods\";
const ALT_TAB_MOD_KEY: &str = r"SOFTWARE\Windhawk\Engine\Mods\alt-tab-per-monitor";
const MARK_KEY: &str = r"SOFTWARE\ActiveScreen\WindhawkOff";
const AS_KEY: &str = r"SOFTWARE\ActiveScreen";

const OUR_MODS: [&str; 4] = [
    "alt-tab-per-monitor",
    "task-view-on-cursor-monitor",
    "local@task-view-on-cursor-monitor",
    "secondary-monitor-pin",
];

struct AltTabCache {
    checked_at: u32,
    on: bool,
}

static ALT_TAB_CACHE: Mutex<AltTabCache> = Mutex::new(AltTabCache {
    checked_at: 0,
    on: false,
});
static CACHE_PRIMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn marked_off() -> Vec<String> {
    RegKey::open(HKEY_LOCAL_MACHINE, MARK_KEY, KEY_READ)
        .map(|k| k.value_names())
        .unwrap_or_default()
}

fn stopped_by_us() -> bool {
    RegKey::open(HKEY_LOCAL_MACHINE, AS_KEY, KEY_READ)
        .and_then(|k| k.get_dword("WindhawkStopped"))
        .map(|v| v != 0)
        .unwrap_or(false)
}

fn manual_by_us() -> bool {
    RegKey::open(HKEY_LOCAL_MACHINE, AS_KEY, KEY_READ)
        .and_then(|k| k.get_dword("WindhawkManual"))
        .map(|v| v != 0)
        .unwrap_or(false)
}

fn mod_on(id: &str) -> bool {
    let Some(k) = RegKey::open(HKEY_LOCAL_MACHINE, &format!("{MODS_KEY}{id}"), KEY_READ) else {
        return false;
    };
    let disabled = k.get_dword("Disabled");
    !matches!(disabled, Some(v) if v != 0)
}

pub fn apply_screens(multi: bool) {
    let result = std::panic::catch_unwind(|| {
        let windhawk_running = crate::platform::process::process_running("windhawk");
        if multi
            && (!marked_off().is_empty()
                || stopped_by_us()
                || (manual_by_us() && !windhawk_running))
        {
            run_task("Windhawk mods on");
        } else if !multi && (OUR_MODS.iter().any(|id| mod_on(id)) || windhawk_running) {
            run_task("Windhawk mods off");
        }
    });
    if result.is_err() {
        crate::logging::write("Windhawk: operation failed");
    }
    reset_alt_tab_cache();
}

pub fn reset_alt_tab_cache() {
    if let Ok(mut c) = ALT_TAB_CACHE.lock() {
        c.checked_at = tick_ms().wrapping_sub(60_000);
        c.on = false;
    }
    CACHE_PRIMED.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// True when the "Alt+Tab per monitor" mod is enabled (5 s cache). A mod
/// turned off by us for one screen counts as on: the "on" task brings it back.
pub fn alt_tab_mod_on() -> bool {
    let now = tick_ms();
    let cached = ALT_TAB_CACHE.lock().map(|c| c.on).unwrap_or(false);
    if CACHE_PRIMED.load(std::sync::atomic::Ordering::Relaxed) {
        let elapsed = ALT_TAB_CACHE
            .lock()
            .map(|c| now.wrapping_sub(c.checked_at))
            .unwrap_or(u32::MAX);
        if elapsed < 5000 {
            return cached;
        }
    }
    let on = match RegKey::open(HKEY_LOCAL_MACHINE, ALT_TAB_MOD_KEY, KEY_READ) {
        Some(k) => {
            let disabled = k.get_dword("Disabled");
            !matches!(disabled, Some(v) if v != 0)
                || marked_off().iter().any(|n| n == "alt-tab-per-monitor")
        }
        None => false,
    };
    if let Ok(mut c) = ALT_TAB_CACHE.lock() {
        c.checked_at = now;
        c.on = on;
    }
    CACHE_PRIMED.store(true, std::sync::atomic::Ordering::Relaxed);
    on
}

fn run_task(name: &str) {
    let name = name.to_string();
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let task = format!(r"\ActiveScreen\{name}");
        let child = Command::new("schtasks.exe")
            .arg("/run")
            .arg("/tn")
            .arg(&task)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        match child {
            Err(e) => crate::logging::write(&format!("Windhawk: {e}")),
            Ok(mut child) => {
                let start = Instant::now();
                let mut status = None;
                loop {
                    match child.try_wait() {
                        Ok(Some(s)) => {
                            status = Some(s);
                            break;
                        }
                        Ok(None) => {
                            if start.elapsed() > Duration::from_secs(10) {
                                let _ = child.kill();
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(25));
                        }
                        Err(_) => break,
                    }
                }
                let ok = status.map(|s| s.code() == Some(0)).unwrap_or(false);
                if ok {
                    crate::logging::write(&format!("Windhawk: ran \"{name}\""));
                } else {
                    crate::logging::write(&format!(
                        "Windhawk: \"{name}\" task missing (run setup.ps1 to add it)"
                    ));
                }
            }
        }
    });
}
