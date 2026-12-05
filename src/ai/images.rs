//! Where AI chat files live, and saving / shrinking attached pictures.

use super::*;

pub fn ai_img_dir() -> PathBuf {
    data_dir().join("ai-images")
}

pub(super) fn ai_work_dir() -> PathBuf {
    data_dir().join("ai-work")
}

pub(super) fn ai_chat_path() -> PathBuf {
    data_dir().join("ai-chat.json")
}

pub(super) fn user_home() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub(super) fn agy_marker() -> PathBuf {
    user_home()
        .join(".gemini")
        .join("antigravity-cli")
        .join(".island-signed-in")
}

pub fn is_image_file(p: &str) -> bool {
    const EXTS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "heic",
    ];
    Path::new(p)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
        .unwrap_or(false)
}

pub fn save_image_dynamic(img: &DynamicImage) -> Option<String> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scaled = if w.max(h) > MAX_IMAGE_EDGE {
        let sc = MAX_IMAGE_EDGE as f64 / (w.max(h) as f64);
        let nw = ((w as f64 * sc).round() as u32).max(1);
        let nh = ((h as f64 * sc).round() as u32).max(1);
        img.resize_exact(nw, nh, FilterType::Lanczos3)
    } else {
        img.clone()
    };

    let dir = ai_img_dir();
    let _ = fs::create_dir_all(&dir);
    let rand_hex: u32 = rand::thread_rng().gen_range(0..0xFF_FFFF);
    let id = format!("{}-{:06x}", Local::now().format("%Y%m%d-%H%M%S"), rand_hex);

    let rgba = scaled.to_rgba8();
    let mut png_bytes = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            ColorType::Rgba8.into(),
        )
        .ok()?;

    if png_bytes.len() > 1_500_000 {
        let rgb = scaled.to_rgb8();
        let mut jpg_bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut jpg_bytes, 88)
            .write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ColorType::Rgb8.into(),
            )
            .ok()?;
        let path = dir.join(format!("{}.jpg", id));
        fs::write(&path, jpg_bytes).ok()?;
        Some(path.to_string_lossy().into_owned())
    } else {
        let path = dir.join(format!("{}.png", id));
        fs::write(&path, png_bytes).ok()?;
        Some(path.to_string_lossy().into_owned())
    }
}

pub fn save_image_file(file: &str) -> Option<String> {
    let img = image::open(file).ok()?;
    save_image_dynamic(&img)
}

