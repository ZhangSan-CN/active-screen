//! Large, sharp app icons from the executable, falling back to the window's own icon.

use crate::platform::*;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

#[derive(Clone, Copy, Debug)]
pub struct IconRef {
    pub hicon: HICON,
    pub owned: bool,
}

const MAX_HWND_CACHE: usize = 64;
const MAX_PATH_CACHE: usize = 96;

pub struct IconCache {
    by_path: HashMap<String, IconRef>,
    /// `(lower-case exe path, icon)` per window, so repeat lookups (every
    /// Alt+Tab list build, hover) do not open the process again.
    by_hwnd: HashMap<HWND, (String, IconRef)>,
    generic: Option<IconRef>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            by_path: HashMap::new(),
            by_hwnd: HashMap::new(),
            generic: None,
        }
    }

    pub fn get(&mut self, hwnd: HWND) -> Option<IconRef> {
        if let Some((_, icon)) = self.by_hwnd.get(&hwnd) {
            return Some(*icon);
        }
        let Some(path) = exe_path_for(hwnd) else {
            return from_window(hwnd).or_else(|| self.generic_icon());
        };
        let key = path.to_ascii_lowercase();
        let icon = match self.path_icon(&key, &path, hwnd) {
            Some(icon) => icon,
            None => self.generic_icon()?,
        };
        if hwnd != 0 {
            self.by_hwnd.insert(hwnd, (key, icon));
            self.trim();
        }
        Some(icon)
    }

    fn path_icon(&mut self, key: &str, path: &str, hwnd: HWND) -> Option<IconRef> {
        if let Some(icon) = self.by_path.get(key) {
            return Some(*icon);
        }
        let icon = from_shell(path).or_else(|| from_window(hwnd))?;
        self.by_path.insert(key.to_owned(), icon);
        Some(icon)
    }

    /// Keeps both caches bounded: drops dead windows first, then destroys
    /// icons whose exe path is no longer referenced by any cached window.
    fn trim(&mut self) {
        if self.by_hwnd.len() > MAX_HWND_CACHE {
            self.by_hwnd.retain(|&h, _| window::is_window(h));
            if self.by_hwnd.len() > MAX_HWND_CACHE {
                self.by_hwnd.clear();
            }
        }
        if self.by_path.len() > MAX_PATH_CACHE {
            let live: HashSet<String> = self.by_hwnd.values().map(|(key, _)| key.clone()).collect();
            let mut removed: Vec<IconRef> = Vec::new();
            self.by_path.retain(|key, icon| {
                if live.contains(key) {
                    true
                } else {
                    removed.push(*icon);
                    false
                }
            });
            for icon in removed {
                if icon.owned && icon.hicon != 0 {
                    // SAFETY: owned icon created by the shell lookup.
                    unsafe {
                        DestroyIcon(icon.hicon);
                    }
                }
            }
        }
    }

    fn generic_icon(&mut self) -> Option<IconRef> {
        if self.generic.is_none() {
            // SAFETY: IDI_APPLICATION is a shared stock icon; not owned by us.
            let hicon = unsafe { LoadIconW(0, ICON_APP as *const u16) } as HICON;
            if hicon != 0 {
                self.generic = Some(IconRef {
                    hicon,
                    owned: false,
                });
            }
        }
        self.generic
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for icon in self.by_path.values() {
            if icon.owned && icon.hicon != 0 {
                // SAFETY: owned icon created by GetIcon/SHGetFileInfo path.
                unsafe {
                    DestroyIcon(icon.hicon);
                }
            }
        }
    }
}

/// Store apps live in ApplicationFrameHost; the real app owns the inner CoreWindow.
pub fn exe_path_for(hwnd: HWND) -> Option<String> {
    let mut h = hwnd;
    if window::get_class(h) == "ApplicationFrameWindow" {
        let inner = window::find_window_ex(h, 0, "Windows.UI.Core.CoreWindow", None);
        if inner != 0 {
            h = inner;
        }
    }
    let pid = window::window_pid(h);
    process::process_path(pid)
}

fn from_shell(path: &str) -> Option<IconRef> {
    let path_w = wide(path);
    let mut info = SHFILEINFO {
        h_icon: 0,
        i_icon: 0,
        dw_attributes: 0,
        sz_display_name: [0; 260],
        sz_type_name: [0; 80],
    };
    // SAFETY: valid UTF-16 path and struct out pointer.
    let res = unsafe {
        SHGetFileInfoW(
            path_w.as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFO>() as u32,
            SHGFI_SYSICONINDEX,
        )
    };
    if res == 0 {
        return None;
    }
    if let Some(jumbo) = from_image_list(SHIL_JUMBO, info.i_icon) {
        if only_top_left_used(jumbo.hicon) {
            if jumbo.owned {
                // SAFETY: owned shell icon handle.
                unsafe {
                    DestroyIcon(jumbo.hicon);
                }
            }
        } else {
            return Some(jumbo);
        }
    }
    from_image_list(SHIL_EXTRALARGE, info.i_icon)
}

