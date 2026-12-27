//! Thin raw Win32 bindings and small helpers.
//!
//! This is the only crate module allowed to declare `unsafe` FFI items. Every
//! raw call site lives in a `platform` module or in a caller whose `SAFETY`
//! comment explains the handle/ownership preconditions.

#![allow(non_snake_case, non_camel_case_types, dead_code)]
#![allow(clippy::upper_case_acronyms)]

pub mod dwm;
pub mod input;
pub mod monitor;
pub mod process;
pub mod registry;
pub mod uia;
pub mod window;

use std::ffi::c_void;

pub type HWND = isize;
pub type HINSTANCE = isize;
pub type HMODULE = isize;
pub type HHOOK = isize;
pub type HMONITOR = isize;
pub type HKEY = isize;
pub type HGDIOBJ = isize;
pub type HDC = isize;
pub type HBITMAP = isize;
pub type HRGN = isize;
pub type HFONT = isize;
pub type HICON = isize;
pub type HMENU = isize;
pub type HTHUMBNAIL = isize;
pub type HANDLE = isize;
pub type HBRUSH = isize;
pub type HPEN = isize;

pub const WM_NULL: u32 = 0x0000;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_MOVE: u32 = 0x0003;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_QUERYENDSESSION: u32 = 0x0011;
pub const WM_ENDSESSION: u32 = 0x0016;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_GETICON: u32 = 0x007F;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
pub const WM_NCDESTROY: u32 = 0x0082;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub const WM_APP: u32 = 0x8000;
pub const WM_WTSSESSION_CHANGE: u32 = 0x02B1;

pub const WM_APP_EVENT: u32 = WM_APP + 2;
pub const WM_APP_CLICK: u32 = WM_APP + 3;
pub const WM_TRAY_CALLBACK: u32 = WM_APP + 4;
pub const WM_APP_REINSTALL: u32 = 0x8001;

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;

pub const GWL_EXSTYLE: i32 = -20;
pub const GWLP_USERDATA: i32 = -21;
pub const GCLP_HICON: i32 = -14;
pub const GW_OWNER: u32 = 4;
pub const GA_ROOT: u32 = 2;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_RESTORE: i32 = 9;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const HWND_TOPMOST: isize = -1;

pub const SM_CMONITORS: i32 = 80;
pub const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;

pub const WH_KEYBOARD_LL: i32 = 13;
pub const LLKHF_ALTDOWN: u32 = 0x20;

pub const INPUT_MOUSE: u32 = 0;
pub const INPUT_KEYBOARD: u32 = 1;
pub const KEYEVENTF_KEYUP: u32 = 0x0002;
pub const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
pub const MOUSEEVENTF_LEFTUP: u32 = 0x0004;

pub const EVENT_SYSTEM_FOREGROUND: u32 = 3;
pub const WINEVENT_OUTOFCONTEXT: u32 = 0;

pub const DWMWA_CLOAKED: u32 = 14;
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWCP_ROUND: i32 = 2;

pub const SMTO_ABORTIFHUNG: u32 = 2;
pub const SHGFI_SYSICONINDEX: u32 = 0x4000;
pub const SHIL_EXTRALARGE: i32 = 2;
pub const SHIL_JUMBO: i32 = 4;
pub const ILD_TRANSPARENT: u32 = 1;

pub const WM_GETICON_BIG: usize = 1;
pub const WM_GETICON_SMALL2: usize = 2;
pub const ICON_APP: isize = 32512;

pub const LWA_ALPHA: u32 = 0x2;
pub const DI_NORMAL: u32 = 0x0003;
pub const TME_LEAVE: u32 = 0x00000002;

pub const DT_CENTER: u32 = 0x0000_0001;
pub const DT_VCENTER: u32 = 0x0000_0004;
pub const DT_SINGLELINE: u32 = 0x0000_0020;
pub const DT_END_ELLIPSIS: u32 = 0x0000_8000;
pub const DT_NOPREFIX: u32 = 0x0000_0800;

pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_CHECKED: u32 = 0x0000_0008;
pub const MF_SEPARATOR: u32 = 0x0000_0800;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_RETURNCMD: u32 = 0x0100;

pub const NIF_MESSAGE: u32 = 0x1;
pub const NIF_ICON: u32 = 0x2;
pub const NIF_TIP: u32 = 0x4;
pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;

pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize;
pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;
pub const KEY_QUERY_VALUE: u32 = 0x0001;
pub const KEY_SET_VALUE: u32 = 0x0002;
pub const KEY_ENUMERATE_SUB_KEYS: u32 = 0x0008;
pub const KEY_READ: u32 = 0x20019;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;
pub const ERROR_SUCCESS: i32 = 0;
pub const ERROR_MORE_DATA: i32 = 234;
pub const ERROR_NO_MORE_ITEMS: i32 = 259;
pub const ERROR_ALREADY_EXISTS: i32 = 183;

pub const NOTIFY_FOR_THIS_SESSION: u32 = 0;
pub const WTS_CONSOLE_CONNECT: usize = 0x2;
pub const WTS_SESSION_UNLOCK: usize = 0x8;

pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
pub const TOKEN_QUERY: u32 = 0x0008;
pub const TOKEN_ELEVATION: i32 = 20;
pub const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
pub const THREAD_PRIORITY_ABOVE_NORMAL: i32 = 1;
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const COINIT_MULTITHREADED: u32 = 0x0;
pub const CLSCTX_INPROC_SERVER: u32 = 0x1;

// ---------------------------------------------------------------- structures

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RECT {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KBDLLHOOKSTRUCT {
    pub vk_code: u32,
    pub scan_code: u32,
    pub flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFO {
    pub cb_size: u32,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOUSEINPUT {
    pub dx: i32,
    pub dy: i32,
    pub mouse_data: u32,
    pub dw_flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KEYBDINPUT {
    pub w_vk: u16,
    pub w_scan: u16,
    pub dw_flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union InputUnion {
    pub mi: MOUSEINPUT,
    pub ki: KEYBDINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INPUT {
    pub typ: u32,
    pub u: InputUnion,
}

impl INPUT {
    pub fn key(vk: u16, flags: u32, extra: usize) -> Self {
        Self {
            typ: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    w_scan: 0,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: extra,
                },
            },
        }
    }

    pub fn mouse(flags: u32, extra: usize) -> Self {
        Self {
            typ: INPUT_MOUSE,
            u: InputUnion {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouse_data: 0,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: extra,
                },
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DWM_THUMBNAIL_PROPERTIES {
    pub dw_flags: u32,
    pub rc_destination: RECT,
    pub rc_source: RECT,
    pub opacity: u8,
    pub f_visible: i32,
    pub f_source_client_area_only: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BLENDFUNCTION {
    pub blend_op: u8,
    pub blend_flags: u8,
    pub source_constant_alpha: u8,
    pub alpha_format: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: usize,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: HINSTANCE,
    pub h_icon: HICON,
    pub h_cursor: isize,
    pub hbr_background: HBRUSH,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub f_erase: i32,
    pub rc_paint: RECT,
    pub f_restore: i32,
    pub f_inc_update: i32,
    pub rgb_reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TRACKMOUSEEVENT {
    pub cb_size: u32,
    pub dw_flags: u32,
    pub hwnd_track: HWND,
    pub dw_hover_time: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BITMAPINFOHEADER {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BITMAP {
    pub bm_type: i32,
    pub bm_width: i32,
    pub bm_height: i32,
    pub bm_width_bytes: i32,
    pub bm_planes: u16,
    pub bm_bits_pixel: u16,
    pub bm_bits: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ICONINFO {
    pub f_icon: i32,
    pub x_hotspot: u32,
    pub y_hotspot: u32,
    pub hbm_mask: HBITMAP,
    pub hbm_color: HBITMAP,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NOTIFYICONDATAW {
    pub cb_size: u32,
    pub hwnd: HWND,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: HICON,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_timeout_or_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
    pub guid_item: GUID,
    pub h_balloon_icon: HICON,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SHFILEINFO {
    pub h_icon: HICON,
    pub i_icon: i32,
    pub dw_attributes: u32,
    pub sz_display_name: [u16; 260],
    pub sz_type_name: [u16; 80],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PROCESSENTRY32W {
    pub dw_size: u32,
    pub cnt_usage: u32,
    pub th32_process_id: u32,
    pub th32_default_heap_id: usize,
    pub th32_module_id: u32,
    pub cnt_threads: u32,
    pub th32_parent_process_id: u32,
    pub pc_pri_class_base: i32,
    pub dw_flags: u32,
    pub sz_exe_file: [u16; 260],
}

/// Minimal `VARIANT` layout sufficient for `VT_BSTR` (24 bytes on x64).
#[repr(C)]
pub struct Variant {
    pub vt: u16,
    pub r1: u16,
    pub r2: u16,
    pub r3: u16,
    pub val: usize,
    pub pad: usize,
}

pub const VT_BSTR: u16 = 8;

pub type WNDPROC = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;
pub type HOOKPROC = unsafe extern "system" fn(i32, usize, isize) -> isize;
pub type WIN_EVENT_PROC = unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32);
pub type ENUM_WINDOWS_PROC = unsafe extern "system" fn(HWND, isize) -> i32;
pub type WNDENUMPROC = ENUM_WINDOWS_PROC;

// ---------------------------------------------------------------- user32.dll

#[link(name = "user32")]
unsafe extern "system" {
    pub fn SetWindowsHookExW(id_hook: i32, lpfn: HOOKPROC, h_mod: isize, thread_id: u32) -> isize;
    pub fn UnhookWindowsHookEx(hhk: isize) -> i32;
    pub fn CallNextHookEx(hhk: isize, n_code: i32, w_param: usize, l_param: isize) -> isize;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    pub fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> i32;
    pub fn DispatchMessageW(msg: *const MSG) -> isize;
    pub fn PostThreadMessageW(thread_id: u32, msg: u32, w: usize, l: isize) -> i32;
    pub fn PostMessageW(hwnd: HWND, msg: u32, w: usize, l: isize) -> i32;
    pub fn SendMessageTimeoutW(
        hwnd: HWND,
        msg: u32,
        w: usize,
        l: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    pub fn SetTimer(
        hwnd: HWND,
        id: usize,
        ms: u32,
        proc_: Option<unsafe extern "system" fn(HWND, u32, usize, u32)>,
    ) -> usize;
    pub fn KillTimer(hwnd: HWND, id: usize) -> i32;
    pub fn SendInput(n: u32, inputs: *const INPUT, size: i32) -> u32;
    pub fn GetAsyncKeyState(vk: i32) -> i16;
    pub fn GetSystemMetrics(idx: i32) -> i32;
    pub fn GetCursorPos(pt: *mut POINT) -> i32;
    pub fn SetCursorPos(x: i32, y: i32) -> i32;
    pub fn MonitorFromPoint(pt: POINT, flags: u32) -> HMONITOR;
    pub fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
    pub fn GetMonitorInfoW(hmon: HMONITOR, mi: *mut MONITORINFO) -> i32;
    pub fn GetWindowRect(hwnd: HWND, r: *mut RECT) -> i32;
    pub fn FindWindowExW(parent: HWND, after: HWND, cls: *const u16, title: *const u16) -> HWND;
    pub fn FindWindowW(cls: *const u16, title: *const u16) -> HWND;
    pub fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    pub fn EnumWindows(cb: ENUM_WINDOWS_PROC, lparam: isize) -> i32;
    pub fn IsWindowVisible(hwnd: HWND) -> i32;
    pub fn IsWindow(hwnd: HWND) -> i32;
    pub fn IsIconic(hwnd: HWND) -> i32;
    pub fn GetWindowLongW(hwnd: HWND, idx: i32) -> i32;
    pub fn GetWindowLongPtrW(hwnd: HWND, idx: i32) -> isize;
    pub fn SetWindowLongPtrW(hwnd: HWND, idx: i32, val: isize) -> isize;
    pub fn GetClassLongPtrW(hwnd: HWND, idx: i32) -> usize;
    pub fn GetWindow(hwnd: HWND, cmd: u32) -> HWND;
    pub fn GetAncestor(hwnd: HWND, flags: u32) -> HWND;
    pub fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max_count: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn GetClassNameW(hwnd: HWND, buf: *mut u16, max_count: i32) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    pub fn GetForegroundWindow() -> HWND;
    pub fn SetForegroundWindow(hwnd: HWND) -> i32;
    pub fn BringWindowToTop(hwnd: HWND) -> i32;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    pub fn AttachThreadInput(attach: u32, attach_to: u32, do_attach: i32) -> i32;
    pub fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    pub fn SetWinEventHook(
        event_min: u32,
        event_max: u32,
        hmod: isize,
        proc_: WIN_EVENT_PROC,
        pid: u32,
        tid: u32,
        flags: u32,
    ) -> isize;
    pub fn UnhookWinEvent(hook: isize) -> i32;
    pub fn DestroyIcon(icon: HICON) -> i32;
    pub fn GetMessagePos() -> u32;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenuEx(
        menu: HMENU,
        flags: u32,
        x: i32,
        y: i32,
        hwnd: HWND,
        tpm: *const c_void,
    ) -> i32;
    pub fn DestroyMenu(menu: HMENU) -> i32;
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize;
    pub fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        h_instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> i32;
    pub fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> i32;
    pub fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
    pub fn GetClientRect(hwnd: HWND, r: *mut RECT) -> i32;
    pub fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    pub fn DrawIconEx(
        hdc: HDC,
        x: i32,
        y: i32,
        icon: HICON,
        width: i32,
        height: i32,
        step: u32,
        brush: HBRUSH,
        flags: u32,
    ) -> i32;
    pub fn SetLayeredWindowAttributes(hwnd: HWND, color_key: u32, alpha: u8, flags: u32) -> i32;
    pub fn LoadIconW(h_instance: HINSTANCE, name: *const u16) -> HICON;
    pub fn GetIconInfo(icon: HICON, info: *mut ICONINFO) -> i32;
    pub fn CreateIconIndirect(info: *const ICONINFO) -> HICON;
    pub fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> i32;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    pub fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    pub fn ValidateRect(hwnd: HWND, rect: *const RECT) -> i32;
    pub fn PostQuitMessage(exit_code: i32);
    pub fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> i32;
    pub fn UpdateLayeredWindow(
        hwnd: HWND,
        hdc_dst: HDC,
        ppt_dst: *const POINT,
        psize: *const SIZE,
        hdc_src: HDC,
        ppt_src: *const POINT,
        cr_key: u32,
        pblend: *const BLENDFUNCTION,
        flags: u32,
    ) -> i32;
}

// ---------------------------------------------------------------- gdi32.dll

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> i32;
    pub fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> HBITMAP;
    pub fn CreateBitmap(
        w: i32,
        h: i32,
        planes: u32,
        bit_count: u32,
        bits: *const c_void,
    ) -> HBITMAP;
    pub fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(obj: HGDIOBJ) -> i32;
    pub fn CreateDIBSection(
        hdc: HDC,
        bmi: *const BITMAPINFOHEADER,
        usage: u32,
        bits: *mut *mut c_void,
        section: isize,
        offset: u32,
    ) -> HBITMAP;
    pub fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: u32,
        c_lines: u32,
        bits: *mut c_void,
        bmi: *mut BITMAPINFOHEADER,
        usage: u32,
    ) -> i32;
    pub fn GetObjectW(h: HGDIOBJ, size: i32, out: *mut c_void) -> i32;
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn CreatePen(style: u32, width: i32, color: u32) -> HPEN;
    pub fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    pub fn MoveToEx(hdc: HDC, x: i32, y: i32, old: *mut POINT) -> i32;
    pub fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> HFONT;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
    pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN;
    pub fn FillRgn(hdc: HDC, hrgn: HRGN, brush: HBRUSH) -> i32;
    pub fn FrameRgn(hdc: HDC, hrgn: HRGN, brush: HBRUSH, width: i32, height: i32) -> i32;
    pub fn StretchBlt(
        dest: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: HDC,
        x1: i32,
        y1: i32,
        w1: i32,
        h1: i32,
        rop: u32,
    ) -> i32;
    pub fn SetStretchBltMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetBrushOrgEx(hdc: HDC, x: i32, y: i32, old: *mut POINT) -> i32;
    pub fn StretchDIBits(
        hdc: HDC,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        bits: *const c_void,
        bmi: *const BITMAPINFOHEADER,
        usage: u32,
        rop: u32,
    ) -> i32;
    pub fn BitBlt(
        dest: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
}

pub const TRANSPARENT: i32 = 1;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const CAPTUREBLT: u32 = 0x4000_0000;
pub const ULW_ALPHA: u32 = 0x0000_0002;

// -------------------------------------------------------------- kernel32.dll

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HMODULE;
    pub fn GetCurrentThreadId() -> u32;
    pub fn GetCurrentThread() -> HANDLE;
    pub fn CloseHandle(h: HANDLE) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> HANDLE;
    pub fn QueryFullProcessImageNameW(h: HANDLE, flags: u32, buf: *mut u16, size: *mut u32) -> i32;
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn CreateMutexW(attrs: *const c_void, initial_owner: i32, name: *const u16) -> HANDLE;
    pub fn GetLastError() -> u32;
    pub fn SetLastError(err: u32);
    pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    pub fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    pub fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    pub fn GetTickCount64() -> u64;
    pub fn SetThreadPriority(thread: HANDLE, priority: i32) -> i32;
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn GetProcAddress(module: HMODULE, name: *const u8) -> isize;
    pub fn FreeLibrary(module: HMODULE) -> i32;
}

// -------------------------------------------------------------- advapi32.dll

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> i32;
    pub fn GetTokenInformation(
        token: HANDLE,
        class: i32,
        info: *mut c_void,
        len: u32,
        ret_len: *mut u32,
    ) -> i32;
    pub fn RegOpenKeyExW(
        hkey: HKEY,
        sub_key: *const u16,
        options: u32,
        sam: u32,
        result: *mut HKEY,
    ) -> i32;
    pub fn RegCreateKeyExW(
        hkey: HKEY,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        sam: u32,
        sec: *const c_void,
        result: *mut HKEY,
        disposition: *mut u32,
    ) -> i32;
    pub fn RegQueryValueExW(
        hkey: HKEY,
        name: *const u16,
        reserved: *mut u32,
        typ: *mut u32,
        data: *mut u8,
        len: *mut u32,
    ) -> i32;
    pub fn RegSetValueExW(
        hkey: HKEY,
        name: *const u16,
        reserved: u32,
        typ: u32,
        data: *const u8,
        len: u32,
    ) -> i32;
    pub fn RegDeleteValueW(hkey: HKEY, name: *const u16) -> i32;
    pub fn RegCloseKey(hkey: HKEY) -> i32;
    pub fn RegEnumValueW(
        hkey: HKEY,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        typ: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> i32;
}

// ---------------------------------------------------------------- shcore.dll

#[link(name = "shcore")]
unsafe extern "system" {
    pub fn GetDpiForMonitor(hmon: HMONITOR, dpi_type: i32, x: *mut u32, y: *mut u32) -> i32;
}

// --------------------------------------------------------------- dwmapi.dll

#[link(name = "dwmapi")]
unsafe extern "system" {
    pub fn DwmRegisterThumbnail(dest: HWND, src: HWND, out: *mut HTHUMBNAIL) -> i32;
    pub fn DwmUnregisterThumbnail(thumb: HTHUMBNAIL) -> i32;
    pub fn DwmQueryThumbnailSourceSize(thumb: HTHUMBNAIL, size: *mut SIZE) -> i32;
    pub fn DwmUpdateThumbnailProperties(
        thumb: HTHUMBNAIL,
        props: *const DWM_THUMBNAIL_PROPERTIES,
    ) -> i32;
    pub fn DwmGetWindowAttribute(hwnd: HWND, attr: u32, value: *mut c_void, size: u32) -> i32;
    pub fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, value: *const c_void, size: u32) -> i32;
}

// ----------------------------------------------------------------- ole32.dll

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        clsid: *const GUID,
        outer: *mut c_void,
        cls_ctx: u32,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> i32;
}

// ------------------------------------------------------------- oleaut32.dll

#[link(name = "oleaut32")]
unsafe extern "system" {
    pub fn SysAllocString(psz: *const u16) -> *mut u16;
    pub fn SysFreeString(bstr: *mut u16);
}

// --------------------------------------------------------------- shell32.dll

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn Shell_NotifyIconW(message: u32, data: *const NOTIFYICONDATAW) -> i32;
    pub fn SHGetFileInfoW(
        path: *const u16,
        attrs: u32,
        info: *mut SHFILEINFO,
        size: u32,
        flags: u32,
    ) -> usize;
    pub fn ShellExecuteW(
        hwnd: HWND,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

// -------------------------------------------------------------- wtsapi32.dll

#[link(name = "wtsapi32")]
unsafe extern "system" {
    pub fn WTSRegisterSessionNotification(hwnd: HWND, flags: u32) -> i32;
    pub fn WTSUnRegisterSessionNotification(hwnd: HWND) -> i32;
}

// -------------------------------------------------------------- helpers

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn wide_buf(buf: &[u16]) -> Vec<u16> {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let mut v = buf[..end].to_vec();
    v.push(0);
    v
}

pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn tick_ms() -> u32 {
    // SAFETY: GetTickCount64 has no preconditions.
    unsafe { (GetTickCount64() & 0xFFFF_FFFF) as u32 }
}

pub fn hwnd_valid(h: HWND) -> bool {
    h != 0
}

/// `SAFETY`: `valid` must be a valid process heap pointer returned by Win32.
pub unsafe fn struct_size<T>() -> u32 {
    std::mem::size_of::<T>() as u32
}

pub fn last_error() -> u32 {
    // SAFETY: GetLastError has no preconditions.
    unsafe { GetLastError() }
}
