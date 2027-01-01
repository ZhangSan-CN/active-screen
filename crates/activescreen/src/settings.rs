//! HKCU settings, autostart entry and Explorer taskbar DWORD reads.

use crate::platform::registry::RegKey;
use crate::platform::*;

const KEY: &str = r"Software\ActiveScreen";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "ActiveScreen";
const ADVANCED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

pub fn get(name: &str, fallback: bool) -> bool {
    RegKey::open(HKEY_CURRENT_USER, KEY, KEY_READ)
        .and_then(|k| k.get_dword(name))
        .map(|v| v != 0)
        .unwrap_or(fallback)
}

pub fn set(name: &str, value: bool) {
    if let Some(k) = RegKey::create(HKEY_CURRENT_USER, KEY, KEY_SET_VALUE) {
        k.set_dword(name, u32::from(value));
    }
}

/// Executable path from a Run value: `"C:\path with space\app.exe" -arg` → path.
fn autostart_target(command: &str) -> String {
    let s = command.trim();
    if let Some(rest) = s.strip_prefix('"') {
        match rest.find('"') {
            Some(i) => rest[..i].to_string(),
            None => rest.to_string(),
        }
    } else {
        let lower = s.to_ascii_lowercase();
        match lower.find(".exe") {
            Some(i) => s[..i + 4].to_string(),
            None => s.to_string(),
        }
    }
}

fn autostart_target_exists(command: &str) -> bool {
    let target = autostart_target(command);
    !target.is_empty() && std::path::Path::new(&target).exists()
}

/// The Run entry is only counted as "on" when the exe it points at still
/// exists; the entry written from a downloaded exe goes stale if that copy is
/// moved or deleted, and Windows then starts nothing at sign-in.
pub fn is_autostart() -> bool {
    RegKey::open(HKEY_CURRENT_USER, RUN_KEY, KEY_READ)
        .and_then(|k| k.get_string(APP_NAME))
        .map(|cmd| autostart_target_exists(&cmd))
        .unwrap_or(false)
}

fn autostart_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.to_string_lossy()))
}

pub fn set_autostart(on: bool) {
    if let Some(k) = RegKey::create(HKEY_CURRENT_USER, RUN_KEY, KEY_SET_VALUE) {
        if on {
            if let Some(cmd) = autostart_command() {
                k.set_string(APP_NAME, &cmd);
            }
        } else {
            k.delete_value(APP_NAME);
        }
    }
}

/// Rewrites a Run entry whose exe no longer exists so autostart works again.
/// Returns true when a stale entry was repaired.
pub fn repair_autostart() -> bool {
    let Some(cmd) =
        RegKey::open(HKEY_CURRENT_USER, RUN_KEY, KEY_READ).and_then(|k| k.get_string(APP_NAME))
    else {
        return false;
    };
    if autostart_target_exists(&cmd) {
        return false;
    }
    let Some(fixed) = autostart_command() else {
        return false;
    };
    RegKey::create(HKEY_CURRENT_USER, RUN_KEY, KEY_SET_VALUE)
        .map(|k| k.set_string(APP_NAME, &fixed))
        .unwrap_or(false)
}

/// DWORD under `HKCU\...\Explorer\Advanced`, 0 when missing.
pub fn taskbar_setting(name: &str) -> i32 {
    RegKey::open(HKEY_CURRENT_USER, ADVANCED_KEY, KEY_READ)
        .and_then(|k| k.get_dword(name))
        .map(|v| v as i32)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::autostart_target;

    #[test]
    fn parses_quoted_and_bare_run_values() {
        assert_eq!(
            autostart_target(r#""C:\Program Files\ActiveScreen.exe" --min"#),
            r"C:\Program Files\ActiveScreen.exe"
        );
        assert_eq!(
            autostart_target(r"C:\Tools\ActiveScreen.exe -x"),
            r"C:\Tools\ActiveScreen.exe"
        );
        assert_eq!(
            autostart_target(r"C:\Tools\ActiveScreen.exe"),
            r"C:\Tools\ActiveScreen.exe"
        );
        assert_eq!(autostart_target("  "), "");
    }
}
