//! Reading JSON, writing files atomically, wide strings for Win32.

use super::*;

pub fn strip_bom(s: &str) -> &str {
    s.trim_start_matches('\u{feff}')
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    match serde_json::from_str::<T>(strip_bom(&raw)) {
        Ok(v) => Some(v),
        Err(e) => {
            log_write(&format!("json parse {}: {}", path.display(), e));
            None
        }
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, data).is_err() {
        return;
    }
    unsafe {
        let src = to_wide(&tmp);
        let dst = to_wide(path);
        if MoveFileExW(
            PCWSTR(src.as_ptr()),
            PCWSTR(dst.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .is_err()
        {
            let _ = fs::rename(&tmp, path);
        }
    }
}

pub fn to_wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn to_wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

