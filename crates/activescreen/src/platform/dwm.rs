//! DWM thumbnail and window attribute wrappers.

use super::*;

pub struct OwnedThumbnail(pub HTHUMBNAIL);

impl Drop for OwnedThumbnail {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: thumbnail registered for the lifetime of this value.
            unsafe {
                DwmUnregisterThumbnail(self.0);
            }
        }
    }
}

pub fn register_thumbnail(dest: HWND, src: HWND) -> Option<OwnedThumbnail> {
    let mut thumb: HTHUMBNAIL = 0;
    // SAFETY: valid window handles; out pointer valid.
    let hr = unsafe { DwmRegisterThumbnail(dest, src, &mut thumb) };
    if hr == 0 && thumb != 0 {
        Some(OwnedThumbnail(thumb))
    } else {
        None
    }
}

pub fn query_source_size(thumb: HTHUMBNAIL) -> Option<SIZE> {
    let mut size = SIZE::default();
    // SAFETY: valid thumbnail handle.
    let hr = unsafe { DwmQueryThumbnailSourceSize(thumb, &mut size) };
    if hr == 0 && size.cx > 0 && size.cy > 0 {
        Some(size)
    } else {
        None
    }
}

/// `dx/dy` destination rect, `opacity` 0..=255.
pub fn update_thumbnail(thumb: HTHUMBNAIL, x: i32, y: i32, w: i32, h: i32) {
    let props = DWM_THUMBNAIL_PROPERTIES {
        // destination | opacity | visible | whole window
        dw_flags: 0x1 | 0x4 | 0x8 | 0x10,
        rc_destination: RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        rc_source: RECT::default(),
        opacity: 255,
        f_visible: 1,
        f_source_client_area_only: 0,
    };
    // SAFETY: valid thumbnail handle and properties.
    unsafe {
        DwmUpdateThumbnailProperties(thumb, &props);
    }
}

pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0i32;
    // SAFETY: out pointer valid for 4 bytes.
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            4,
        )
    };
    hr == 0 && cloaked != 0
}

/// Rounded corners (DWMWCP_ROUND) and immersive dark mode, as in `OnHandleCreated`.
pub fn apply_switcher_attributes(hwnd: HWND) {
    let round = DWMWCP_ROUND;
    let dark = 1i32;
    // SAFETY: valid handle; pointers to 4-byte values.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const c_void,
            4,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            4,
        );
    }
}

// ---------------------------------------------------------------- acrylic glass

use std::ffi::c_void;

#[repr(C)]
struct AccentPolicy {
    accent_state: i32,
    accent_flags: i32,
    gradient_color: u32,
    animation_id: i32,
}

#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: i32,
    data: *mut c_void,
    size: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttributeData) -> i32;

/// Dark frosted-glass tint base alpha (out of 255).
pub const ACRYLIC_BASE_ALPHA: u8 = 0xCC;

/// Applies Windows' acrylic blur-behind (frosted glass) with a dark tint.
/// `alpha` is 0..=ACRYLIC_BASE_ALPHA and is used for fade in/out. Returns
/// false when the OS rejects the composition attribute (caller then paints an
/// opaque dark background instead).
pub fn apply_acrylic(hwnd: HWND, alpha: u8) -> bool {
    if hwnd == 0 {
        return false;
    }
    // GradientColor is 0xAABBGGRR: dark neutral gray tint, variable alpha.
    let color = ((alpha.min(ACRYLIC_BASE_ALPHA) as u32) << 24) | 0x0028_2828;
    let mut policy = AccentPolicy {
        accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
        accent_flags: 2,
        gradient_color: color,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttributeData {
        attribute: 19, // WCA_ACCENT_POLICY
        data: &mut policy as *mut AccentPolicy as *mut c_void,
        size: std::mem::size_of::<AccentPolicy>(),
    };
    // SAFETY: valid window handle and policy structure; the undocumented API
    // is resolved dynamically because the Windows SDK import library does not
    // export it.
    unsafe {
        let lib_name = wide("user32.dll");
        let module = LoadLibraryW(lib_name.as_ptr());
        if module == 0 {
            return false;
        }
        let proc_addr = GetProcAddress(
            module,
            c"SetWindowCompositionAttribute".as_ptr() as *const u8,
        );
        if proc_addr == 0 {
            FreeLibrary(module);
            return false;
        }
        let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc_addr);
        let ok = func(hwnd, &mut data) != 0;
        FreeLibrary(module);
        ok
    }
}

/// Asks Windows 11 for its native system backdrop (Acrylic / transient window
/// material, as used by Task View surfaces) instead of a custom blur.
pub fn apply_system_backdrop(hwnd: HWND) {
    let backdrop = 3i32; // DWMSBT_TRANSIENTWINDOW
    // SAFETY: valid window handle; 4-byte DWORD attribute value.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            38, // DWMWA_SYSTEMBACKDROP_TYPE
            &backdrop as *const i32 as *const c_void,
            4,
        );
    }
}
