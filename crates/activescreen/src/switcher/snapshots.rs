//! Last-frame snapshots of windows taken at the moment they minimize.
//!
//! DWM does not keep a live thumbnail surface for minimized windows, so when
//! the switcher lists a minimized window it draws this cached image instead of
//! only the app icon (matching Windows 11's own Alt+Tab behavior).
//!
//! The `EVENT_SYSTEM_MINIMIZESTART` hook runs on its own thread with its own
//! message pump: `PrintWindow` of the minimizing window can take tens of
//! milliseconds, which must not block the UI/tray thread. One grow-only DIB is
//! reused for the full-size capture so repeated minimizes do not allocate
//! tens of megabytes each time.

use crate::platform::*;
use activescreen_core::layout::Rect;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
/// Larger windows are skipped (their snapshot falls back to the app icon).
const MAX_CAPTURE_DIM: i32 = 4096;
/// Scratch surfaces larger than this (in pixels, ~16 MB) are released after
/// the capture instead of being kept for reuse.
const SCRATCH_KEEP_PIXELS: i64 = 4_000_000;

const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
const WM_QUIT_MSG: u32 = 0x0012;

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

// ------------------------------------------------------------ capture thread

static CAPTURE_THREAD: Mutex<Option<(std::thread::JoinHandle<()>, std::sync::mpsc::Receiver<()>)>> =
    Mutex::new(None);
static CAPTURE_TID: AtomicU32 = AtomicU32::new(0);

/// Starts the dedicated minimize-event hook thread (called while multi-screen
/// is active). The hook delivers events on this thread's message loop only.
pub fn start_capture() {
    let Ok(mut guard) = CAPTURE_THREAD.lock() else {
        return;
    };
    if guard.is_some() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if let Ok(handle) = std::thread::Builder::new()
        .name("SnapshotHook".into())
        .spawn(move || {
            capture_thread();
            let _ = tx.send(());
        })
    {
        *guard = Some((handle, rx));
    }
}

