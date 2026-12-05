//! Starting with Windows: the HKCU Run entry.

use super::*;

pub fn is_startup() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut size = 0u32;
        let ok = RegQueryValueExW(
            hkey,
            w!("DynamicIsland"),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2;
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn set_startup(on: bool, exe: Option<&Path>) {
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return;
        }
        if on {
            let target = exe
                .map(|p| p.to_path_buf())
                .or_else(|| env::current_exe().ok())
                .unwrap_or_else(|| PathBuf::from("DynamicIsland.exe"));
            let val = format!("\"{}\" --silent", target.display());
            let wide = to_wide_str(&val);
            let bytes =
                std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let _ = RegSetValueExW(hkey, w!("DynamicIsland"), 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(hkey, w!("DynamicIsland"));
        }
        let _ = RegCloseKey(hkey);
    }
}
