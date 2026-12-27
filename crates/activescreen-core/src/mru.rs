//! Most-recently-used window ordering, mirroring Windows' own Alt+Tab list.

use std::collections::HashMap;

pub const MAX_TRACKED: usize = 2000;

/// Orders the z-ordered candidate list by recency: windows with a recorded
/// activation come first (most recent first), the rest keep z-order.
/// `foreground` (the root of the foreground window) is touched first so it is
/// always first whenever it is a candidate.
pub fn order_candidates(
    z_order: &[isize],
    last_active: &mut HashMap<isize, i64>,
    counter: &mut i64,
    foreground: Option<isize>,
) -> Vec<isize> {
    if let Some(fg) = foreground {
        if z_order.contains(&fg) {
            touch(last_active, counter, fg);
        }
    }
    let z_index: HashMap<isize, usize> = z_order.iter().enumerate().map(|(i, &h)| (h, i)).collect();
    let mut out = z_order.to_vec();
    out.sort_by(|&a, &b| {
        let ta = last_active.get(&a).copied();
        let tb = last_active.get(&b).copied();
        match (ta, tb) {
            (Some(x), Some(y)) => y.cmp(&x),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => z_index[&a].cmp(&z_index[&b]),
        }
    });
    out
}

/// Records `h` as the most recently used window.
pub fn touch(last_active: &mut HashMap<isize, i64>, counter: &mut i64, h: isize) {
    if h != 0 {
        *counter += 1;
        last_active.insert(h, *counter);
    }
}

/// Records a foreground activation; returns true when the table should be pruned.
pub fn record_foreground(
    last_active: &mut HashMap<isize, i64>,
    counter: &mut i64,
    h: isize,
) -> bool {
    if h == 0 {
        return false;
    }
    touch(last_active, counter, h);
    last_active.len() > MAX_TRACKED
}

/// Seeds the table from a z-order list (bottom-most gets the smallest stamp),
/// so the very first Alt+Tab already has the right order.
pub fn seed_from_z_order(
    last_active: &mut HashMap<isize, i64>,
    counter: &mut i64,
    z_order: &[isize],
) {
    for &h in z_order.iter().rev() {
        touch(last_active, counter, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreground_always_first_even_if_stale() {
        let mut last = HashMap::new();
        let mut counter = 100;
        last.insert(10, 100);
        last.insert(20, 50);
        let out = order_candidates(&[10, 20, 30], &mut last, &mut counter, Some(20));
        assert_eq!(out, vec![20, 10, 30]);
        assert_eq!(last[&20], 101);
    }

    #[test]
    fn unknown_windows_keep_z_order() {
        let mut last = HashMap::new();
        let mut counter = 0;
        let out = order_candidates(&[1, 2, 3], &mut last, &mut counter, None);
        assert_eq!(out, vec![1, 2, 3]);
    }

    #[test]
    fn seed_gives_topmost_window_latest_stamp() {
        let mut last = HashMap::new();
        let mut counter = 0;
        seed_from_z_order(&mut last, &mut counter, &[1, 2, 3]);
        assert!(last[&1] > last[&2] && last[&2] > last[&3]);
        let out = order_candidates(&[1, 2, 3], &mut last, &mut counter, None);
        assert_eq!(out, vec![1, 2, 3]);
    }

    #[test]
    fn prune_threshold_is_2000() {
        let mut last = HashMap::new();
        let mut counter = 0;
        for i in 1..=MAX_TRACKED {
            assert!(!record_foreground(&mut last, &mut counter, i as isize));
        }
        assert!(record_foreground(&mut last, &mut counter, 99999));
        assert!(!record_foreground(&mut last, &mut counter, 0));
    }
}
