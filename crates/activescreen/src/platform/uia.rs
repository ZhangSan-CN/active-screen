//! Minimal UI Automation COM client (raw vtable calls) used by the Start
//! launcher: find the taskbar `StartButton` and toggle it through
//! `IUIAutomationTogglePattern`, which opens the Start menu on that taskbar's
//! own monitor without revealing the taskbar or moving the cursor.

use super::*;

const CLSID_CUIAUTOMATION: GUID = GUID {
    data1: 0xFF48_DBA4,
    data2: 0x60EF,
    data3: 0x4201,
    data4: [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E],
};
const IID_IUIAUTOMATION: GUID = GUID {
    data1: 0x30CB_E57D,
    data2: 0xD9D0,
    data3: 0x452A,
    data4: [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE],
};

const UIA_AUTOMATION_ID_PROPERTY_ID: i32 = 30011;
const UIA_TOGGLE_PATTERN_ID: i32 = 10015;
const TREE_SCOPE_DESCENDANTS: u32 = 4;

// IUIAutomation vtable indices (IUnknown is 0..=2).
const IUIAUTOMATION_ELEMENT_FROM_HANDLE: usize = 6;
const IUIAUTOMATION_CREATE_PROPERTY_CONDITION: usize = 23;
// IUIAutomationElement vtable indices.
const ELEMENT_FIND_FIRST: usize = 5;
const ELEMENT_GET_CURRENT_PATTERN: usize = 16;
const ELEMENT_GET_CURRENT_BOUNDING_RECTANGLE: usize = 43;
// IUIAutomationTogglePattern vtable index (UIAutomationClient.h: Toggle is the
// first method after IUnknown; get_CurrentToggleState is the second).
const TOGGLE_PATTERN_TOGGLE: usize = 3;
const IUNKNOWN_RELEASE: usize = 2;

unsafe fn vtbl_entry(this: *mut c_void, index: usize) -> *const c_void {
    // SAFETY: caller guarantees `this` is a live COM interface pointer.
    let vtbl = unsafe { *(this as *const *const *const c_void) };
    unsafe { *vtbl.add(index) }
}

unsafe fn com_release(this: *mut c_void) {
    if this.is_null() {
        return;
    }
    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
    // SAFETY: every COM interface starts with IUnknown::Release at index 2.
    let f: ReleaseFn = unsafe { std::mem::transmute(vtbl_entry(this, IUNKNOWN_RELEASE)) };
    unsafe {
        f(this);
    }
}

pub fn co_initialize_mta() {
    // SAFETY: initializes COM for the calling thread; failure is non-fatal.
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
    }
}

pub fn co_uninitialize() {
    // SAFETY: balances co_initialize_mta on the same thread.
    unsafe {
        CoUninitialize();
    }
}

/// Owned `IUIAutomation` + reused `AutomationId == StartButton` condition.
pub struct Uia {
    automation: *mut c_void,
    start_condition: *mut c_void,
}

