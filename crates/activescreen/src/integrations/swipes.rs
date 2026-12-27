//! Touchpad three-finger swipe preset handling (HKCU PrecisionTouchPad).

use crate::platform::registry::RegKey;
use crate::platform::*;
use activescreen_core::config::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";

pub fn apply(per_screen: bool) {
    let Some(k) = RegKey::open(HKEY_CURRENT_USER, KEY, KEY_READ | KEY_SET_VALUE) else {
        return; // no precision touchpad
    };
    let mut changed = set_pair(
        &k,
        "ThreeFingerLeft",
        "ThreeFingerLeftKeyParams",
        SWIPE_LEFT_KEYS,
        per_screen,
    );
    changed |= set_pair(
        &k,
        "ThreeFingerRight",
        "ThreeFingerRightKeyParams",
        SWIPE_RIGHT_KEYS,
        per_screen,
    );
    if changed && per_screen {
        if !k.value_exists("ThreeFingerUp") {
            k.set_dword("ThreeFingerUp", 2);
        }
        if !k.value_exists("ThreeFingerDown") {
            k.set_dword("ThreeFingerDown", 3);
        }
        k.set_dword("ThreeFingerSlideEnabled", SWIPE_CUSTOM_SHORTCUT as u32);
    }
    if !per_screen {
        changed |= restore_preset(&k);
    }
    if changed {
        let name = wide("PrecisionTouchPad");
        let mut result: usize = 0;
        // SAFETY: broadcast WM_SETTINGCHANGE; string pointer valid for the call.
        unsafe {
            SendMessageTimeoutW(
                0xFFFF,
                WM_SETTINGCHANGE,
                0,
                name.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                500,
                &mut result,
            );
        }
    }
}

fn set_pair(k: &RegKey, action: &str, keys_name: &str, keys: i32, per_screen: bool) -> bool {
    let a = k.get_dword(action).map(|v| v as i32);
    let p = k.get_dword(keys_name).map(|v| v as i32);
    let ownership = classify_swipe(a, p, keys);
    if ownership == SwipeOwnership::User {
        return false; // the user's own choice: leave it
    }
    match (per_screen, ownership) {
        (true, SwipeOwnership::Native) => {
            k.set_dword(keys_name, keys as u32);
            k.set_dword(action, SWIPE_CUSTOM_SHORTCUT as u32);
            true
        }
        (false, SwipeOwnership::Ours) => {
            k.set_dword(action, SWIPE_SWITCH_APPS as u32);
            true
        }
        _ => false,
    }
}

fn get_int(k: &RegKey, name: &str) -> i32 {
    k.get_dword(name).map(|v| v as i32).unwrap_or(-1)
}

/// Earlier versions left three-finger swipes on the "Custom" preset after
/// switching back; put Windows' preset itself back when every value matches.
fn restore_preset(k: &RegKey) -> bool {
    let snap = TouchpadSnapshot {
        slide_enabled: Some(get_int(k, "ThreeFingerSlideEnabled")),
        left: Some(get_int(k, "ThreeFingerLeft")),
        right: Some(get_int(k, "ThreeFingerRight")),
        up: Some(get_int(k, "ThreeFingerUp")),
        down: Some(get_int(k, "ThreeFingerDown")),
        left_keys: Some(get_int(k, "ThreeFingerLeftKeyParams")),
        right_keys: Some(get_int(k, "ThreeFingerRightKeyParams")),
    };
    if !snap.needs_restore() {
        return false;
    }
    k.set_dword("ThreeFingerSlideEnabled", 1);
    k.delete_value("ThreeFingerLeftKeyParams");
    k.delete_value("ThreeFingerRightKeyParams");
    true
}
