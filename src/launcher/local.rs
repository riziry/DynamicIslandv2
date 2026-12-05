//! Local wallpapers: the current one, listing a folder, thumbnails, applying.

use super::*;

pub fn current_wallpaper_path() -> String {
    unsafe {
        let mut buf = [0u16; 520];
        let _ = SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }
}

pub fn current_wallpaper_seed() -> Color {
    let p = current_wallpaper_path();
    if p.is_empty() {
        return Color::hex("#5b7cfa");
    }
    load_local_wall_thumb(Path::new(&p), 48)
        .map(|img| img.wallpaper_seed())
        .unwrap_or_else(|| Color::hex("#5b7cfa"))
}

pub fn list_local_wallpapers(dir: &str) -> Vec<String> {
    const EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "jfif"];
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| EXTS.iter().any(|k| x.eq_ignore_ascii_case(k)))
                    .unwrap_or(false)
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    files.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    files
}

pub fn load_local_wall_thumb(path: &Path, max_width: u32) -> Option<BgraImage> {
    let bytes = fs::read(path).ok()?;
    BgraImage::from_bytes(&bytes, Some(max_width))
}

pub fn apply_wallpaper_async(path: String, fit: i32, announce: bool, sink: EventSink) {
    thread::spawn(move || {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Control Panel\\Desktop"),
                0,
                KEY_WRITE,
                &mut hkey,
            )
            .is_ok()
            {
                let style = match fit {
                    1 => "6",
                    2 => "0",
                    3 => "22",
                    _ => "10",
                };
                let st_w = to_wide_str(style);
                let zero_w = to_wide_str("0");
                let _ = RegSetValueExW(
                    hkey,
                    w!("WallpaperStyle"),
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        st_w.as_ptr() as *const u8,
                        st_w.len() * 2,
                    )),
                );
                let _ = RegSetValueExW(
                    hkey,
                    w!("TileWallpaper"),
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        zero_w.as_ptr() as *const u8,
                        zero_w.len() * 2,
                    )),
                );
                let _ = RegCloseKey(hkey);
            }

            let wide = to_wide_str(&path);
            if let Err(e) = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut _),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            ) {
                log_write(&format!("wallpaper: {}", e));
            }

            // Windows 11 keeps one wallpaper per virtual desktop; SPI only reaches the current one.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            crate::services::winkeys::set_wallpaper_all_desktops(&path);
            CoUninitialize();
        }

        let p = PathBuf::from(&path);
        let thumb = load_local_wall_thumb(&p, 80);
        let seed = load_local_wall_thumb(&p, 48)
            .map(|img| img.wallpaper_seed())
            .unwrap_or_else(|| Color::hex("#5b7cfa"));
        let _ = unprotect(""); // keep import live
        sink.send(AppEvent::WallpaperApplied {
            path,
            announce,
            thumb,
            seed,
        });
    });
}
