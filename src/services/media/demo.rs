//! A fictional song for screenshots and demos (`FLUX_DEMO_MEDIA=1`).

use super::*;

/// Demo media for screenshots: `FLUX_DEBUG=1` plus `FLUX_DEMO_MEDIA` set. Real sessions are never read
/// then, so nothing from the machine's own media (titles, tabs, artwork) can end up in a picture.
pub(super) fn demo_media_enabled() -> bool {
    crate::app_info::debug_enabled() && std::env::var_os("FLUX_DEMO_MEDIA").is_some()
}

/// A fictional track that keeps playing, with generated artwork (a sunset-like gradient).
/// `FLUX_DEMO_MEDIA=none`: nothing playing at all. `FLUX_DEMO_MEDIA_PAUSE=<file>`: the track is paused
/// while that file exists (to shoot what happens when the music stops).
pub(super) fn run_demo_media(sink: &EventSink) {
    if std::env::var("FLUX_DEMO_MEDIA").map(|v| v.eq_ignore_ascii_case("none")).unwrap_or(false) {
        sink.send(AppEvent::MediaUpdated(MediaSnapshot::default()));
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }
    let art = demo_artwork();
    let art_color = art.as_ref().map(|a| a.art_accent()).unwrap_or(Color::WHITE);
    let ambient = art.as_ref().map(|a| Arc::new(a.blurred(18)));
    let art = art.map(Arc::new);
    let pause_marker = std::env::var_os("FLUX_DEMO_MEDIA_PAUSE").map(std::path::PathBuf::from);
    let started = Instant::now();
    let duration = 214.0;
    loop {
        let position = (63.0 + started.elapsed().as_secs_f64()) % duration;
        let playing = !pause_marker.as_ref().is_some_and(|p| p.exists());
        sink.send(AppEvent::MediaUpdated(MediaSnapshot {
            has_session: true,
            session_count: 1,
            has_media: true,
            playing,
            title: "Midnight Avenue".to_string(),
            artist: "Neon Harbor".to_string(),
            source_name: "Spotify".to_string(),
            art: art.clone(),
            ambient_art: ambient.clone(),
            art_color,
            duration_secs: duration,
            position_secs: position,
            position_estimated: false,
            timeline_at: Instant::now(),
        }));
        thread::sleep(Duration::from_millis(500));
    }
}

pub(super) fn demo_artwork() -> Option<BgraImage> {
    let (w, h) = (220u32, 220u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let stops = [(255.0f32, 146.0f32, 92.0f32), (222.0, 74.0, 150.0), (72.0, 58.0, 186.0)];
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let fy = y as f32 / (h - 1) as f32;
            // diagonal sky: warm at the top left, deep violet at the bottom right
            let t = (fx * 0.45 + fy * 0.55).clamp(0.0, 1.0);
            let (a, b, k) = if t < 0.5 { (stops[0], stops[1], t * 2.0) } else { (stops[1], stops[2], (t - 0.5) * 2.0) };
            let mut c = [a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k];
            // a soft low sun
            let (dx, dy) = (fx - 0.62, fy - 0.58);
            let glow = (1.0 - (dx * dx + dy * dy).sqrt() / 0.24).clamp(0.0, 1.0).powf(1.7) * 0.9;
            for ch in c.iter_mut() {
                *ch += (255.0 - *ch) * glow;
            }
            // dark hills along the bottom
            if fy > 0.72 + 0.06 * (fx * 7.0).sin() {
                for ch in c.iter_mut() {
                    *ch *= 0.32;
                }
            }
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = c[0].round().clamp(0.0, 255.0) as u8;
            rgba[i + 1] = c[1].round().clamp(0.0, 255.0) as u8;
            rgba[i + 2] = c[2].round().clamp(0.0, 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    BgraImage::from_rgba8(w, h, &rgba)
}

