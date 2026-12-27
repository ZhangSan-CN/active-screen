//! Window text, class names, z-order and activation helpers.

use super::*;

pub fn get_title(hwnd: HWND) -> Vec<u16> {
    let mut buf = [0u16; 512];
    if hwnd == 0 {
        return vec![0];
    }
    // SAFETY: buffer is valid for its stated length.
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let n = n.clamp(0, buf.len() as i32 - 1) as usize;
    buf[n] = 0;
    buf[..=n].to_vec()
}

pub fn get_title_string(hwnd: HWND) -> String {
    from_wide(&get_title(hwnd))
}

pub fn get_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    if hwnd == 0 {
        return String::new();
    }
    // SAFETY: buffer valid.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let n = n.clamp(0, buf.len() as i32 - 1) as usize;
    from_wide(&buf[..n])
}

pub fn foreground_window() -> HWND {
    // SAFETY: no preconditions.
    unsafe { GetForegroundWindow() }
}

pub fn root_ancestor(hwnd: HWND) -> HWND {
    if hwnd == 0 {
        return 0;
    }
    // SAFETY: any handle accepted.
    unsafe { GetAncestor(hwnd, GA_ROOT) }
}

pub fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: out pointer valid.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid
}

pub fn ex_style(hwnd: HWND) -> i32 {
    if hwnd == 0 {
        return 0;
    }
    // SAFETY: read-only query.
    unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) }
}

pub fn find_window_ex(parent: HWND, after: HWND, class: &str, title: Option<&str>) -> HWND {
    let cls = wide(class);
    let title_w = title.map(wide);
    // SAFETY: pointers valid for the call.
    unsafe {
        FindWindowExW(
            parent,
            after,
            cls.as_ptr(),
            title_w.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
        )
    }
}

pub fn find_window(class: &str, title: &str) -> HWND {
    let cls = wide(class);
    let title_w = wide(title);
    // SAFETY: pointers valid for the call.
    unsafe { FindWindowW(cls.as_ptr(), title_w.as_ptr()) }
}

pub fn is_window(hwnd: HWND) -> bool {
    if hwnd == 0 {
        return false;
    }
    // SAFETY: no side effects.
    unsafe { IsWindow(hwnd) != 0 }
}

pub fn is_iconic(hwnd: HWND) -> bool {
    // SAFETY: no side effects.
    unsafe { IsIconic(hwnd) != 0 }
}

pub fn is_visible(hwnd: HWND) -> bool {
    // SAFETY: no side effects.
    unsafe { IsWindowVisible(hwnd) != 0 }
}

/// Enumerates top-level windows that Alt+Tab would show, in z-order.
pub fn enum_candidates() -> Vec<HWND> {
    // The callback has no user data; collect through a thread-local.
    thread_local! {
        static BUF: std::cell::RefCell<Vec<HWND>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    BUF.with(|b| b.borrow_mut().clear());

    unsafe extern "system" fn cb(hwnd: HWND, _l: isize) -> i32 {
        // SAFETY: called synchronously on this thread by EnumWindows below.
        let keep = unsafe {
            (|| -> bool {
                if IsWindowVisible(hwnd) == 0 {
                    return false;
                }
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let app_window = (ex & WS_EX_APPWINDOW as i32) != 0;
                if !app_window && (ex & ((WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as i32)) != 0 {
                    return false;
                }
                if !app_window && GetWindow(hwnd, GW_OWNER) != 0 {
                    return false;
                }
                let mut cloaked = 0i32;
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    &mut cloaked as *mut i32 as *mut c_void,
                    4,
                ) == 0
                    && cloaked != 0
                {
                    return false;
                }
                if GetWindowTextLengthW(hwnd) == 0 {
                    return false;
                }
                let pid = {
                    let mut p = 0u32;
                    GetWindowThreadProcessId(hwnd, &mut p);
                    p
                };
                if pid == std::process::id() {
                    return false;
                }
                let mut cls = [0u16; 128];
                let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
                let cls_name = from_wide(&cls[..n.clamp(0, 127) as usize]);
                if matches!(
                    cls_name.as_str(),
                    "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
                ) {
                    return false;
                }
                if IsIconic(hwnd) == 0 {
                    let mut r = RECT::default();
                    if GetWindowRect(hwnd, &mut r) == 0 {
                        return false;
                    }
                    if r.right - r.left <= 1 || r.bottom - r.top <= 1 {
                        return false;
                    }
                }
                true
            })()
        };
        if keep {
            BUF.with(|b| b.borrow_mut().push(hwnd));
        }
        1
    }

    // SAFETY: callback runs synchronously; EnumWindows accepts null lParam.
    unsafe {
        EnumWindows(cb, 0);
    }
    BUF.with(|b| b.borrow().clone())
}

/// Windows 11 taskbar XAML content host inside Shell_TrayWnd /
/// Shell_SecondaryTrayWnd. The Start button's UI Automation tree lives under
/// this child window, not directly under the taskbar window itself.
pub fn find_taskbar_uia_host(tray: HWND) -> HWND {
    if tray == 0 {
        return 0;
    }
    let child = find_window_ex(
        tray,
        0,
        "Windows.UI.Composition.DesktopWindowContentBridge",
        None,
    );
    if child == 0 {
        tray // older / classic taskbar: search the taskbar itself
    } else {
        child
    }
}
