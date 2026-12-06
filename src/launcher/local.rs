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

const DEFAULT_SEED: &str = "#5b7cfa";

/// The current wallpaper's color seed (the "Wallpaper" palette is made from it).
pub fn current_wallpaper_seed() -> Color {
    let p = current_wallpaper_path();
    if p.is_empty() {
        return Color::hex(DEFAULT_SEED);
    }
    seed_for(&p)
}

/// A wallpaper's color seed. Working it out decodes the picture (about 100 ms for a large one,
/// and it was done at every start), so it's remembered per wallpaper in the data folder.
pub fn seed_for(path: &str) -> Color {
    seed_for_in(path, &crate::app_info::data_dir().join("wallpaper-seed.txt"))
}

/// `seed_for`, remembered in `cache` (one line: path, size and modified time, color).
fn seed_for_in(path: &str, cache: &Path) -> Color {
    let stamp = file_stamp(path);
    let remembered = fs::read_to_string(cache).ok().and_then(|text| {
        let mut parts = text.trim_end().splitn(3, '\t');
        let (p, st, c) = (parts.next()?, parts.next()?, parts.next()?);
        (p.eq_ignore_ascii_case(path) && st == stamp && c.starts_with('#')).then(|| Color::hex(c))
    });
    if let Some(c) = remembered {
        return c;
    }
    let c = load_local_wall_thumb(Path::new(path), 48)
        .map(|img| img.wallpaper_seed())
        .unwrap_or_else(|| Color::hex(DEFAULT_SEED));
    let _ = fs::write(cache, format!("{}\t{}\t{}\n", path, stamp, c.to_qml()));
    c
}

/// "<size>:<modified seconds>": a picture replaced under the same name gets its color worked out
/// again.
fn file_stamp(path: &str) -> String {
    fs::metadata(path)
        .map(|m| {
            let secs = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            format!("{}:{}", m.len(), secs)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod seed_tests {
    use super::*;

    #[test]
    fn a_wallpapers_color_is_worked_out_once() {
        let dir = std::env::temp_dir().join(format!("di-seed-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let pic = dir.join("wall.png");
        image::RgbImage::from_pixel(64, 64, image::Rgb([200, 40, 30])).save(&pic).unwrap();
        let cache = dir.join("seed.txt");
        let path = pic.to_string_lossy().into_owned();
        let first = seed_for_in(&path, &cache);
        assert!(fs::read_to_string(&cache).unwrap().contains(&first.to_qml()));
        // remembered: the cache answers (a different color in it proves it's read)
        fs::write(&cache, format!("{}\t{}\t#123456\n", path, file_stamp(&path))).unwrap();
        assert_eq!(seed_for_in(&path, &cache).to_qml(), "#123456");
        // the picture changed: worked out again
        std::thread::sleep(std::time::Duration::from_millis(1100));
        image::RgbImage::from_pixel(65, 64, image::Rgb([20, 40, 200])).save(&pic).unwrap();
        assert_ne!(seed_for_in(&path, &cache).to_qml(), "#123456");
        let _ = fs::remove_dir_all(&dir);
    }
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
        // remembered for the next start, too
        let seed = seed_for(&path);
        let _ = unprotect(""); // keep import live
        sink.send(AppEvent::WallpaperApplied {
            path,
            announce,
            thumb,
            seed,
        });
    });
}
