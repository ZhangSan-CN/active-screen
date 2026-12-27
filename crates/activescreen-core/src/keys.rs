//! Virtual-key constants, the fixed swallowed-key table and the elevated
//! foreground cache policy. Pure data, no platform calls.

pub const VK_TAB: u16 = 0x09;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_LCONTROL: u16 = 0xA2;
pub const VK_RCONTROL: u16 = 0xA3;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;
/// Unassigned virtual key used as the masking key.
pub const VK_MASK: u16 = 0xE8;

/// Tags every input this program injects (`dwExtraInfo`).
pub const MARKER: usize = 0x4143_5453;

/// True for the modifier keys that never count as the "combo key" of a Win press.
pub fn is_modifier(vk: u16) -> bool {
    matches!(
        vk,
        VK_SHIFT
            | VK_CONTROL
            | VK_MENU
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_LMENU
            | VK_RMENU
    )
}

pub fn is_win(vk: u16) -> bool {
    vk == VK_LWIN || vk == VK_RWIN
}

/// Fixed-capacity set of keys whose key-down was swallowed and whose key-up
/// must also be swallowed. Never allocates: safe to use inside the hook.
#[derive(Clone, Debug, Default)]
pub struct SwallowedKeys {
    slots: [u16; 8],
    len: usize,
}

impl SwallowedKeys {
    pub fn insert(&mut self, vk: u16) {
        if self.contains(vk) {
            return;
        }
        if self.len < self.slots.len() {
            self.slots[self.len] = vk;
            self.len += 1;
        } else {
            // Full: drop the oldest entry rather than blocking the keyboard hook.
            self.slots.copy_within(1.., 0);
            self.slots[self.len - 1] = vk;
        }
    }

    pub fn remove(&mut self, vk: u16) -> bool {
        if let Some(pos) = self.slots[..self.len].iter().position(|&k| k == vk) {
            self.slots.copy_within(pos + 1..self.len, pos);
            self.len -= 1;
            true
        } else {
            false
        }
    }

    pub fn contains(&self, vk: u16) -> bool {
        self.slots[..self.len].contains(&vk)
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Short-lived cache of "is this process elevated?" answers, keyed by PID.
/// A PID that cannot be inspected is treated as elevated (fail safe).
#[derive(Clone, Debug, Default)]
pub struct ElevatedCache {
    entries: std::collections::HashMap<u32, bool>,
    cleared_at_ms: u32,
    primed: bool,
}

pub const ELEVATED_CACHE_TTL_MS: u32 = 60_000;

impl ElevatedCache {
    pub fn new(now_ms: u32) -> Self {
        Self {
            entries: std::collections::HashMap::new(),
            cleared_at_ms: now_ms,
            primed: true,
        }
    }

    /// Returns the cached answer, if any, for `pid`. The caller is expected to
    /// have called [`ElevatedCache::expire`] with the current tick first.
    pub fn get(&self, pid: u32) -> Option<bool> {
        self.entries.get(&pid).copied()
    }

    pub fn insert(&mut self, pid: u32, elevated: bool) {
        self.entries.insert(pid, elevated);
    }

    /// Clears the map once the 60 s window has elapsed (same as the C# field).
    pub fn expire(&mut self, now_ms: u32) {
        if !self.primed || now_ms.wrapping_sub(self.cleared_at_ms) > ELEVATED_CACHE_TTL_MS {
            self.entries.clear();
            self.cleared_at_ms = now_ms;
            self.primed = true;
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swallowed_keys_pair_down_and_up() {
        let mut s = SwallowedKeys::default();
        assert!(!s.remove(VK_TAB));
        s.insert(VK_TAB);
        assert!(s.contains(VK_TAB));
        assert!(s.remove(VK_TAB));
        assert!(!s.contains(VK_TAB));
        assert!(s.is_empty());
    }

    #[test]
    fn swallowed_keys_bounded_at_eight() {
        let mut s = SwallowedKeys::default();
        for i in 1..=10u16 {
            s.insert(i);
        }
        assert_eq!(s.len(), 8);
        assert!(!s.contains(1));
        assert!(!s.contains(2));
        assert!(s.contains(10));
    }

    #[test]
    fn modifiers_are_not_combos() {
        assert!(is_modifier(VK_LCONTROL));
        assert!(is_modifier(VK_SHIFT));
        assert!(!is_modifier(VK_TAB));
        assert!(is_win(VK_RWIN));
    }

    #[test]
    fn elevated_cache_expires_after_60s() {
        let mut c = ElevatedCache::new(100_000);
        c.insert(42, true);
        c.expire(159_999);
        assert_eq!(c.get(42), Some(true));
        c.expire(160_001);
        assert_eq!(c.get(42), None);
        assert!(c.is_empty());
    }
}
