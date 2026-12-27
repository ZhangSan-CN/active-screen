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

pub fn is_autostart() -> bool {
    RegKey::open(HKEY_CURRENT_USER, RUN_KEY, KEY_READ)
        .map(|k| k.value_exists(APP_NAME))
        .unwrap_or(false)
}

pub fn set_autostart(on: bool) {
    if let Some(k) = RegKey::create(HKEY_CURRENT_USER, RUN_KEY, KEY_SET_VALUE) {
        if on {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            k.set_string(APP_NAME, &format!("\"{exe}\""));
        } else {
            k.delete_value(APP_NAME);
        }
    }
}

/// DWORD under `HKCU\...\Explorer\Advanced`, 0 when missing.
pub fn taskbar_setting(name: &str) -> i32 {
    RegKey::open(HKEY_CURRENT_USER, ADVANCED_KEY, KEY_READ)
        .and_then(|k| k.get_dword(name))
        .map(|v| v as i32)
        .unwrap_or(0)
}
