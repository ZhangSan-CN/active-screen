//! Switcher panel layout and highlight interpolation, ported from
//! `SwitcherForm.ShowOn` / `OnAnimate` with the same arithmetic and order.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn roundf(r: RectF) -> Self {
        Self {
            x: r.x.round() as i32,
            y: r.y.round() as i32,
            w: r.w.round() as i32,
            h: r.h.round() as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const EMPTY: Self = Self {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };

    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn from_rect(r: Rect) -> Self {
        Self {
            x: r.x as f32,
            y: r.y as f32,
            w: r.w as f32,
            h: r.h as f32,
        }
    }
}

/// Source dimensions of one window's DWM thumbnail; `None` when the window is
/// minimized or its thumbnail could not be registered.
pub type SourceSize = Option<(i32, i32)>;

#[derive(Clone, Debug)]
pub struct LayoutMetrics {
    pub scale: f32,
    pub form_w: i32,
    pub form_h: i32,
    pub tiles: Vec<Rect>,
    pub previews: Vec<Rect>,
    pub widths: Vec<i32>,
}

impl LayoutMetrics {
    /// The preview keeps the window's shape inside its slot.
    pub fn fit_preview(&self, index: usize, src: SourceSize) -> Rect {
        let slot = self.previews[index];
        let Some((cx, cy)) = src else {
            return slot;
        };
        if cx <= 0 || cy <= 0 {
            return slot;
        }
        let k = (slot.w as f32 / cx as f32).min(slot.h as f32 / cy as f32);
        let w = (cx as f32 * k) as i32;
        let h = (cy as f32 * k) as i32;
        Rect::new(slot.x + (slot.w - w) / 2, slot.y + (slot.h - h) / 2, w, h)
    }
}

/// The panel never grows beyond 90% of the monitor work area. When more
/// windows are open than fit at the normal tile size, every tile shrinks
/// uniformly (previews, titles, icons and spacing) instead of the panel growing.
pub const MAX_PANEL_FRACTION: f32 = 0.9;
const MIN_SHRINK: f32 = 0.01;

/// Computes the fitted panel layout. `work` is the monitor work area
/// (x, y, w, h); `dpi_scale` is dpi/96. `LayoutMetrics::scale` is the effective
/// scale (including any shrink factor) used for drawing.
pub fn compute_layout(
    work: (i32, i32, i32, i32),
    dpi_scale: f32,
    sources: &[SourceSize],
) -> LayoutMetrics {
    let max_w = ((work.2 as f32) * MAX_PANEL_FRACTION) as i32;
    let max_h = ((work.3 as f32) * MAX_PANEL_FRACTION) as i32;
    let base = layout_at(work, dpi_scale, sources);
    if base.form_w <= max_w && base.form_h <= max_h {
        return base;
    }
    // Binary search the largest shrink factor whose layout still fits.
    let mut best = layout_at(work, dpi_scale * MIN_SHRINK, sources);
    if best.form_w > max_w || best.form_h > max_h {
        return best;
    }
    let mut lo = MIN_SHRINK;
    let mut hi = 1.0f32;
    // 16 halvings resolve the scale to ~0.00002 (far below one pixel even on
    // a 4K panel) while cutting the full layout passes by a third.
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        let m = layout_at(work, dpi_scale * mid, sources);
        if m.form_w <= max_w && m.form_h <= max_h {
            best = m;
            lo = mid;
        } else {
            hi = mid;
        }
    }
    best
}

