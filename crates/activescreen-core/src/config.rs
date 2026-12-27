//! Settings names/defaults and the three-state touchpad preset classification.

/// Registry value names under `HKCU\Software\ActiveScreen`.
pub const START_FOLLOWS_CURSOR: &str = "StartFollowsCursor";
pub const PER_SCREEN_ALT_TAB: &str = "PerScreenAltTab";
pub const SWIPE_SHORTCUTS: &str = "SwipeShortcuts";
pub const POWERTOYS_STARTED_BY_US: &str = "PowerToysStartedByUs";

/// Windows' "Switch apps and show desktop" choice.
pub const SWIPE_SWITCH_APPS: i32 = 1;
/// The "Custom" choice the program writes for per-screen swipes.
pub const SWIPE_CUSTOM_SHORTCUT: i32 = 65535;
/// `KeyParams` encoding: `(VK << 16) | 0x15` (Ctrl+Win+Alt+arrow).
pub const SWIPE_LEFT_KEYS: i32 = (0x25 << 16) | 0x15;
pub const SWIPE_RIGHT_KEYS: i32 = (0x27 << 16) | 0x15;

/// What we are allowed to do with a touchpad registry pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeOwnership {
    /// Windows default (or absent): may be switched to our shortcut.
    Native,
    /// Our own shortcut (Custom + exact key params): may be restored.
    Ours,
    /// Anything else: the user's own choice, never touch it.
    User,
}

pub fn classify_swipe(action: Option<i32>, key_params: Option<i32>, keys: i32) -> SwipeOwnership {
    let is_native = action.is_none() || action == Some(SWIPE_SWITCH_APPS);
    let is_ours = action == Some(SWIPE_CUSTOM_SHORTCUT) && key_params == Some(keys);
    if is_native {
        SwipeOwnership::Native
    } else if is_ours {
        SwipeOwnership::Ours
    } else {
        SwipeOwnership::User
    }
}

/// A snapshot of an older version's leftover "Custom" preset that actually
/// encodes Windows' default "Switch apps and show desktop".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchpadSnapshot {
    pub slide_enabled: Option<i32>,
    pub left: Option<i32>,
    pub right: Option<i32>,
    pub up: Option<i32>,
    pub down: Option<i32>,
    pub left_keys: Option<i32>,
    pub right_keys: Option<i32>,
}

impl TouchpadSnapshot {
    pub fn needs_restore(&self) -> bool {
        self.slide_enabled == Some(SWIPE_CUSTOM_SHORTCUT)
            && self.left == Some(SWIPE_SWITCH_APPS)
            && self.right == Some(SWIPE_SWITCH_APPS)
            && self.up == Some(2)
            && self.down == Some(3)
            && self.left_keys == Some(SWIPE_LEFT_KEYS)
            && self.right_keys == Some(SWIPE_RIGHT_KEYS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_baseline() {
        // true / true / false / false mirrored by the tray menu.
        assert_eq!(SWIPE_SWITCH_APPS, 1);
        assert_eq!(SWIPE_CUSTOM_SHORTCUT, 65535);
        assert_eq!(SWIPE_LEFT_KEYS, (0x25 << 16) | 0x15);
        assert_eq!(SWIPE_RIGHT_KEYS, (0x27 << 16) | 0x15);
    }

    #[test]
    fn swipe_classification_is_three_state() {
        assert_eq!(
            classify_swipe(None, None, SWIPE_LEFT_KEYS),
            SwipeOwnership::Native
        );
        assert_eq!(
            classify_swipe(Some(1), None, SWIPE_LEFT_KEYS),
            SwipeOwnership::Native
        );
        assert_eq!(
            classify_swipe(Some(65535), Some(SWIPE_LEFT_KEYS), SWIPE_LEFT_KEYS),
            SwipeOwnership::Ours
        );
        // Custom, but another shortcut: user's own, leave alone.
        assert_eq!(
            classify_swipe(Some(65535), Some(0x1234), SWIPE_LEFT_KEYS),
            SwipeOwnership::User
        );
        assert_eq!(
            classify_swipe(Some(2), Some(SWIPE_LEFT_KEYS), SWIPE_LEFT_KEYS),
            SwipeOwnership::User
        );
    }

    #[test]
    fn leftover_preset_restore_matches_all_seven_values() {
        let good = TouchpadSnapshot {
            slide_enabled: Some(65535),
            left: Some(1),
            right: Some(1),
            up: Some(2),
            down: Some(3),
            left_keys: Some(SWIPE_LEFT_KEYS),
            right_keys: Some(SWIPE_RIGHT_KEYS),
        };
        assert!(good.needs_restore());
        let mut bad = good;
        bad.left_keys = Some(SWIPE_RIGHT_KEYS);
        assert!(!bad.needs_restore());
        let mut missing = good;
        missing.down = None;
        assert!(!missing.needs_restore());
    }
}
