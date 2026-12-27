//! The Alt+Tab switcher panel: borderless topmost no-activate layered window
//! with a frosted-glass background (captured desktop, box-blurred and tinted),
//! DWM live thumbnails for windows, cached snapshots for minimized ones, GDI
//! drawn tiles and a sliding highlight with fades.

use crate::app::MAIN_HWND;
use crate::platform::dwm::{self, OwnedThumbnail};
use crate::platform::*;
use crate::switcher::icons::IconRef;
use crate::switcher::snapshots::{self, SnapshotImage};
use activescreen_core::layout::{self, LayoutMetrics, Rect, RectF, SourceSize};
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
pub struct WindowItem {
    pub hwnd: HWND,
    pub title: Arc<[u16]>,
    pub icon: Option<IconRef>,
    /// Cached last frame for a minimized window, when one was captured.
    pub snapshot: Option<Arc<SnapshotImage>>,
}

/// Compositing surface: a top-down 32bpp DIB selected into a memory DC.
struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

// SAFETY: the raw GDI handle/pointer fields are only touched on the main
// (UI) thread while the global UI mutex is held.
unsafe impl Send for Canvas {}

impl Canvas {
    fn new(w: i32, h: i32) -> Option<Self> {
        let w = w.max(1);
        let h = h.max(1);
        let bi = BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h,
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
            Some(Self {
                dc,
                bmp,
                old,
                bits: bits as *mut u32,
                w,
                h,
            })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: releases the GDI objects created in `Canvas::new`.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct UiState {
    hwnd: HWND,
    visible: bool,
    items: Vec<WindowItem>,
    items_id: u64,
    monitor: HMONITOR,
    selected: i32,
    hover: i32,
    scale: f32,
    font: HFONT,
    font_scale: f32,
    thumbs: Vec<Option<OwnedThumbnail>>,
    sources: Vec<SourceSize>,
    metrics: Option<LayoutMetrics>,
    hl: RectF,
    hl_from: RectF,
    hl_to: RectF,
    hl_start: Option<Instant>,
    anim_on: bool,
    fade: i32, // 1 fading in, -1 fading out, 0 steady
    fade_start: Instant,
    canvas: Option<Canvas>,
    origin: POINT,
}

static UI: Mutex<Option<UiState>> = Mutex::new(None);
static CLASS_REGISTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const CLASS_NAME: &str = "ActiveScreenSwitcher";
/// Win11 switcher style dark translucent surface (compact centered panel).
const BG_ALPHA: u32 = 0xE0;
const BG_PIXEL: u32 = (BG_ALPHA << 24) | 0x0020_2020;

fn register_class() {
    if CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
        return;
    }
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let name = wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfn_wnd_proc: ui_wnd_proc as *const () as usize,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinstance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 0,
        lpsz_menu_name: std::ptr::null(),
        lpsz_class_name: name.as_ptr(),
        h_icon_sm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

/// Creates the layered panel window once; returns its handle.
pub fn ensure_created() -> Option<HWND> {
    if let Ok(guard) = UI.lock() {
        if let Some(st) = guard.as_ref() {
            return Some(st.hwnd);
        }
    }
    register_class();
    let name = wide(CLASS_NAME);
    let ex_style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_LAYERED;
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    // SAFETY: class registered above; no parent/menu.
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return None;
    }
    dwm::apply_switcher_attributes(hwnd);
    dwm::apply_system_backdrop(hwnd);
    if let Ok(mut guard) = UI.lock() {
        *guard = Some(UiState {
            hwnd,
            visible: false,
            items: Vec::new(),
            items_id: 0,
            monitor: 0,
            selected: -1,
            hover: -1,
            scale: 1.0,
            font: 0,
            font_scale: 0.0,
            thumbs: Vec::new(),
            sources: Vec::new(),
            metrics: None,
            hl: RectF::EMPTY,
            hl_from: RectF::EMPTY,
            hl_to: RectF::EMPTY,
            hl_start: None,
            anim_on: false,
            fade: 0,
            fade_start: Instant::now(),
            canvas: None,
            origin: POINT::default(),
        });
    }
    Some(hwnd)
}

fn release_thumbs(st: &mut UiState) {
    st.thumbs.clear();
    st.sources.clear();
}

fn stop_anim(st: &mut UiState) {
    if st.anim_on {
        // SAFETY: timer id 1 owned by this window.
        unsafe {
            KillTimer(st.hwnd, 1);
        }
        st.anim_on = false;
    }
}

fn start_anim(st: &mut UiState) {
    if !st.anim_on {
        // SAFETY: timer id 1 on our window; no callback procedure needed.
        unsafe {
            SetTimer(st.hwnd, 1, 16, None);
        }
        st.anim_on = true;
    }
}

impl UiState {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn showing(&self, monitor: HMONITOR, items_id: u64) -> bool {
        self.visible && self.fade >= 0 && monitor == self.monitor && items_id == self.items_id
    }

