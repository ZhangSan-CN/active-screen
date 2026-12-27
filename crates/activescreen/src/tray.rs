//! Tray icon (programmatically drawn 32×32 dual-screen glyph), tooltip and
//! right-click context menu (same wording and order as the C# `TrayApp`).

use crate::input::{ALT_TAB_ENABLED, GESTURE_ENABLED, START_ENABLED};
use crate::platform::*;
use crate::settings;
use std::sync::atomic::Ordering;

pub enum MenuCommand {
    ToggleStart,
    ToggleAltTab,
    ToggleSwipes,
    ToggleAutostart,
    OpenTouchpad,
    OpenTaskbar,
    OpenDisplay,
    OpenProject,
    Exit,
}

const ID_START: usize = 1;
const ID_ALTTAB: usize = 2;
const ID_SWIPES: usize = 3;
const ID_AUTOSTART: usize = 4;
const ID_TOUCHPAD: usize = 5;
const ID_TASKBAR: usize = 6;
const ID_DISPLAY: usize = 7;
const ID_PROJECT: usize = 8;
const ID_EXIT: usize = 9;

pub struct Tray {
    hwnd: HWND,
    hicon: HICON,
    visible: bool,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            hicon: make_icon(),
            visible: false,
        }
    }

    pub fn set_visible(&mut self, on: bool) {
        if on == self.visible {
            return;
        }
        let data = self.notify_data();
        if on {
            // SAFETY: valid NOTIFYICONDATAW with NUL-terminated tip.
            let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
            if ok != 0 {
                self.visible = true;
            }
        } else {
            // SAFETY: removing our own icon.
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
            self.visible = false;
        }
    }

    fn notify_data(&self) -> NOTIFYICONDATAW {
        let mut data = unsafe { std::mem::zeroed::<NOTIFYICONDATAW>() };
        data.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hwnd = self.hwnd;
        data.u_id = 1;
        data.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.u_callback_message = WM_TRAY_CALLBACK;
        data.h_icon = self.hicon;
        let tip: Vec<u16> = "ActiveScreen".encode_utf16().collect();
        for (i, c) in tip.into_iter().enumerate() {
            if i + 1 < data.sz_tip.len() {
                data.sz_tip[i] = c;
            }
        }
        data
    }

    pub fn show_menu(&mut self) -> Option<MenuCommand> {
        // SAFETY: plain Win32 popup menu calls.
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return None;
            }
            let add = |flags: u32, id: usize, text: &str| {
                let w = wide(text);
                AppendMenuW(menu, flags, id, w.as_ptr());
            };
            let check = |on: bool| {
                if on {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                }
            };
            add(
                check(START_ENABLED.load(Ordering::Relaxed)),
                ID_START,
                "Win 键在当前屏幕打开开始菜单",
            );
            add(
                check(ALT_TAB_ENABLED.load(Ordering::Relaxed)),
                ID_ALTTAB,
                "Alt+Tab 只显示当前屏幕的窗口",
            );
            add(
                check(GESTURE_ENABLED.load(Ordering::Relaxed)),
                ID_SWIPES,
                "三指滑动按屏幕切换（关闭 = 用 Windows 自带）",
            );
            add(MF_SEPARATOR, 0, "");
            add(
                check(settings::is_autostart()),
                ID_AUTOSTART,
                "随 Windows 启动",
            );
            add(MF_SEPARATOR, 0, "");
            add(MF_STRING, ID_TOUCHPAD, "触控板设置...");
            add(MF_STRING, ID_TASKBAR, "任务栏设置...");
            add(MF_STRING, ID_DISPLAY, "显示设置...");
            add(MF_STRING, ID_PROJECT, "项目主页");
            add(MF_SEPARATOR, 0, "");
            add(MF_STRING, ID_EXIT, "退出");

            // Open the menu at the cursor (where the tray icon was clicked),
            // like the original WinForms ContextMenuStrip did. GetMessagePos
            // is not reliable here: the tray callback is sent rather than
            // posted with a mouse position, so it can report the cursor
            // position of some older message and put the menu far from the
            // icon. Fall back to it only if GetCursorPos fails.
            let mut pt = POINT::default();
            let (x, y) = if GetCursorPos(&mut pt) != 0 {
                (pt.x, pt.y)
            } else {
                let pos = GetMessagePos();
                (
                    (pos & 0xFFFF) as u16 as i16 as i32,
                    ((pos >> 16) & 0xFFFF) as u16 as i16 as i32,
                )
            };
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenuEx(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                x,
                y,
                self.hwnd,
                std::ptr::null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match cmd as usize {
                ID_START => Some(MenuCommand::ToggleStart),
                ID_ALTTAB => Some(MenuCommand::ToggleAltTab),
                ID_SWIPES => Some(MenuCommand::ToggleSwipes),
                ID_AUTOSTART => Some(MenuCommand::ToggleAutostart),
                ID_TOUCHPAD => Some(MenuCommand::OpenTouchpad),
                ID_TASKBAR => Some(MenuCommand::OpenTaskbar),
                ID_DISPLAY => Some(MenuCommand::OpenDisplay),
                ID_PROJECT => Some(MenuCommand::OpenProject),
                ID_EXIT => Some(MenuCommand::Exit),
                _ => None,
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.visible {
            self.set_visible(false);
        }
        if self.hicon != 0 {
            // SAFETY: icon created by make_icon.
            unsafe {
                DestroyIcon(self.hicon);
            }
        }
    }
}