fn layout_at(work: (i32, i32, i32, i32), scale: f32, sources: &[SourceSize]) -> LayoutMetrics {
    let s = |v: i32| (v as f32 * scale).round() as i32;
    let outer = s(14);
    let gap = s(4);
    let pad = s(8);
    let header = s(28);
    let thumb_h = s(150);
    let min_w = s(120);
    let max_w = s(300);
    let max_row = ((work.2 as f32) * 0.9) as i32 - 2 * outer;

    let mut widths = Vec::with_capacity(sources.len());
    for src in sources {
        let mut w = (thumb_h as f32 * 1.6f32) as i32;
        if let Some((cx, cy)) = *src {
            if cy > 0 {
                w = (thumb_h as f32 * (cx as f32) / (cy as f32)) as i32;
            }
        }
        widths.push(w.max(min_w).min(max_w));
    }

    // Wrap into rows, each row centered.
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut row_w = 0;
    for (i, &w) in widths.iter().enumerate() {
        let tw = w + 2 * pad;
        if !row.is_empty() && row_w + gap + tw > max_row {
            rows.push(std::mem::take(&mut row));
            row_w = 0;
        }
        row_w += (if row.is_empty() { 0 } else { gap }) + tw;
        row.push(i);
    }
    if !row.is_empty() {
        rows.push(row);
    }

    let tile_h = pad + header + thumb_h + pad;
    let mut form_w = s(320);
    for r in &rows {
        let mut w = 0;
        for &i in r {
            w += widths[i] + 2 * pad;
        }
        w += gap * (r.len() as i32 - 1);
        form_w = form_w.max(w + 2 * outer);
    }
    let form_h = if rows.is_empty() {
        s(80)
    } else {
        2 * outer + rows.len() as i32 * tile_h + (rows.len() as i32 - 1) * gap
    };

    let mut tiles = Vec::with_capacity(sources.len());
    let mut previews = Vec::with_capacity(sources.len());
    for (ri, r) in rows.iter().enumerate() {
        let mut w = 0;
        for &i in r {
            w += widths[i] + 2 * pad;
        }
        w += gap * (r.len() as i32 - 1);
        let mut x = (form_w - w) / 2;
        let y = outer + ri as i32 * (tile_h + gap);
        for &i in r {
            let tw = widths[i] + 2 * pad;
            tiles.push(Rect::new(x, y, tw, tile_h));
            previews.push(Rect::new(x + pad, y + pad + header, widths[i], thumb_h));
            x += tw + gap;
        }
    }

    LayoutMetrics {
        scale,
        form_w,
        form_h,
        tiles,
        previews,
        widths,
    }
}

/// Slide duration of the highlight between tiles.
pub const SLIDE_MS: f32 = 140.0;
pub const FADE_IN_MS: f32 = 90.0;
pub const FADE_OUT_MS: f32 = 160.0;

/// Ease-out cubic interpolation over the 140 ms highlight slide.
/// `elapsed_ms` is clamped to `[0, 140]`.
pub fn highlight_at(from: RectF, to: RectF, elapsed_ms: f32) -> (RectF, bool) {
    let t = (elapsed_ms / SLIDE_MS).clamp(0.0, 1.0);
    let k = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
    let mut rect = RectF::new(
        from.x + (to.x - from.x) * k,
        from.y + (to.y - from.y) * k,
        from.w + (to.w - from.w) * k,
        from.h + (to.h - from.h) * k,
    );
    if from.is_empty() {
        rect = to;
    }
    (rect, t >= 1.0)
}

