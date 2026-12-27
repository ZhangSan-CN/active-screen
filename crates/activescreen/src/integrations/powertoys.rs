//! PowerToys FancyZones lifecycle: start PowerToys with two screens when
//! FancyZones is on, and close it again on one screen only if we started it.

use crate::platform::*;
use crate::settings;
use activescreen_core::config::POWERTOYS_STARTED_BY_US;

const ID_CLOSE_MENU_COMMAND: usize = 40001;

fn exe_path() -> Option<String> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let candidates = [
        std::path::PathBuf::from(&local).join(r"PowerToys\PowerToys.exe"),
        std::path::PathBuf::from(std::env::var_os("ProgramFiles")?)
            .join(r"PowerToys\PowerToys.exe"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
}

fn running() -> bool {
    crate::platform::process::process_running("PowerToys")
}

/// Same test as the C# regex `"FancyZones"\s*:\s*true` on PowerToys' settings.json.
fn fancy_zones_on() -> bool {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return false;
    };
    let file = std::path::PathBuf::from(local).join(r"Microsoft\PowerToys\settings.json");
    let Ok(json) = std::fs::read_to_string(file) else {
        return false;
    };
    matches_fancy_zones_true(&json)
}

fn matches_fancy_zones_true(json: &str) -> bool {
    let needle = "\"FancyZones\"";
    let mut rest = json;
    while let Some(pos) = rest.find(needle) {
        let mut after = &rest[pos + needle.len()..];
        after = after.trim_start_matches(|c: char| c.is_whitespace());
        if let Some(stripped) = after.strip_prefix(':') {
            after = stripped.trim_start_matches(|c: char| c.is_whitespace());
            if after.starts_with("true") {
                return true;
            }
        }
        rest = &rest[pos + needle.len()..];
    }
    false
}

pub fn apply_screens(multi: bool) {
    let outcome = if multi {
        start_if_needed()
    } else {
        close_if_ours()
    };
    if let Err(msg) = outcome {
        crate::logging::write(&format!("PowerToys: {msg}"));
    }
}

fn start_if_needed() -> Result<(), String> {
    let Some(exe) = exe_path() else {
        return Ok(());
    };
    if running() || !fancy_zones_on() {
        return Ok(());
    }
    let file_w = wide(&exe);
    let dir = std::path::Path::new(&exe)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir_w = wide(&dir);
    // SAFETY: strings are NUL-terminated and valid for the call.
    let result = unsafe {
        ShellExecuteW(
            0,
            std::ptr::null(),
            file_w.as_ptr(),
            std::ptr::null(),
            dir_w.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    if result <= 32 {
        return Err("could not start PowerToys".to_string());
    }
    settings::set(POWERTOYS_STARTED_BY_US, true);
    crate::logging::write("PowerToys: started (two screens)");
    Ok(())
}

fn close_if_ours() -> Result<(), String> {
    if !settings::get(POWERTOYS_STARTED_BY_US, false) {
        return Ok(());
    }
    settings::set(POWERTOYS_STARTED_BY_US, false);
    let cls = wide("PToyTrayIconWindow");
    let title = wide("PToyTrayIconWindow");
    // SAFETY: valid strings for the call.
    let tray = unsafe { FindWindowW(cls.as_ptr(), title.as_ptr()) };
    if tray != 0 {
        // SAFETY: best-effort PostMessage to the PowerToys tray window.
        unsafe {
            PostMessageW(tray, WM_COMMAND, ID_CLOSE_MENU_COMMAND, 0);
        }
        crate::logging::write("PowerToys: closed (one screen)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::matches_fancy_zones_true;

    #[test]
    fn fancy_zones_regex_equivalent() {
        assert!(matches_fancy_zones_true(r#"{"FancyZones": true, "x": 1}"#));
        assert!(matches_fancy_zones_true("{\"FancyZones\"\n:\ttrue}"));
        assert!(!matches_fancy_zones_true(r#"{"FancyZones": false}"#));
        assert!(!matches_fancy_zones_true(r#"{"Other": true}"#));
        assert!(!matches_fancy_zones_true("{}"));
    }
}
