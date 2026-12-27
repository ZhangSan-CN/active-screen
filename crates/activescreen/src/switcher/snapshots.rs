//! Last-frame snapshots of windows taken at the moment they minimize.
//!
//! DWM does not keep a live thumbnail surface for minimized windows, so when
//! the switcher lists a minimized window it draws this cached image instead of
//! only the app icon (matching Windows 11's own Alt+Tab behavior).

use crate::platform::*;
use activescreen_core::layout::Rect;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct SnapshotImage {
    pub w: i32,
    pub h: i32,
    /// Top-down 32bpp BGRA pixels (`x | y<<8`), opaque.
    pub pixels: Vec<u32>,
}

static SNAPSHOTS: Mutex<Option<HashMap<HWND, Arc<SnapshotImage>>>> = Mutex::new(None);
const MAX_ENTRIES: usize = 64;
const MAX_SNAPSHOT_W: f32 = 320.0;
const MAX_SNAPSHOT_H: f32 = 200.0;

pub fn get(hwnd: HWND) -> Option<Arc<SnapshotImage>> {
    let guard = SNAPSHOTS.lock().ok()?;
    guard.as_ref()?.get(&hwnd).cloned()
}

pub fn clear() {
    if let Ok(mut guard) = SNAPSHOTS.lock() {
        if let Some(map) = guard.as_mut() {
            map.clear();
        }
    }
}

fn store(hwnd: HWND, image: SnapshotImage) {
    let Ok(mut guard) = SNAPSHOTS.lock() else {
        return;
    };
    let map = guard.get_or_insert_with(HashMap::new);
    if map.len() >= MAX_ENTRIES {
        map.retain(|&h, _| crate::platform::window::is_window(h));
        if map.len() >= MAX_ENTRIES {
            map.clear();
        }
    }
    map.insert(hwnd, Arc::new(image));
}

/// WinEvent callback for `EVENT_SYSTEM_MINIMIZESTART`.
pub unsafe extern "system" fn minimize_event(
    _hook: isize,
    _event: u32,
    hwnd: HWND,
    _obj: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd == 0 {
        return;
    }
    let root = crate::platform::window::root_ancestor(hwnd);
    let target = if root == 0 { hwnd } else { root };
    capture(target);
}

pub fn capture(hwnd: HWND) {
    if let Some(img) = grab(hwnd) {
        store(hwnd, img);
    }
}

fn grab(hwnd: HWND) -> Option<SnapshotImage> {
    let r = crate::platform::monitor::window_rect(hwnd);
    let w = r.width();
    let h = r.height();
    if w < 16 || h < 16 || w > 8192 || h > 8192 {
        return None;
    }
    let k = (MAX_SNAPSHOT_W / w as f32)
        .min(MAX_SNAPSHOT_H / h as f32)
        .min(1.0);
    let dw = ((w as f32 * k).round() as i32).max(1);
    let dh = ((h as f32 * k).round() as i32).max(1);

    let bi = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: w,
        bi_height: -h, // top-down
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        ..Default::default()
    };
    // SAFETY: GDI resources are released before returning on every path.
    unsafe {
        let screen_dc = GetDC(0);
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let full = CreateDIBSection(screen_dc, &bi, 0, &mut bits, 0, 0);
        if full == 0 || bits.is_null() {
            if full != 0 {
                DeleteObject(full);
            }
            ReleaseDC(0, screen_dc);
            return None;
        }
        let mem = CreateCompatibleDC(screen_dc);
        let old = SelectObject(mem, full);
        // PW_RENDERFULLCONTENT (2) captures DWM-composed / UWP content.
        let ok = PrintWindow(hwnd, mem, 2);
        if ok == 0 {
            SelectObject(mem, old);
            DeleteDC(mem);
            DeleteObject(full);
            ReleaseDC(0, screen_dc);
            return None;
        }

        let mut bi2 = bi;
        bi2.bi_width = dw;
        bi2.bi_height = -dh;
        let mut sbits: *mut std::ffi::c_void = std::ptr::null_mut();
        let scaled = CreateDIBSection(screen_dc, &bi2, 0, &mut sbits, 0, 0);
        let result = if scaled != 0 && !sbits.is_null() {
            let mem2 = CreateCompatibleDC(screen_dc);
            let old2 = SelectObject(mem2, scaled);
            SetStretchBltMode(mem2, 4); // HALFTONE
            SetBrushOrgEx(mem2, 0, 0, std::ptr::null_mut());
            StretchBlt(mem2, 0, 0, dw, dh, mem, 0, 0, w, h, SRCCOPY);
            SelectObject(mem2, old2);
            DeleteDC(mem2);
            let pixels =
                std::slice::from_raw_parts(sbits as *const u32, (dw as usize) * (dh as usize))
                    .to_vec();
            Some(SnapshotImage {
                w: dw,
                h: dh,
                pixels,
            })
        } else {
            None
        };
        if scaled != 0 {
            DeleteObject(scaled);
        }
        SelectObject(mem, old);
        DeleteDC(mem);
        DeleteObject(full);
        ReleaseDC(0, screen_dc);
        result
    }
}

/// Draws a snapshot scaled to fit inside `slot`, keeping its aspect ratio.
pub unsafe fn draw_snapshot(hdc: HDC, slot: Rect, snap: &SnapshotImage) {
    if snap.w <= 0 || snap.h <= 0 {
        return;
    }
    let k = (slot.w as f32 / snap.w as f32).min(slot.h as f32 / snap.h as f32);
    let w = ((snap.w as f32 * k).round() as i32).max(1);
    let h = ((snap.h as f32 * k).round() as i32).max(1);
    let x = slot.x + (slot.w - w) / 2;
    let y = slot.y + (slot.h - h) / 2;
    let bi = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: snap.w,
        bi_height: -snap.h,
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        ..Default::default()
    };
    // SAFETY: pixel buffer outlives the call; rects are within the panel.
    unsafe {
        StretchDIBits(
            hdc,
            x,
            y,
            w,
            h,
            0,
            0,
            snap.w,
            snap.h,
            snap.pixels.as_ptr().cast(),
            &bi,
            0, // DIB_RGB_COLORS
            SRCCOPY,
        );
    }
}
