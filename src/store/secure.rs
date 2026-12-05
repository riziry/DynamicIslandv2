//! DPAPI CurrentUser protect / unprotect (the same format as v1's .NET `ProtectedData`), and the Pictures folder.

use super::*;

/// DPAPI CurrentUser encryption + Base64 (same format as v1's .NET `ProtectedData.Protect(..., CurrentUser)`, so saved keys carry over).
pub fn protect(plain: &str) -> String {
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut bytes = trimmed.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptProtectData(
            &in_blob,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return String::new();
        }
        let out_slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = base64::engine::general_purpose::STANDARD.encode(out_slice);
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        encoded
    }
}

/// DPAPI CurrentUser decryption (reads keys saved by v1 as well).
pub fn unprotect(enc: &str) -> String {
    let trimmed = enc.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Ok(mut bytes) = base64::engine::general_purpose::STANDARD.decode(trimmed) else {
        return String::new();
    };
    if bytes.is_empty() {
        return String::new();
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return String::new();
        }
        let out_slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let plain = String::from_utf8_lossy(out_slice).into_owned();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        plain
    }
}

pub fn pictures_dir() -> PathBuf {
    if let Some(home) = env::var_os("USERPROFILE") {
        let p = PathBuf::from(home).join("Pictures");
        if p.exists() {
            return p;
        }
    }
    PathBuf::from(".")
}

