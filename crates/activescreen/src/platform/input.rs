//! Synthetic input, cursor and window activation helpers.
//! Every injected `INPUT` carries the `MARKER` (`0x41435453`).

use super::window::{foreground_window, is_iconic, is_window};
use super::*;
use activescreen_core::keys::{MARKER, VK_ESCAPE, VK_LWIN, VK_MASK, VK_RWIN};

pub fn key_down(vk: u16) -> bool {
    // SAFETY: no preconditions.
    unsafe { (GetAsyncKeyState(vk as i32) & 0x8000u16 as i16) != 0 }
}

fn send_inputs(inputs: &[INPUT]) -> u32 {
    // SAFETY: slice pointer valid for the length; size matches the struct.
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    }
}

/// Right after a Win tap, injects the unused mask key and the Win key-up so
/// Windows does not open Start on the primary screen.
pub fn send_masked_up(vk: u16) {
    let inputs = [
        INPUT::key(VK_MASK, 0, MARKER),
        INPUT::key(VK_MASK, KEYEVENTF_KEYUP, MARKER),
        INPUT::key(vk, KEYEVENTF_KEYUP, MARKER),
    ];
    send_inputs(&inputs);
}

/// A plain, marked Win tap used as a fallback when no taskbar can be used.
pub fn send_plain_win_tap() {
    let inputs = [
        INPUT::key(VK_LWIN, 0, MARKER),
        INPUT::key(VK_LWIN, KEYEVENTF_KEYUP, MARKER),
    ];
    send_inputs(&inputs);
}

/// Marked left-button click at the current cursor position.
pub fn send_mouse_click() {
    let inputs = [
        INPUT::mouse(MOUSEEVENTF_LEFTDOWN, MARKER),
        INPUT::mouse(MOUSEEVENTF_LEFTUP, MARKER),
    ];
    send_inputs(&inputs);
}

/// Marked Escape tap: dismisses the Start / search pane.
pub fn send_escape() {
    let inputs = [
        INPUT::key(VK_ESCAPE, 0, MARKER),
        INPUT::key(VK_ESCAPE, KEYEVENTF_KEYUP, MARKER),
    ];
    send_inputs(&inputs);
}

/// Marked Alt down, Tab tap, Alt up, sent after swipe modifiers are released.
pub fn send_native_alt_tab() {
    let inputs = [
        INPUT::key(0xA4, 0, MARKER),
        INPUT::key(0x09, 0, MARKER),
        INPUT::key(0x09, KEYEVENTF_KEYUP, MARKER),
        INPUT::key(0xA4, KEYEVENTF_KEYUP, MARKER),
    ];
    send_inputs(&inputs);
}

pub fn set_cursor_pos(x: i32, y: i32) {
    // SAFETY: no preconditions.
    unsafe {
        SetCursorPos(x, y);
    }
}

/// Brings `hwnd` to the foreground the same way the C# `Switcher.Activate` does.
pub fn activate_window(hwnd: HWND) {
    if !is_window(hwnd) {
        return;
    }
    // An input event from this process lets Windows hand it the right to switch windows.
    let inputs = [
        INPUT::key(VK_MASK, 0, MARKER),
        INPUT::key(VK_MASK, KEYEVENTF_KEYUP, MARKER),
    ];
    send_inputs(&inputs);

    if is_iconic(hwnd) {
        // SAFETY: valid window handle.
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
        }
    }
    // SAFETY: valid handle.
    unsafe {
        SetForegroundWindow(hwnd);
    }
    if foreground_window() == hwnd {
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let mut dummy = 0u32;
    // SAFETY: out pointer valid.
    let fg_thread = unsafe { GetWindowThreadProcessId(fg, &mut dummy) };
    // SAFETY: no preconditions.
    let me = unsafe { GetCurrentThreadId() };
    let attached =
        fg_thread != 0 && fg_thread != me && unsafe { AttachThreadInput(me, fg_thread, 1) } != 0;
    // SAFETY: valid handle.
    unsafe {
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        if attached {
            AttachThreadInput(me, fg_thread, 0);
        }
    }
}

#[allow(dead_code)]
pub fn is_win_key(vk: u16) -> bool {
    vk == VK_LWIN || vk == VK_RWIN
}
