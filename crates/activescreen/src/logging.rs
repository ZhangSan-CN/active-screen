//! Short plain-text log at `%LOCALAPPDATA%\ActiveScreen\activescreen.log`,
//! rotated to keep it under 64 KB (same format as the C# version).

use crate::platform::*;
use activescreen_core::log_rotate::{rotate_lines, should_rotate};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static GATE: Mutex<()> = Mutex::new(());

fn log_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("ActiveScreen"))
}

fn timestamp() -> String {
    let mut st = SYSTEMTIME::default();
    // SAFETY: out pointer valid.
    unsafe {
        GetLocalTime(&mut st);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.year, st.month, st.day, st.hour, st.minute, st.second, st.milliseconds
    )
}

pub fn write(line: &str) {
    let Ok(_guard) = GATE.lock() else {
        return;
    };
    let Some(dir) = log_dir() else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("activescreen.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if should_rotate(meta.len()) {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let rotated = rotate_lines(&content);
                let _ = std::fs::write(&path, rotated);
            }
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = write!(f, "{}  {}\r\n", timestamp(), line);
    }
}
