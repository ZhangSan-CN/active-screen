//! Small RAII registry wrapper (closes keys on drop).

use super::*;

pub struct RegKey(HKEY);

impl RegKey {
    pub fn open(root: HKEY, sub_key: &str, sam: u32) -> Option<Self> {
        let sub = wide(sub_key);
        let mut out: HKEY = 0;
        // SAFETY: `sub` is NUL-terminated and lives for the call; `out` is valid.
        let err = unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, sam, &mut out) };
        if err == ERROR_SUCCESS && out != 0 {
            Some(Self(out))
        } else {
            None
        }
    }

    pub fn create(root: HKEY, sub_key: &str, sam: u32) -> Option<Self> {
        let sub = wide(sub_key);
        let mut out: HKEY = 0;
        let mut disp = 0u32;
        // SAFETY: pointers are valid for the duration of the call.
        let err = unsafe {
            RegCreateKeyExW(
                root,
                sub.as_ptr(),
                0,
                std::ptr::null(),
                0,
                sam,
                std::ptr::null(),
                &mut out,
                &mut disp,
            )
        };
        if err == ERROR_SUCCESS && out != 0 {
            Some(Self(out))
        } else {
            None
        }
    }

    fn query(&self, name: &str) -> Option<(u32, Vec<u8>)> {
        let name_w = wide(name);
        let mut typ = 0u32;
        let mut len = 0u32;
        // SAFETY: query size first with a null data pointer.
        let err = unsafe {
            RegQueryValueExW(
                self.0,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut typ,
                std::ptr::null_mut(),
                &mut len,
            )
        };
        if err != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; len as usize + 2];
        let mut len2 = len;
        // SAFETY: buffer is large enough for `len2` bytes.
        let err = unsafe {
            RegQueryValueExW(
                self.0,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut typ,
                buf.as_mut_ptr(),
                &mut len2,
            )
        };
        if err != ERROR_SUCCESS {
            return None;
        }
        buf.truncate(len2 as usize);
        Some((typ, buf))
    }

    pub fn value_exists(&self, name: &str) -> bool {
        self.query(name).is_some()
    }

    pub fn get_dword(&self, name: &str) -> Option<u32> {
        let (typ, buf) = self.query(name)?;
        if typ == REG_DWORD && buf.len() >= 4 {
            Some(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))
        } else {
            None
        }
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        let (typ, buf) = self.query(name)?;
        if typ != REG_SZ && typ != 2 {
            return None;
        }
        let mut units: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        if units.last() == Some(&0) {
            units.pop();
        }
        Some(String::from_utf16_lossy(&units))
    }

    pub fn set_dword(&self, name: &str, value: u32) -> bool {
        let name_w = wide(name);
        let data = value.to_le_bytes();
        // SAFETY: valid key and buffers.
        let err = unsafe {
            RegSetValueExW(
                self.0,
                name_w.as_ptr(),
                0,
                REG_DWORD,
                data.as_ptr(),
                data.len() as u32,
            )
        };
        err == ERROR_SUCCESS
    }

    pub fn set_string(&self, name: &str, value: &str) -> bool {
        let name_w = wide(name);
        let data_w = wide(value);
        let bytes = data_w.len() * 2;
        // SAFETY: valid key and UTF-16 buffer.
        let err = unsafe {
            RegSetValueExW(
                self.0,
                name_w.as_ptr(),
                0,
                REG_SZ,
                data_w.as_ptr() as *const u8,
                bytes as u32,
            )
        };
        err == ERROR_SUCCESS
    }

    pub fn delete_value(&self, name: &str) -> bool {
        let name_w = wide(name);
        // SAFETY: valid key and NUL-terminated name.
        let err = unsafe { RegDeleteValueW(self.0, name_w.as_ptr()) };
        err == ERROR_SUCCESS
    }

    pub fn value_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut name_len = name.len() as u32;
            // SAFETY: valid key; name buffer and lengths are consistent.
            let err = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    name.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if err == ERROR_NO_MORE_ITEMS {
                break;
            }
            if err != ERROR_SUCCESS {
                break;
            }
            out.push(from_wide(&name[..name_len as usize]));
            index += 1;
        }
        out
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: this handle was opened/created by us and is closed once.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