pub fn stop_capture() {
    let taken = CAPTURE_THREAD.lock().ok().and_then(|mut g| g.take());
    if let Some((handle, done)) = taken {
        for _ in 0..200 {
            let tid = CAPTURE_TID.load(Ordering::SeqCst);
            if tid != 0 {
                // SAFETY: posts WM_QUIT to the capture thread's message loop.
                unsafe {
                    PostThreadMessageW(tid, WM_QUIT_MSG, 0, 0);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // PrintWindow can block on a hung target window; never let that hang
        // the UI thread on display changes or exit: give the hook thread a
        // short grace period, then detach it (the process exit reaps it).
        if done.recv_timeout(Duration::from_millis(300)).is_ok() {
            let _ = handle.join();
        }
    }
}

fn capture_thread() {
    let tid = unsafe { GetCurrentThreadId() };
    // Create this thread's message queue before events can be posted to it.
    let mut peek = MSG::default();
    unsafe {
        PeekMessageW(&mut peek, 0, 0, 0, 0);
    }
    // SAFETY: static callback, out-of-context hook bound to this thread's loop.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZESTART,
            0,
            minimize_event,
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    CAPTURE_TID.store(tid, Ordering::SeqCst);
    let mut msg = MSG::default();
    loop {
        // WinEvent callbacks are dispatched by the system while this thread
        // waits in GetMessage/PeekMessage.
        let r = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if r <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if hook != 0 {
        // SAFETY: hook installed by this thread above.
        unsafe {
            UnhookWinEvent(hook);
        }
    }
    CAPTURE_TID.store(0, Ordering::SeqCst);
}

/// WinEvent callback for `EVENT_SYSTEM_MINIMIZESTART` (runs on the capture
/// thread's message loop, never on the UI/tray thread).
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

fn capture(hwnd: HWND) {
    if let Some(img) = grab(hwnd) {
        store(hwnd, img);
    }
}

// --------------------------------------------------------- reusable scratch

/// Grow-only memory DC + top-down 32bpp DIB used as the `PrintWindow` target.
struct CaptureSurface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    w: i32,
    h: i32,
}

// SAFETY: only touched by the capture thread while the SCRATCH mutex is held.
unsafe impl Send for CaptureSurface {}

impl CaptureSurface {
    fn new(w: i32, h: i32) -> Option<Self> {
        let bi = BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h, // top-down
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            ..Default::default()
        };
        // SAFETY: standard DIB section creation; resources released on failure.
        unsafe {
            let screen = GetDC(0);
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(screen, &bi, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                if bmp != 0 {
                    DeleteObject(bmp);
                }
                ReleaseDC(0, screen);
                return None;
            }
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(0, screen);
            if dc == 0 {
                DeleteObject(bmp);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Self { dc, bmp, old, w, h })
        }
    }
}

impl Drop for CaptureSurface {
    fn drop(&mut self) {
        // SAFETY: releases the GDI objects created in `CaptureSurface::new`.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

static SCRATCH: Mutex<Option<CaptureSurface>> = Mutex::new(None);

fn grab(hwnd: HWND) -> Option<SnapshotImage> {
    let r = crate::platform::monitor::window_rect(hwnd);
    let w = r.width();
    let h = r.height();
    if w < 16 || h < 16 || w > MAX_CAPTURE_DIM || h > MAX_CAPTURE_DIM {
        return None;
    }
    let k = (MAX_SNAPSHOT_W / w as f32)
        .min(MAX_SNAPSHOT_H / h as f32)
        .min(1.0);
    let dw = ((w as f32 * k).round() as i32).max(1);
    let dh = ((h as f32 * k).round() as i32).max(1);

    let mut scratch_guard = SCRATCH.lock().ok()?;
    let fits = scratch_guard
        .as_ref()
        .map(|s| s.w >= w && s.h >= h)
        .unwrap_or(false);
    if !fits {
        let (nw, nh) = match scratch_guard.as_ref() {
            Some(s) => (s.w.max(w), s.h.max(h)),
            None => (w, h),
        };
        *scratch_guard = CaptureSurface::new(nw, nh);
    }
    let result = {
        let surface = scratch_guard.as_ref()?;
        // SAFETY: `surface.dc` has a top-down DIB selected that is at least
        // w×h; PrintWindow draws the window's frame into its top-left corner.
        unsafe {
            if PrintWindow(hwnd, surface.dc, 2) == 0 {
                None
            } else {
                scale_from(surface.dc, w, h, dw, dh)
            }
        }
    };
    let oversized = scratch_guard
        .as_ref()
        .map(|s| (s.w as i64) * (s.h as i64) > SCRATCH_KEEP_PIXELS)
        .unwrap_or(false);
    if oversized {
        // Do not keep a very large scratch surface around while idle.
        scratch_guard.take();
    }
    result
}

/// Downscales the w×h top-left area of `src_dc` into a fresh dw×dh snapshot.
unsafe fn scale_from(src_dc: HDC, w: i32, h: i32, dw: i32, dh: i32) -> Option<SnapshotImage> {
    let bi2 = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: dw,
        bi_height: -dh, // top-down
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        ..Default::default()
    };
    // SAFETY: GDI resources released before returning; pixel copy bounded by dw*dh.
    unsafe {
        let screen_dc = GetDC(0);
        let mut sbits: *mut c_void = std::ptr::null_mut();
        let scaled = CreateDIBSection(screen_dc, &bi2, 0, &mut sbits, 0, 0);
        let result = if scaled != 0 && !sbits.is_null() {
            let mem2 = CreateCompatibleDC(screen_dc);
            let old2 = SelectObject(mem2, scaled);
            SetStretchBltMode(mem2, 4); // HALFTONE
            SetBrushOrgEx(mem2, 0, 0, std::ptr::null_mut());
            StretchBlt(mem2, 0, 0, dw, dh, src_dc, 0, 0, w, h, SRCCOPY);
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