    fn highlight_for(&self, i: i32) -> RectF {
        if i < 0 {
            return RectF::EMPTY;
        }
        match self.metrics.as_ref().and_then(|m| m.tiles.get(i as usize)) {
            Some(t) => RectF::from_rect(*t),
            None => RectF::EMPTY,
        }
    }

    fn set_selected_locked(&mut self, i: i32) {
        if i == self.selected {
            return;
        }
        self.selected = i;
        self.hl_from = self.hl;
        self.hl_to = self.highlight_for(i);
        self.hl_start = Some(Instant::now());
        start_anim(self);
    }

    fn hide_locked(&mut self) {
        self.fade = 0;
        stop_anim(self);
        self.visible = false;
        // SAFETY: valid handle, SW_HIDE.
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        release_thumbs(self);
    }

    fn fade_out_locked(&mut self) {
        if !self.visible || self.fade < 0 {
            return;
        }
        self.fade = -1;
        self.fade_start = Instant::now();
        start_anim(self);
    }
}

/// Creates the layered window ahead of time so the first Alt+Tab does not pay
/// for window creation and font setup.
pub fn prewarm() {
    let _ = ensure_created();
}

pub fn is_visible() -> bool {
    UI.lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.visible))
        .unwrap_or(false)
}

fn fade_byte(st: &UiState) -> u8 {
    if st.fade == 0 {
        return 255;
    }
    let elapsed = st.fade_start.elapsed().as_secs_f32() * 1000.0;
    let (alpha, _) = layout::fade_alpha(st.fade > 0, elapsed);
    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Rebuilds the layered surface: blurred backdrop + opaque tiles/text, then
/// applies rounded-corner alpha. Does not present yet.
fn render_locked(st: &mut UiState) {
    let Some((w, h)) = st.metrics.as_ref().map(|m| (m.form_w, m.form_h)) else {
        return;
    };
    let n = (w as usize) * (h as usize);
    let need_new = st
        .canvas
        .as_ref()
        .map(|c| c.w != w || c.h != h)
        .unwrap_or(true);
    if need_new {
        st.canvas = Canvas::new(w, h);
    }
    let mut canvas = st.canvas.take();
    if let Some(canvas) = canvas.as_mut() {
        // SAFETY: `canvas.bits` points to `w*h` writable pixels while alive.
        unsafe {
            let px = std::slice::from_raw_parts_mut(canvas.bits, n);
            // Uniform dark translucent surface; Windows' native backdrop shows
            // through it where the system supports it.
            px.fill(BG_PIXEL);
        }
        draw_content(canvas.dc, st, w, h);
        let radius = (10.0 * st.scale).clamp(4.0, 20.0) as i32;
        // SAFETY: GDI leaves the alpha byte unspecified; set the translucent
        // panel alpha and carve the four rounded corner squares.
        unsafe {
            let px = std::slice::from_raw_parts_mut(canvas.bits, n);
            for p in px.iter_mut() {
                *p = (*p & 0x00FF_FFFF) | (BG_ALPHA << 24);
            }
            let rr = radius as f32;
            let base = BG_ALPHA as f32;
            let carve = |px: &mut [u32], x0: i32, cx: f32, y0: i32, cy: f32| {
                for yy in y0..(y0 + radius).min(h) {
                    for xx in x0..(x0 + radius).min(w) {
                        let dx = xx as f32 + 0.5 - cx;
                        let dy = yy as f32 + 0.5 - cy;
                        let a = ((rr - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) * base)
                            .round() as u8;
                        let idx = (yy * w + xx) as usize;
                        px[idx] = (px[idx] & 0x00FF_FFFF) | ((a as u32) << 24);
                    }
                }
            };
            carve(px, 0, rr, 0, rr);
            carve(px, w - radius, w as f32 - rr, 0, rr);
            carve(px, 0, rr, h - radius, h as f32 - rr);
            carve(px, w - radius, w as f32 - rr, h - radius, h as f32 - rr);
        }
    }
    st.canvas = canvas;
}

/// Presents the composited surface with a constant alpha (fade) via
/// `UpdateLayeredWindow`.
fn present_locked(st: &UiState, alpha: u8) {
    let Some(canvas) = st.canvas.as_ref() else {
        return;
    };
    let blend = BLENDFUNCTION {
        blend_op: 0, // AC_SRC_OVER
        blend_flags: 0,
        source_constant_alpha: alpha,
        alpha_format: 1, // AC_SRC_ALPHA
    };
    let size = SIZE {
        cx: canvas.w,
        cy: canvas.h,
    };
    let src = POINT::default();
    let dst = st.origin;
    // SAFETY: layered window update with our DIB surface; all pointers valid.
    unsafe {
        let screen = GetDC(0);
        UpdateLayeredWindow(
            st.hwnd, screen, &dst, &size, canvas.dc, &src, 0, &blend, ULW_ALPHA,
        );
        ReleaseDC(0, screen);
    }
}

fn render_and_present_locked(st: &mut UiState) {
    render_locked(st);
    let alpha = fade_byte(st);
    present_locked(st, alpha);
}

/// Same as `SwitcherForm.ShowOn`; `items_id` identifies the item list instance.
pub fn show_on(monitor: HMONITOR, items: &[WindowItem], selected: i32, items_id: u64) {
    if ensure_created().is_none() {
        return;
    }
    let Ok(mut guard) = UI.lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    if st.showing(monitor, items_id) {
        st.set_selected_locked(selected);
        return;
    }
    let was_visible = st.visible;
    release_thumbs(st);
    st.items = items.to_vec();
    st.items_id = items_id;
    st.monitor = monitor;
    st.selected = selected;
    st.hover = -1;

    let dpi_scale = crate::platform::monitor::dpi_for_monitor(monitor)
        .map(|(x, _)| x as f32 / 96.0)
        .unwrap_or(1.0);
    let work = crate::platform::monitor::work_rect(monitor);

    // Register DWM thumbnails (minimized windows may succeed on Windows 11 too;
    // otherwise they fall back to a cached snapshot or the app icon).
    let mut thumbs: Vec<Option<OwnedThumbnail>> = Vec::with_capacity(items.len());
    let mut sources: Vec<SourceSize> = Vec::with_capacity(items.len());
    for it in items {
        let mut source: SourceSize = None;
        let mut owned = None;
        if let Some(thumb) = dwm::register_thumbnail(st.hwnd, it.hwnd) {
            if let Some(sz) = dwm::query_source_size(thumb.0) {
                if sz.cy > 0 && sz.cx > 0 {
                    source = Some((sz.cx, sz.cy));
                    owned = Some(thumb);
                }
            }
        }
        thumbs.push(owned);
        sources.push(source);
    }

    let metrics = layout::compute_layout(
        (work.left, work.top, work.width(), work.height()),
        dpi_scale,
        &sources,
    );
    // Effective scale: dpi scale times any shrink factor.
    st.scale = metrics.scale;

    if (st.font_scale - st.scale).abs() > 0.0005 || st.font == 0 {
        if st.font != 0 {
            // SAFETY: font created by us.
            unsafe {
                DeleteObject(st.font);
            }
            st.font = 0;
        }
        let font_height = -((12.0 * st.scale).round() as i32).max(1);
        let face = wide("Segoe UI");
        // SAFETY: valid face string.
        st.font = unsafe {
            CreateFontW(
                font_height,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5, // CLEARTYPE_QUALITY
                0,
                face.as_ptr(),
            )
        };
        st.font_scale = st.scale;
    }

    for (i, thumb) in thumbs.iter().enumerate() {
        if let Some(thumb) = thumb {
            let fit = metrics.fit_preview(i, sources[i]);
            dwm::update_thumbnail(thumb.0, fit.x, fit.y, fit.w, fit.h);
        }
    }

    let bx = work.left + (work.width() - metrics.form_w) / 2;
    let by = work.top + (work.height() - metrics.form_h) / 2;
    let form_w = metrics.form_w;
    let form_h = metrics.form_h;
    st.thumbs = thumbs;
    st.sources = sources;
    st.metrics = Some(metrics);
    st.hl = st.highlight_for(selected);
    st.hl_from = st.hl;
    st.hl_to = st.hl;
    st.origin = POINT { x: bx, y: by };

    if !was_visible {
        st.fade = 0;
        st.visible = true;
    }
    // Position (and raise topmost) without showing yet, so the first frame is
    // composited before the window becomes visible: no blank flash.
    // SAFETY: valid handles and SWP flags from baseline.
    unsafe {
        SetWindowPos(
            st.hwnd,
            HWND_TOPMOST,
            bx,
            by,
            form_w,
            form_h,
            SWP_NOACTIVATE,
        );
    }
    render_locked(st);
    if !was_visible || st.fade < 0 {
        st.fade = 1;
        st.fade_start = Instant::now();
        start_anim(st);
    }
    let alpha = fade_byte(st);
    present_locked(st, alpha);
    if !was_visible {
        // SAFETY: show without activating after the surface is ready.
        unsafe {
            ShowWindow(st.hwnd, 4); // SW_SHOWNOACTIVATE
        }
    }
}

pub fn set_selected(i: i32) {
    if let Ok(mut guard) = UI.lock() {
        if let Some(st) = guard.as_mut() {
            st.set_selected_locked(i);
        }
    }
}

pub fn fade_out() {
    if let Ok(mut guard) = UI.lock() {
        if let Some(st) = guard.as_mut() {
            st.fade_out_locked();
        }
    }
}

pub fn hide() {
    if let Ok(mut guard) = UI.lock() {
        if let Some(st) = guard.as_mut() {
            st.hide_locked();
        }
    }
}

// ------------------------------------------------------------------- drawing

unsafe fn rounded_fill(hdc: HDC, r: Rect, radius: i32, color: u32) {
    let rgn = unsafe {
        CreateRoundRectRgn(
            r.x,
            r.y,
            r.x + r.w + 1,
            r.y + r.h + 1,
            radius * 2,
            radius * 2,
        )
    };
    let brush = unsafe { CreateSolidBrush(color) };
    if rgn != 0 && brush != 0 {
        unsafe {
            FillRgn(hdc, rgn, brush);
        }
    }
    if brush != 0 {
        unsafe {
            DeleteObject(brush);
        }
    }
    if rgn != 0 {
        unsafe {
            DeleteObject(rgn);
        }
    }
}

unsafe fn rounded_frame(hdc: HDC, r: Rect, radius: i32, color: u32, width: i32) {
    let rgn = unsafe {
        CreateRoundRectRgn(
            r.x,
            r.y,
            r.x + r.w + 1,
            r.y + r.h + 1,
            radius * 2,
            radius * 2,
        )
    };
    let brush = unsafe { CreateSolidBrush(color) };
    if rgn != 0 && brush != 0 {
        unsafe {
            FrameRgn(hdc, rgn, brush, width, width);
        }
    }
    if brush != 0 {
        unsafe {
            DeleteObject(brush);
        }
    }
    if rgn != 0 {
        unsafe {
            DeleteObject(rgn);
        }
    }
}

/// Draws one tile's icon/title header and preview placeholder (or cached
/// snapshot) at its absolute rect inside the panel.
unsafe fn draw_tile_content(hdc: HDC, st: &UiState, i: usize, tile: Rect) {
    let Some(metrics) = st.metrics.as_ref() else {
        return;
    };
    let Some(item) = st.items.get(i) else {
        return;
    };
    // SAFETY: GDI drawing into our DIB memory DC with valid handles.
    unsafe {
        let pad = st.s(8);
        let header = st.s(28);
        let icon = st.s(16).max(1);
        if let Some(icon_ref) = &item.icon {
            DrawIconEx(
                hdc,
                tile.x + pad,
                tile.y + pad + (header - icon) / 2 - st.s(2),
                icon_ref.hicon,
                icon,
                icon,
                0,
                0,
                DI_NORMAL,
            );
        }
        if !item.title.is_empty() {
            let mut tr = RECT {
                left: tile.x + pad + icon + st.s(8),
                top: tile.y + pad,
                right: tile.x + pad + icon + st.s(8) + (tile.w - 2 * pad - icon - st.s(8)),
                bottom: tile.y + pad + header - st.s(4),
            };
            DrawTextW(
                hdc,
                item.title.as_ptr(),
                -1,
                &mut tr,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }
        let no_thumb = st.thumbs.get(i).map(|t| t.is_none()).unwrap_or(true);
        if no_thumb {
            if let Some(&p) = metrics.previews.get(i) {
                if let Some(snap) = &item.snapshot {
                    // Minimized window: last captured frame instead of a blank tile.
                    snapshots::draw_snapshot(hdc, p, snap);
                } else {
                    rounded_fill(hdc, p, st.s(4).max(1), rgb(44, 44, 44));
                    let big = st.s(48).max(1);
                    if let Some(icon_ref) = &item.icon {
                        DrawIconEx(
                            hdc,
                            p.x + (p.w - big) / 2,
                            p.y + (p.h - big) / 2,
                            icon_ref.hicon,
                            big,
                            big,
                            0,
                            0,
                            DI_NORMAL,
                        );
                    }
                }
            }
        }
    }
}

/// Draws the whole mosaic: background, hover/highlight fills, and every tile.
fn draw_content(hdc: HDC, st: &UiState, cw: i32, ch: i32) {
    // SAFETY: GDI drawing into our DIB memory DC.
    unsafe {
        if st.items.is_empty() {
            if st.font != 0 {
                SelectObject(hdc, st.font);
            }
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, rgb(255, 255, 255));
            let text = wide("此屏幕没有窗口");
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: cw,
                bottom: ch,
            };
            DrawTextW(
                hdc,
                text.as_ptr(),
                -1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        } else if let Some(metrics) = st.metrics.as_ref() {
            let radius = st.s(8).max(1);
            if st.hover >= 0 && (st.hover as usize) < metrics.tiles.len() && st.hover != st.selected
            {
                let tile = metrics.tiles[st.hover as usize];
                rounded_fill(hdc, tile, radius, rgb(46, 46, 46));
            }
            if !st.hl.is_empty() {
                let hl = Rect::roundf(st.hl);
                rounded_fill(hdc, hl, radius, rgb(52, 52, 52));
                let pen_w = ((2.5 * st.scale).round() as i32).max(2);
                rounded_frame(hdc, hl, radius, rgb(235, 235, 235), pen_w);
            }
            if st.font != 0 {
                SelectObject(hdc, st.font);
            }
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, rgb(255, 255, 255));
            for (i, _) in st.items.iter().enumerate() {
                let Some(&tile) = metrics.tiles.get(i) else {
                    break;
                };
                draw_tile_content(hdc, st, i, tile);
            }
        }
    }
}