impl Uia {
    pub fn new() -> Option<Self> {
        let mut automation: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid CLSID/IID; out pointer valid.
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_CUIAUTOMATION,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IUIAUTOMATION,
                &mut automation,
            )
        };
        if hr < 0 || automation.is_null() {
            return None;
        }

        let name = wide("StartButton");
        // SAFETY: name is NUL-terminated UTF-16.
        let bstr = unsafe { SysAllocString(name.as_ptr()) };
        if bstr.is_null() {
            unsafe { com_release(automation) };
            return None;
        }
        let variant = Variant {
            vt: VT_BSTR,
            r1: 0,
            r2: 0,
            r3: 0,
            val: bstr as usize,
            pad: 0,
        };
        let mut cond: *mut c_void = std::ptr::null_mut();
        type CreatePropCondFn =
            unsafe extern "system" fn(*mut c_void, i32, Variant, *mut *mut c_void) -> i32;
        // SAFETY: vtable index 23 is CreatePropertyCondition on IUIAutomation.
        let f: CreatePropCondFn = unsafe {
            std::mem::transmute(vtbl_entry(
                automation,
                IUIAUTOMATION_CREATE_PROPERTY_CONDITION,
            ))
        };
        // SAFETY: valid arguments per IUIAutomation::CreatePropertyCondition.
        let hr = unsafe {
            f(
                automation,
                UIA_AUTOMATION_ID_PROPERTY_ID,
                variant,
                &mut cond,
            )
        };
        // SAFETY: the condition copied the BSTR; free our reference.
        unsafe {
            SysFreeString(bstr);
        }
        if hr < 0 || cond.is_null() {
            unsafe { com_release(automation) };
            return None;
        }
        Some(Self {
            automation,
            start_condition: cond,
        })
    }

    pub fn element_from_handle(&self, hwnd: HWND) -> Option<Element> {
        if hwnd == 0 || self.automation.is_null() {
            return None;
        }
        type FromHandleFn = unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> i32;
        // SAFETY: vtable index 6 is ElementFromHandle.
        let f: FromHandleFn = unsafe {
            std::mem::transmute(vtbl_entry(
                self.automation,
                IUIAUTOMATION_ELEMENT_FROM_HANDLE,
            ))
        };
        let mut out: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid arguments.
        let hr = unsafe { f(self.automation, hwnd, &mut out) };
        if hr >= 0 && !out.is_null() {
            Some(Element(out))
        } else {
            None
        }
    }

    /// First descendant of `root` whose AutomationId is `StartButton`.
    pub fn find_start_button(&self, root: &Element) -> Option<Element> {
        type FindFirstFn =
            unsafe extern "system" fn(*mut c_void, u32, *mut c_void, *mut *mut c_void) -> i32;
        // SAFETY: vtable index 5 is FindFirst.
        let f: FindFirstFn = unsafe { std::mem::transmute(vtbl_entry(root.0, ELEMENT_FIND_FIRST)) };
        let mut out: *mut c_void = std::ptr::null_mut();
        // SAFETY: condition is owned by self and lives as long as self.
        let hr = unsafe {
            f(
                root.0,
                TREE_SCOPE_DESCENDANTS,
                self.start_condition,
                &mut out,
            )
        };
        if hr >= 0 && !out.is_null() {
            Some(Element(out))
        } else {
            None
        }
    }
}

impl Drop for Uia {
    fn drop(&mut self) {
        // SAFETY: both pointers are owned COM references.
        unsafe {
            com_release(self.start_condition);
            com_release(self.automation);
        }
    }
}

pub struct Element(*mut c_void);

impl Element {
    pub fn bounding_rect(&self) -> Option<RECT> {
        type GetRectFn = unsafe extern "system" fn(*mut c_void, *mut RECT) -> i32;
        // SAFETY: vtable index 43 is get_CurrentBoundingRectangle.
        let f: GetRectFn = unsafe {
            std::mem::transmute(vtbl_entry(self.0, ELEMENT_GET_CURRENT_BOUNDING_RECTANGLE))
        };
        let mut r = RECT::default();
        // SAFETY: valid out pointer.
        let hr = unsafe { f(self.0, &mut r) };
        if hr >= 0 { Some(r) } else { None }
    }

    /// Toggles the element (the taskbar's Start button) through
    /// `IUIAutomationTogglePattern::Toggle`. Returns the HRESULT: `S_OK` means
    /// the shell accepted the toggle, negative means the pattern is missing or
    /// the cached element went stale (e.g. explorer restarted).
    pub fn toggle(&self) -> i32 {
        type GetPatternFn = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
        // SAFETY: vtable index 16 is GetCurrentPattern.
        let f: GetPatternFn =
            unsafe { std::mem::transmute(vtbl_entry(self.0, ELEMENT_GET_CURRENT_PATTERN)) };
        let mut pattern: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid out pointer; pattern id is TogglePattern.
        let hr = unsafe { f(self.0, UIA_TOGGLE_PATTERN_ID, &mut pattern) };
        if hr < 0 || pattern.is_null() {
            return if hr < 0 { hr } else { -1 };
        }
        type ToggleFn = unsafe extern "system" fn(*mut c_void) -> i32;
        // SAFETY: vtable index 3 is Toggle.
        let g: ToggleFn =
            unsafe { std::mem::transmute(vtbl_entry(pattern, TOGGLE_PATTERN_TOGGLE)) };
        let hr2 = unsafe { g(pattern) };
        // SAFETY: release our pattern reference.
        unsafe {
            com_release(pattern);
        }
        hr2
    }
}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: owned COM reference.
        unsafe {
            com_release(self.0);
        }
    }
}

impl std::fmt::Debug for Element {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UiaElement({:p})", self.0)
    }
}