fn from_image_list(list: i32, index: i32) -> Option<IconRef> {
    let iid = GUID {
        data1: 0x46EB_5926,
        data2: 0x582E,
        data3: 0x4017,
        data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
    };
    let shell = wide("shell32.dll");
    // SAFETY: loading a system DLL; pointer checked.
    let module = unsafe { LoadLibraryW(shell.as_ptr()) };
    if module == 0 {
        return None;
    }
    // SAFETY: ordinal #727 is SHGetImageList.
    let proc_addr = unsafe { GetProcAddress(module, 727 as *const u8) };
    if proc_addr == 0 {
        // SAFETY: release library reference.
        unsafe {
            FreeLibrary(module);
        }
        return None;
    }
    type GetImageListFn = unsafe extern "system" fn(i32, *const GUID, *mut *mut c_void) -> i32;
    // SAFETY: signature matches SHGetImageList.
    let get_image_list: GetImageListFn = unsafe { std::mem::transmute(proc_addr) };
    let mut list_ptr: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid arguments.
    let hr = unsafe { get_image_list(list, &iid, &mut list_ptr) };
    // SAFETY: done with module for this call; COM image list keeps its own ref.
    unsafe {
        FreeLibrary(module);
    }
    if hr != 0 || list_ptr.is_null() {
        return None;
    }
    type GetIconFn = unsafe extern "system" fn(*mut c_void, i32, u32, *mut HICON) -> i32;
    let get_icon: GetIconFn = unsafe {
        let vtbl = *(list_ptr as *const *const *const c_void);
        std::mem::transmute(*vtbl.add(10)) // IImageList::GetIcon
    };
    let mut hicon: HICON = 0;
    // SAFETY: ILD_TRANSPARENT = 1.
    let hr = unsafe { get_icon(list_ptr, index, ILD_TRANSPARENT, &mut hicon) };
    // SAFETY: release our IImageList reference.
    let release: unsafe extern "system" fn(*mut c_void) -> u32 = unsafe {
        let vtbl = *(list_ptr as *const *const *const c_void);
        std::mem::transmute(*vtbl.add(2))
    };
    unsafe {
        release(list_ptr);
    }
    if hr == 0 && hicon != 0 {
        Some(IconRef { hicon, owned: true })
    } else {
        None
    }
}

fn from_window(hwnd: HWND) -> Option<IconRef> {
    if hwnd == 0 {
        return None;
    }
    let mut hicon: usize = 0;
    // SAFETY: valid window handle; result written to `hicon`.
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            WM_GETICON_BIG,
            0,
            SMTO_ABORTIFHUNG,
            40,
            &mut hicon,
        );
    }
    if hicon == 0 {
        // SAFETY: same call for the small icon.
        unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WM_GETICON_SMALL2,
                0,
                SMTO_ABORTIFHUNG,
                40,
                &mut hicon,
            );
        }
    }
    if hicon == 0 {
        // SAFETY: read-only window class query.
        hicon = unsafe { GetClassLongPtrW(hwnd, GCLP_HICON) };
    }
    if hicon == 0 {
        return None;
    }
    Some(IconRef {
        hicon: hicon as HICON,
        owned: false,
    })
}

/// Apps without a 256px icon come back as a small icon in the top-left corner;
/// this is how the C# code detects that and falls back to the 48px list.
fn only_top_left_used(hicon: HICON) -> bool {
    let mut info = ICONINFO::default();
    // SAFETY: valid icon handle, out pointer valid.
    if unsafe { GetIconInfo(hicon, &mut info) } == 0 {
        return false;
    }
    if info.hbm_color == 0 {
        if info.hbm_mask != 0 {
            // SAFETY: release icon-info bitmaps.
            unsafe {
                DeleteObject(info.hbm_mask);
            }
        }
        return false;
    }
    let mut bmp = BITMAP::default();
    // SAFETY: BITMAP out structure.
    let got = unsafe {
        GetObjectW(
            info.hbm_color,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut BITMAP as *mut c_void,
        )
    };
    let width = bmp.bm_width;
    let height = bmp.bm_height;
    let mut result = false;
    if got != 0 && width >= 96 && height > 0 {
        let mut bi = BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: width,
            bi_height: -height, // top-down
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0, // BI_RGB
            ..Default::default()
        };
        let mut pixels = vec![0u32; (width as usize) * (height as usize)];
        // SAFETY: screen DC only used for format conversion.
        let dc = unsafe { GetDC(0) };
        let lines = unsafe {
            GetDIBits(
                dc,
                info.hbm_color,
                0,
                height as u32,
                pixels.as_mut_ptr() as *mut c_void,
                &mut bi,
                0,
            )
        };
        // SAFETY: release DC.
        unsafe {
            ReleaseDC(0, dc);
        }
        if lines != 0 {
            let mut outside = false;
            'scan: for y in (0..height).step_by(4) {
                for x in (0..width).step_by(4) {
                    if (x >= 56 || y >= 56)
                        && ((pixels[(y as usize) * (width as usize) + (x as usize)] >> 24) & 0xFF)
                            > 16
                    {
                        outside = true;
                        break 'scan;
                    }
                }
            }
            result = !outside;
        }
    }
    // SAFETY: release icon-info bitmaps.
    unsafe {
        DeleteObject(info.hbm_color);
        if info.hbm_mask != 0 {
            DeleteObject(info.hbm_mask);
        }
    }
    result
}

use crate::platform::{process, window};