/// Bounds of a possibly fractional highlight rect, padded for the frame pen
/// and antialiasing so the previous frame is fully erased.
fn cover_rect(r: RectF) -> Option<Rect> {
    if r.is_empty() {
        return None;
    }
    let x = r.x.floor() as i32 - 2;
    let y = r.y.floor() as i32 - 2;
    let right = (r.x + r.w).ceil() as i32 + 2;
    let bottom = (r.y + r.h).ceil() as i32 + 2;
    Some(Rect::new(x, y, right - x, bottom - y))
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Clips `r` to the canvas, keeping the rounded corner squares untouched so
/// their carved alpha never gets overwritten by a partial redraw.
fn clamp_to_canvas(r: Rect, w: i32, h: i32, inset: i32) -> Option<Rect> {
    let x = r.x.max(inset);
    let y = r.y.max(inset);
    let right = r.right().min(w - inset);
    let bottom = r.bottom().min(h - inset);
    if right > x && bottom > y {
        Some(Rect::new(x, y, right - x, bottom - y))
    } else {
        None
    }
}

/// Re-composites only `regions` (tile rects or the sliding highlight): clears
/// them to the panel background, redraws the tiles overlapping them and
/// re-applies the constant alpha there, instead of rebuilding the whole
/// canvas on every animation or hover frame.
fn redraw_regions_locked(st: &mut UiState, regions: &[Rect]) {
    let Some(metrics) = st.metrics.as_ref() else {
        return;
    };
    let (cw, ch) = (metrics.form_w, metrics.form_h);
    if st.canvas.is_none() {
        return;
    }
    let radius = (10.0 * st.scale).clamp(4.0, 20.0) as i32;
    let mut dirty: Vec<Rect> = Vec::new();
    for &r in regions {
        if let Some(c) = clamp_to_canvas(r, cw, ch, radius) {
            dirty.push(c);
        }
    }
    if dirty.is_empty() {
        return;
    }
    let hits: Vec<usize> = metrics
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| dirty.iter().any(|d| rects_intersect(**t, *d)))
        .map(|(i, _)| i)
        .collect();
    let hover = st.hover;
    let selected = st.selected;
    let hl_rect = Rect::roundf(st.hl);
    let hl_nonempty = !st.hl.is_empty();
    let pen_w = ((2.5 * st.scale).round() as i32).max(2);
    let Some(canvas) = st.canvas.take() else {
        return;
    };
    // SAFETY: GDI drawing into our DIB memory DC and direct pixel access to
    // its top-down 32bpp buffer, both owned by `canvas`.
    unsafe {
        let bg = CreateSolidBrush(rgb(32, 32, 32));
        if bg != 0 {
            for d in &dirty {
                let rc = RECT {
                    left: d.x,
                    top: d.y,
                    right: d.right(),
                    bottom: d.bottom(),
                };
                FillRect(canvas.dc, &rc, bg);
            }
            DeleteObject(bg);
        }
        if hover >= 0 && hover != selected {
            if let Some(&tile) = metrics.tiles.get(hover as usize) {
                if dirty.iter().any(|d| rects_intersect(tile, *d)) {
                    rounded_fill(canvas.dc, tile, radius, rgb(46, 46, 46));
                }
            }
        }
        if hl_nonempty && dirty.iter().any(|d| rects_intersect(hl_rect, *d)) {
            rounded_fill(canvas.dc, hl_rect, radius, rgb(52, 52, 52));
            rounded_frame(canvas.dc, hl_rect, radius, rgb(235, 235, 235), pen_w);
        }
        if st.font != 0 {
            SelectObject(canvas.dc, st.font);
        }
        SetBkMode(canvas.dc, TRANSPARENT);
        SetTextColor(canvas.dc, rgb(255, 255, 255));
        for &i in &hits {
            if let Some(&tile) = metrics.tiles.get(i) {
                draw_tile_content(canvas.dc, st, i, tile);
            }
        }
        let px = std::slice::from_raw_parts_mut(canvas.bits, (cw as usize) * (ch as usize));
        for d in &dirty {
            for y in d.y..d.bottom() {
                let row = (y * cw) as usize;
                for x in d.x..d.right() {
                    let p = &mut px[row + x as usize];
                    *p = (*p & 0x00FF_FFFF) | (BG_ALPHA << 24);
                }
            }
        }
    }
    st.canvas = Some(canvas);
}