/// Opacity for the fade timer. Returns `(alpha_0_to_1, finished)`.
pub fn fade_alpha(fade_in: bool, elapsed_ms: f32) -> (f32, bool) {
    let ms = if fade_in { FADE_IN_MS } else { FADE_OUT_MS };
    let t = (elapsed_ms as f64 / ms as f64).min(1.0);
    let alpha = if fade_in { t } else { 1.0 - t } as f32;
    (alpha, t >= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_list_uses_minimum_panel_size() {
        let m = compute_layout((0, 0, 1920, 1080), 1.0, &[]);
        assert_eq!(m.form_w, 320);
        assert_eq!(m.form_h, 80);
        assert!(m.tiles.is_empty());
        assert!(m.previews.is_empty());
    }

    #[test]
    fn widths_follow_window_aspect_and_clamp() {
        let m = compute_layout(
            (0, 0, 1920, 1080),
            1.0,
            &[Some((1600, 900)), None, Some((100, 900)), Some((1000, 100))],
        );
        assert_eq!(m.widths, vec![266, 240, 120, 300]);
    }

    #[test]
    fn dpi_scaling_rounds_metrics() {
        let m = compute_layout((0, 0, 1920, 1080), 1.5, &[Some((800, 600))]);
        assert_eq!(m.widths, vec![300]);
        // tile height = 8 + 28 + 150 + 8 = 194, scaled by 1.5 -> 291
        assert_eq!(m.tiles[0].h, 291);
    }

    #[test]
    fn rows_wrap_and_are_centered() {
        // 2 rows expected with narrow work area
        let m = compute_layout(
            (0, 0, 800, 600),
            1.0,
            &[Some((1600, 900)), Some((1600, 900)), Some((1600, 900))],
        );
        assert_eq!(m.tiles.len(), 3);
        assert_eq!(m.previews.len(), 3);
        // 3 tiles of width 266+16 wrap into rows [0,1] and [2].
        assert_eq!(m.tiles[0].y, m.tiles[1].y);
        assert!(m.tiles[2].y > m.tiles[0].y);
        let row_w = m.tiles[0].w + 4 + m.tiles[1].w;
        assert_eq!(m.tiles[0].x, (m.form_w - row_w) / 2);
        assert_eq!(m.tiles[2].x, (m.form_w - m.tiles[2].w) / 2);
    }

    #[test]
    fn highlight_eases_out_cubic() {
        let from = RectF::new(0.0, 0.0, 100.0, 50.0);
        let to = RectF::new(100.0, 0.0, 100.0, 50.0);
        let (mid, done) = highlight_at(from, to, 70.0);
        assert!(!done);
        assert!((mid.x - 87.5).abs() < 0.01);
        let (end, done) = highlight_at(from, to, 140.0);
        assert!(done);
        assert_eq!(end, to);
    }

    #[test]
    fn highlight_from_empty_jumps_to_target() {
        let to = RectF::new(10.0, 20.0, 30.0, 40.0);
        let (r, _) = highlight_at(RectF::EMPTY, to, 10.0);
        assert_eq!(r, to);
    }

    #[test]
    fn fade_timing_matches_baseline() {
        let (a, done) = fade_alpha(true, 45.0);
        assert!((a - 0.5).abs() < 0.001);
        assert!(!done);
        let (a, done) = fade_alpha(false, 160.0);
        assert_eq!(a, 0.0);
        assert!(done);
    }

    #[test]
    fn fit_preview_preserves_aspect_ratio() {
        let m = compute_layout((0, 0, 1920, 1080), 1.0, &[Some((800, 600))]);
        let slot = m.previews[0];
        let fit = m.fit_preview(0, Some((800, 600)));
        assert_eq!(fit.h, 150);
        assert_eq!(fit.w, 200);
        assert_eq!(fit.y, slot.y);
        assert_eq!(fit.x, slot.x + (slot.w - fit.w) / 2);
    }

    #[test]
    fn many_windows_shrink_instead_of_growing_past_work_area() {
        let sources: Vec<SourceSize> = (0..30).map(|_| Some((1600, 900))).collect();
        let work = (0, 0, 1920, 1080);
        let m = compute_layout(work, 1.0, &sources);
        assert_eq!(m.tiles.len(), 30);
        assert!(
            m.scale < 1.0,
            "shrink factor should engage, got {}",
            m.scale
        );
        assert!(m.form_w <= (1920.0 * 0.9) as i32);
        assert!(m.form_h <= (1080.0 * 0.9) as i32);
        for t in &m.tiles {
            assert!(t.x >= 0 && t.y >= 0);
            assert!(t.right() <= m.form_w && t.bottom() <= m.form_h);
        }
        // A normal number of windows keeps full size.
        let few: Vec<SourceSize> = (0..4).map(|_| Some((1600, 900))).collect();
        let normal = compute_layout(work, 1.0, &few);
        assert_eq!(normal.scale, 1.0);
    }

    #[test]
    fn tiny_thumbs_still_fit_for_many_items() {
        let sources: Vec<SourceSize> = (0..120).map(|_| None).collect();
        let m = compute_layout((0, 0, 1920, 1080), 1.5, &sources);
        assert_eq!(m.tiles.len(), 120);
        assert!(m.form_w <= (1920.0 * 0.9) as i32);
        assert!(m.form_h <= (1080.0 * 0.9) as i32);
        assert!(m.tiles.iter().all(|t| t.w > 0 && t.h > 0));
    }
}