// ---------------------------------------------------------------- icon drawing

const ICON_SIZE: i32 = 32;
const SS: i32 = 4; // supersampling factor per axis

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + vx * t);
    let dy = py - (ay + vy * t);
    (dx * dx + dy * dy).sqrt()
}

fn outline_stroke(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, half: f32) -> bool {
    // Rectangle drawn from (x0,y0) with width w=x1-x0, height h=y1-y0.
    let segs = [
        (x0, y0, x1, y0),
        (x0, y1, x1, y1),
        (x0, y0, x0, y1),
        (x1, y0, x1, y1),
    ];
    segs.iter()
        .any(|&(ax, ay, bx, by)| seg_dist(px, py, ax, ay, bx, by) <= half)
}

fn line_stroke(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, half: f32) -> bool {
    seg_dist(px, py, ax, ay, bx, by) <= half
}

fn sample(px: f32, py: f32) -> Option<(u8, u8, u8)> {
    const HALF: f32 = 1.25;
    // Lines first-class: (8,20)-(8,24), (23,20)-(23,24), (4,25)-(12,25), (19,25)-(27,25).
    // Fill of the right screen: GDI+ FillRectangle(17,6,13,10).
    let mut color: Option<(u8, u8, u8)> = None;
    if (17.0..30.0).contains(&px) && (6.0..16.0).contains(&py) {
        color = Some((0, 120, 215));
    }
    // White outline rectangles: DrawRectangle(pen, 2, 6, 13, 10) and (17, 6, 13, 10).
    // GDI+ strokes are centred on the rectangle path at (x, y, x+w, y+h).
    if outline_stroke(px, py, 2.0, 6.0, 15.0, 16.0, HALF)
        || outline_stroke(px, py, 17.0, 6.0, 30.0, 16.0, HALF)
        || line_stroke(px, py, 8.0, 20.0, 8.0, 24.0, HALF)
        || line_stroke(px, py, 23.0, 20.0, 23.0, 24.0, HALF)
        || line_stroke(px, py, 4.0, 25.0, 12.0, 25.0, HALF)
        || line_stroke(px, py, 19.0, 25.0, 27.0, 25.0, HALF)
    {
        color = Some((255, 255, 255));
    }
    color
}

/// Renders the 32×32 dual-screen tray glyph into BGRA pixels with 4×4 supersampling.
fn render_icon_bgra() -> Vec<u32> {
    let n = (ICON_SIZE * ICON_SIZE) as usize;
    let mut out = vec![0u32; n];
    let total = (SS * SS) as f32;
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    if let Some((r, g, b)) = sample(px, py) {
                        acc_r += r as f32;
                        acc_g += g as f32;
                        acc_b += b as f32;
                        acc_a += 1.0;
                    }
                }
            }
            let alpha = acc_a / total;
            let (r, g, b) = if acc_a > 0.0 {
                (
                    (acc_r / acc_a).round() as u8,
                    (acc_g / acc_a).round() as u8,
                    (acc_b / acc_a).round() as u8,
                )
            } else {
                (0, 0, 0)
            };
            let a = (alpha * 255.0).round() as u8;
            out[(y * ICON_SIZE + x) as usize] =
                (b as u32) | ((g as u32) << 8) | ((r as u32) << 16) | ((a as u32) << 24);
        }
    }
    out
}

fn make_icon() -> HICON {
    let pixels = render_icon_bgra();
    let mut bi = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: ICON_SIZE,
        bi_height: -ICON_SIZE, // top-down
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: standard DIB section for a 32bpp icon.
    unsafe {
        let dc = GetDC(0);
        let color = CreateDIBSection(dc, &bi, 0, &mut bits, 0, 0);
        ReleaseDC(0, dc);
        if color == 0 || bits.is_null() {
            return 0;
        }
        std::ptr::copy_nonoverlapping(
            pixels.as_ptr() as *const u8,
            bits as *mut u8,
            pixels.len() * 4,
        );
        let mask_bits = [0u8; 64];
        let mask = CreateBitmap(
            ICON_SIZE,
            ICON_SIZE,
            1,
            1,
            mask_bits.as_ptr() as *const std::ffi::c_void,
        );
        let info = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask: mask,
            hbm_color: color,
        };
        let hicon = CreateIconIndirect(&info);
        DeleteObject(color);
        if mask != 0 {
            DeleteObject(mask);
        }
        let _ = &mut bi;
        hicon
    }
}
