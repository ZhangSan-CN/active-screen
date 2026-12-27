//! Log rotation policy: keep `activescreen.log` under 64 KB by dropping the
//! first half of its lines when it grows past the limit.

pub const MAX_LOG_BYTES: u64 = 64 * 1024;

/// True when the existing file must be truncated before appending.
pub fn should_rotate(current_len: u64) -> bool {
    current_len > MAX_LOG_BYTES
}

/// Drops the first `len / 2` lines, keeping the second half (as C# `Skip(all.Length / 2)`).
pub fn rotate_lines(content: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let keep = &lines[lines.len() / 2..];
    let mut out = String::new();
    for l in keep {
        out.push_str(l);
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_is_inclusive() {
        assert!(!should_rotate(0));
        assert!(!should_rotate(MAX_LOG_BYTES));
        assert!(should_rotate(MAX_LOG_BYTES + 1));
    }

    #[test]
    fn rotation_keeps_second_half() {
        let content = "a\r\nb\r\nc\r\nd\r\ne\r\n";
        // 5 lines -> skip 2 -> c, d, e
        assert_eq!(rotate_lines(content), "c\r\nd\r\ne\r\n");
    }

    #[test]
    fn rotation_of_single_line_keeps_it() {
        assert_eq!(rotate_lines("only\r\n"), "only\r\n");
    }
}