/// Redraws dirty tile regions and presents the surface in one update.
fn refresh_tiles_locked(st: &mut UiState, regions: &[Rect]) {
    redraw_regions_locked(st, regions);
    let alpha = fade_byte(st);
    present_locked(st, alpha);
}

fn hit_test(st: &UiState, x: i32, y: i32) -> i32 {
    let Some(metrics) = st.metrics.as_ref() else {
        return -1;
    };
    for (i, t) in metrics.tiles.iter().enumerate() {
        if t.contains(x, y) {
            return i as i32;
        }
    }
    -1
}

/// Repaints just the tiles whose hover state changed.
fn hover_changed_locked(st: &mut UiState, old: i32, new: i32) {
    let mut regions: Vec<Rect> = Vec::new();
    if let Some(metrics) = st.metrics.as_ref() {
        for i in [old, new] {
            if i >= 0 {
                if let Some(&t) = metrics.tiles.get(i as usize) {
                    regions.push(t);
                }
            }
        }
    }
    if regions.is_empty() {
        render_and_present_locked(st);
    } else {
        refresh_tiles_locked(st, &regions);
    }
}

fn animate_tick() {
    let Ok(mut guard) = UI.lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    let mut busy = false;
    let mut regions: Vec<Rect> = Vec::new();
    if let Some(start) = st.hl_start {
        let old = st.hl;
        let elapsed = start.elapsed().as_secs_f32() * 1000.0;
        let (rect, done) = layout::highlight_at(st.hl_from, st.hl_to, elapsed);
        st.hl = if st.hl_from.is_empty() {
            st.hl_to
        } else {
            rect
        };
        if old != st.hl {
            if let Some(r) = cover_rect(old) {
                regions.push(r);
            }
            if let Some(r) = cover_rect(st.hl) {
                regions.push(r);
            }
        }
        if done {
            st.hl_start = None;
        } else {
            busy = true;
        }
    }
    if !regions.is_empty() {
        redraw_regions_locked(st, &regions);
    }
    if st.fade != 0 {
        let elapsed = st.fade_start.elapsed().as_secs_f32() * 1000.0;
        let fade_in = st.fade > 0;
        let (alpha, done) = layout::fade_alpha(fade_in, elapsed);
        let byte = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        present_locked(st, byte);
        if done {
            if !fade_in {
                st.hide_locked();
                return;
            }
            st.fade = 0;
            present_locked(st, 255);
        } else {
            busy = true;
        }
    } else if !regions.is_empty() {
        present_locked(st, 255);
    }
    if !busy {
        stop_anim(st);
    }
}

