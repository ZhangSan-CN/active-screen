//! Process queries: image path, elevation and "is a process with this name running".

use super::*;

pub fn process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: returns a handle we close below or 0.
    let p = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if p == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: valid handle and buffer; size in/out.
    let ok = unsafe { QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut size) };
    // SAFETY: handle closed exactly once.
    unsafe {
        CloseHandle(p);
    }
    if ok != 0 {
        Some(from_wide(&buf[..size as usize]))
    } else {
        None
    }
}

/// True when the process runs elevated (or we cannot tell, which means it is
/// protected): same fail-safe as the C# `IsProcessElevated`.
pub fn is_process_elevated(pid: u32) -> bool {
    if pid == 0 {
        return true;
    }
    // SAFETY: handle closed below.
    let p = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if p == 0 {
        return true;
    }
    let mut token: HANDLE = 0;
    // SAFETY: out pointer valid.
    let ok = unsafe { OpenProcessToken(p, TOKEN_QUERY, &mut token) };
    if ok == 0 || token == 0 {
        // SAFETY: close process handle.
        unsafe {
            CloseHandle(p);
        }
        return true;
    }
    let mut elevation: u32 = 0;
    let mut ret_len = 0u32;
    // SAFETY: buffer size matches TOKEN_ELEVATION (DWORD).
    let ok = unsafe {
        GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            &mut elevation as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
            &mut ret_len,
        )
    };
    // SAFETY: close both handles exactly once.
    unsafe {
        CloseHandle(token);
        CloseHandle(p);
    }
    if ok == 0 { true } else { elevation != 0 }
}

/// True when any running process has this executable name (with or without `.exe`).
pub fn process_running(name: &str) -> bool {
    let target = if name.to_ascii_lowercase().ends_with(".exe") {
        name.to_ascii_lowercase()
    } else {
        format!("{}.exe", name.to_ascii_lowercase())
    };
    // SAFETY: snapshot handle closed below.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == 0 || snap == -1 {
        return false;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dw_size = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut found = false;
    // SAFETY: entry.dw_size initialized.
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let exe = from_wide(&entry.sz_exe_file).to_ascii_lowercase();
        if exe == target {
            found = true;
            break;
        }
        // SAFETY: same initialized entry reused.
        ok = unsafe { Process32NextW(snap, &mut entry) };
    }
    // SAFETY: snapshot handle closed exactly once.
    unsafe {
        CloseHandle(snap);
    }
    found
}

pub fn current_pid() -> u32 {
    std::process::id()
}

pub fn image_file_name_lower(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase()
}