unsafe extern "system" fn ui_wnd_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            // Content is pushed with UpdateLayeredWindow; just validate.
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: BeginPaint/EndPaint bracket for this message.
            unsafe {
                let _ = BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_TIMER => {
            if wparam == 1 {
                animate_tick();
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mut tme = TRACKMOUSEEVENT {
                cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dw_flags: TME_LEAVE,
                hwnd_track: hwnd,
                dw_hover_time: 0,
            };
            // SAFETY: valid tracking structure.
            unsafe {
                TrackMouseEvent(&mut tme);
            }
            if let Ok(mut guard) = UI.lock() {
                if let Some(st) = guard.as_mut() {
                    let h = hit_test(st, x, y);
                    if h != st.hover {
                        let old = st.hover;
                        st.hover = h;
                        hover_changed_locked(st, old, h);
                    }
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Ok(mut guard) = UI.lock() {
                if let Some(st) = guard.as_mut() {
                    if st.hover != -1 {
                        let old = st.hover;
                        st.hover = -1;
                        hover_changed_locked(st, old, -1);
                    }
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            if let Ok(guard) = UI.lock() {
                if let Some(st) = guard.as_ref() {
                    let h = hit_test(st, x, y);
                    if h >= 0 {
                        let main = MAIN_HWND.load(Ordering::Relaxed);
                        if main != 0 {
                            // SAFETY: posts a click notification to the main window.
                            unsafe {
                                PostMessageW(main, WM_APP_CLICK, h as usize, 0);
                            }
                        }
                    }
                }
            }
            0
        }
        WM_DPICHANGED => 0,
        WM_MOUSEACTIVATE => 3, // MA_NOACTIVATE
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod bench_tests {
    use super::*;
    use std::time::Instant;

    fn make_state(n: usize) -> UiState {
        let hwnd = ensure_created().expect("window");
        let monitor = crate::platform::monitor::cursor_monitor();
        // Fixed synthetic 1920x1080 work area so every run measures the same
        // panel: 12 tiles -> 1454x618 at 100% scale.
        let sources: Vec<SourceSize> = vec![Some((1600, 900)); n];
        let metrics = layout::compute_layout((0, 0, 1920, 1080), 1.0, &sources);
        let scale = metrics.scale;
        let items: Vec<WindowItem> = (0..n)
            .map(|i| WindowItem {
                hwnd: 0,
                title: format!("窗口 {i} — 示例标题 Window Title")
                    .encode_utf16()
                    .collect::<Vec<u16>>()
                    .into(),
                icon: None,
                snapshot: None,
            })
            .collect();
        let font_height = -((12.0 * scale).round() as i32).max(1);
        let face = wide("Segoe UI");
        let font = unsafe {
            CreateFontW(
                font_height,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                face.as_ptr(),
            )
        };
        let canvas = Canvas::new(metrics.form_w, metrics.form_h);
        let hl = RectF::from_rect(metrics.tiles[0]);
        UiState {
            hwnd,
            visible: true,
            items,
            items_id: 1,
            monitor,
            selected: 0,
            hover: -1,
            scale,
            font,
            font_scale: scale,
            thumbs: (0..n).map(|_| None).collect(),
            sources,
            metrics: Some(metrics),
            hl,
            hl_from: hl,
            hl_to: hl,
            hl_start: None,
            anim_on: false,
            fade: 0,
            fade_start: Instant::now(),
            canvas,
            origin: POINT::default(),
        }
    }

    #[test]
    fn bench_ui_frames() {
        let mut st = make_state(12);
        let (w, h) = st.metrics.as_ref().map(|m| (m.form_w, m.form_h)).unwrap();
        eprintln!("[bench] panel {w}x{h} px, 12 items, scale={}", st.scale);

        // warmup
        for _ in 0..3 {
            render_locked(&mut st);
            present_locked(&st, 255);
        }
        let iters = 30u32;
        let t0 = Instant::now();
        for _ in 0..iters {
            render_locked(&mut st);
            present_locked(&st, 255);
        }
        let full = t0.elapsed().as_secs_f64() * 1000.0 / iters as f64;
        eprintln!("[bench] full_frame_ms = {full:.3}");

        let tiles = st.metrics.as_ref().unwrap().tiles.clone();
        let from = RectF::from_rect(tiles[0]);
        let to = RectF::from_rect(tiles[5]);
        let frames = 15;
        let lerp = |f: f32| {
            RectF::new(
                from.x + (to.x - from.x) * f,
                from.y + (to.y - from.y) * f,
                from.w + (to.w - from.w) * f,
                from.h + (to.h - from.h) * f,
            )
        };

        // Highlight slide, full recomposite per tick (previous implementation).
        st.hl = from;
        let t_full = Instant::now();
        for i in 0..frames {
            st.hl = lerp(i as f32 / (frames - 1) as f32);
            render_locked(&mut st);
            present_locked(&st, 255);
        }
        let anim_full = t_full.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        eprintln!(
            "[bench] anim_full_frame_ms = {anim_full:.3} (15 frames total {:.2} ms)",
            anim_full * frames as f64
        );

        // Highlight slide, dirty tile regions per tick (optimized path).
        st.hl = from;
        let t_dirty = Instant::now();
        for i in 0..frames {
            let old = st.hl;
            st.hl = lerp(i as f32 / (frames - 1) as f32);
            let mut regions = Vec::new();
            if let Some(r) = cover_rect(old) {
                regions.push(r);
            }
            if let Some(r) = cover_rect(st.hl) {
                regions.push(r);
            }
            redraw_regions_locked(&mut st, &regions);
            present_locked(&st, 255);
        }
        let anim_dirty = t_dirty.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        eprintln!(
            "[bench] anim_dirty_frame_ms = {anim_dirty:.3} (15 frames total {:.2} ms)",
            anim_dirty * frames as f64
        );

        // fade present-only frames
        let t2 = Instant::now();
        for i in 0..15u32 {
            present_locked(&st, (i * 17) as u8);
        }
        let fade = t2.elapsed().as_secs_f64() * 1000.0 / 15.0;
        eprintln!("[bench] fade_present_ms = {fade:.3}");
        if st.font != 0 {
            unsafe { DeleteObject(st.font) };
        }
    }
}
