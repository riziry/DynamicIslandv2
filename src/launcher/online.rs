//! Online wallpapers (Wallhaven, Konachan, Picsum, Bing): lists, thumbnails, downloads.

use super::*;

// ============================================================================
// Local & Online Wallpaper Services
// ============================================================================

#[derive(Clone, Debug)]
pub struct OnlineWall {
    pub id: String,
    pub provider: String,
    pub thumb: String,
    pub full: String,
    pub page: String,
    pub title: String,
    pub res: String,
    pub nsfw: bool,
    pub thumb_img: Option<BgraImage>,
}

pub const ONLINE_PROVIDERS: &[&str] = &["wallhaven", "konachan", "picsum", "bing"];

pub fn online_label(p: &str) -> &'static str {
    match p {
        "wallhaven" => "Wallhaven",
        "konachan" => "Konachan",
        "picsum" => "Unsplash",
        _ => "Bing",
    }
}

pub fn online_sorts(p: &str) -> &'static [&'static str] {
    match p {
        "wallhaven" => &["Top", "Hot", "New", "Random"],
        "konachan" => &["Top", "New", "Random"],
        "picsum" => &["Browse", "Random"],
        _ => &["Daily"],
    }
}

pub fn online_searchable(p: &str) -> bool {
    p == "wallhaven" || p == "konachan"
}

pub fn purity_from_choice(choice: i32) -> &'static str {
    match choice {
        1 => "110",
        2 => "111",
        3 => "001",
        _ => "100",
    }
}

pub fn purity_bits(s: &AppSettings) -> String {
    let b = s.wallhaven_purity_bits.trim();
    if b.len() == 3 && b.contains('1') && b.chars().all(|c| c == '0' || c == '1') {
        b.to_string()
    } else {
        purity_from_choice(s.wallhaven_purity).to_string()
    }
}

pub(super) fn random_seed() -> u32 {
    static SEED: OnceLock<u32> = OnceLock::new();
    *SEED.get_or_init(|| rand::thread_rng().gen_range(100_000..999_999))
}

pub(super) fn wall_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        http_agent_builder()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(20))
            .timeout(Duration::from_secs(25))
            .user_agent(concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DynamicIsland/", env!("CARGO_PKG_VERSION")))
            .build()
    })
}

pub(super) fn redact_url(url: &str) -> String {
    if let Some(idx) = url.find("apikey=") {
        let head = &url[..idx + 7];
        let rest = &url[idx + 7..];
        let end = rest.find('&').unwrap_or(rest.len());
        format!("{}***{}", head, &rest[end..])
    } else {
        url.to_string()
    }
}

pub(super) fn referer_for_url(url: &str) -> &'static str {
    if url.contains("wallhaven.cc") {
        "https://wallhaven.cc/"
    } else if url.contains("konachan.") {
        "https://konachan.net/"
    } else if url.contains("bing.com") {
        "https://www.bing.com/"
    } else {
        ""
    }
}

pub(super) fn clean_wall_id(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.len() > 64 {
        out.truncate(64);
    }
    if out.is_empty() {
        out.push_str("wall");
    }
    out
}

pub(super) fn http_get_bytes(url: &str, _timeout_secs: u64) -> Result<Vec<u8>, String> {
    let mut req = wall_http_agent().get(url).set("Accept", "*/*");
    let referer = referer_for_url(url);
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    match req.call() {
        Ok(resp) => {
            let mut buf = Vec::new();
            resp.into_reader()
                .take(64 * 1024 * 1024)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        Err(ureq::Error::Status(401, _)) => Err(
            "Wallhaven rejected the API key. Check it, and turn on NSFW in your Wallhaven account settings."
                .to_string(),
        ),
        Err(ureq::Error::Status(429, _)) => {
            Err("Rate limited by provider — wait a few seconds and try again.".to_string())
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {}", code)),
        Err(e) => {
            log_write(&format!("online_wall get {}: {}", redact_url(url), e));
            Err(e.to_string())
        }
    }
}

pub fn fetch_online_wallpapers(
    provider_raw: &str,
    sort: i32,
    query: &str,
    page: usize,
    wh_key: &str,
    purity: &str,
    cats: &str,
    atleast: &str,
) -> Result<(Vec<OnlineWall>, bool), String> {
    let provider = if ONLINE_PROVIDERS.contains(&provider_raw) {
        provider_raw
    } else {
        "wallhaven"
    };
    let mut res = Vec::new();
    let query = query.trim();

    if provider == "wallhaven" {
        let sorts = ["toplist", "hot", "date_added", "random"];
        let s = if !query.is_empty() {
            "relevance"
        } else {
            sorts[sort.clamp(0, 3) as usize]
        };
        let wh_key = wh_key.trim();
        let cats_clean = if cats.len() == 3 && cats.contains('1') {
            cats
        } else {
            "111"
        };
        let purity_clean = if purity.len() == 3 && purity.contains('1') {
            purity
        } else {
            "100"
        };
        if purity_clean.as_bytes().get(2) == Some(&b'1') && wh_key.is_empty() {
            return Err(
                "NSFW needs your Wallhaven API key — Settings → Launcher & wallpapers".to_string(),
            );
        }
        let atleast_param = if atleast.trim().is_empty() {
            String::new()
        } else {
            format!("&atleast={}", urlencoding::encode(atleast.trim()))
        };
        let fetch_one = |purity_clean: &str| -> Result<(Vec<OnlineWall>, bool), String> {
            let mut res = Vec::new();
            let mut url = format!(
                "https://wallhaven.cc/api/v1/search?categories={}&purity={}&sorting={}{}{}{}&ratios=landscape&page={}",
                cats_clean,
                purity_clean,
                s,
                if s == "toplist" { "&topRange=1M" } else { "" },
                if s == "random" {
                    format!("&seed={}", random_seed())
                } else {
                    String::new()
                },
                atleast_param,
                page
            );
            if !query.is_empty() {
                url.push_str(&format!("&q={}", urlencoding::encode(query)));
            }
            if !wh_key.is_empty() {
                url.push_str(&format!("&apikey={}", urlencoding::encode(wh_key)));
            }
            let bytes = http_get_bytes(&url, 20)?;
            let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
                for w in arr {
                    let id = clean_wall_id(&jstr(w, "id"));
                    let thumb = w
                        .get("thumbs")
                        .map(|t| {
                            let lg = jstr(t, "large");
                            if !lg.is_empty() {
                                lg
                            } else {
                                jstr(t, "original")
                            }
                        })
                        .unwrap_or_default();
                    let full = jstr(w, "path");
                    if full.is_empty() || thumb.is_empty() {
                        continue;
                    }
                    res.push(OnlineWall {
                        provider: provider.to_string(),
                        id: id.clone(),
                        full,
                        thumb,
                        page: jstr(w, "url"),
                        res: jstr(w, "resolution"),
                        title: format!("wallhaven {}", id),
                        nsfw: jstr(w, "purity") == "nsfw",
                        thumb_img: None,
                    });
                }
            }
            let cur_p = val
                .get("meta")
                .and_then(|m| m.get("current_page"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let last_p = val
                .get("meta")
                .and_then(|m| m.get("last_page"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            Ok((res, cur_p < last_p))
        };

        // NSFW together with SFW/Sketchy: Wallhaven ranks them as one list, where SFW crowds the
        // first pages and the NSFW chip looks ignored. Ask for each purity on its own (in
        // parallel) and interleave, so every page really mixes what the chips say.
        let pb = purity_clean.as_bytes();
        if pb[2] == b'1' && (pb[0] == b'1' || pb[1] == b'1') {
            let parts: Vec<&str> = ["100", "010", "001"]
                .into_iter()
                .enumerate()
                .filter(|(i, _)| pb[*i] == b'1')
                .map(|(_, p)| p)
                .collect();
            let results: Vec<Result<(Vec<OnlineWall>, bool), String>> = std::thread::scope(|sc| {
                let handles: Vec<_> = parts
                    .iter()
                    .map(|p| {
                        let f = &fetch_one;
                        sc.spawn(move || f(p))
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|_| Err("wallhaven fetch panicked".into())))
                    .collect()
            });
            let mut lists = Vec::new();
            let mut more = false;
            for r in results {
                // a failing part (typically NSFW with a bad key) must surface, not silently vanish
                let (list, m) = r?;
                more |= m;
                lists.push(list.into_iter());
            }
            let mut seen = std::collections::HashSet::new();
            loop {
                let mut any = false;
                for it in lists.iter_mut() {
                    if let Some(w) = it.next() {
                        any = true;
                        if seen.insert(w.id.clone()) {
                            res.push(w);
                        }
                    }
                }
                if !any {
                    break;
                }
            }
            return Ok((res, more));
        }
        fetch_one(purity_clean)
    } else if provider == "konachan" {
        let extra = if !query.is_empty() {
            ""
        } else if sort == 0 {
            " order:score"
        } else if sort == 2 {
            " order:random"
        } else {
            ""
        };
        let tags = format!("rating:safe {}{}", query, extra);
        let url = format!(
            "https://konachan.net/post.json?limit=24&page={}&tags={}",
            page,
            urlencoding::encode(tags.trim())
        );
        let bytes = http_get_bytes(&url, 20)?;
        let arr: Vec<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let more = arr.len() >= 24;
        for w in &arr {
            if jstr(w, "rating") != "s" {
                continue;
            }
            let id = clean_wall_id(&jstr(w, "id"));
            let full = {
                let j = jstr(w, "jpeg_url");
                if !j.is_empty() {
                    abs_url(&j)
                } else {
                    abs_url(&jstr(w, "file_url"))
                }
            };
            let thumb = abs_url(&jstr(w, "preview_url"));
            if full.is_empty() || thumb.is_empty() {
                continue;
            }
            res.push(OnlineWall {
                provider: provider.to_string(),
                id: id.clone(),
                full,
                thumb,
                page: format!("https://konachan.net/post/show/{}", id),
                res: format!("{}x{}", jstr(w, "width"), jstr(w, "height")),
                title: format!("konachan {}", id),
                nsfw: false,
                thumb_img: None,
            });
        }
        Ok((res, more))
    } else if provider == "picsum" {
        let pg = if sort == 1 {
            rand::thread_rng().gen_range(1..35)
        } else {
            page
        };
        let url = format!("https://picsum.photos/v2/list?page={}&limit=24", pg);
        let bytes = http_get_bytes(&url, 20)?;
        let arr: Vec<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let more = !arr.is_empty();
        for w in &arr {
            let raw_id = jstr(w, "id");
            if raw_id.is_empty() {
                continue;
            }
            let id = clean_wall_id(&raw_id);
            res.push(OnlineWall {
                provider: provider.to_string(),
                id,
                thumb: format!("https://picsum.photos/id/{}/400/240", raw_id),
                full: format!("https://picsum.photos/id/{}/2560/1440", raw_id),
                page: jstr(w, "url"),
                res: "2560x1440".to_string(),
                title: jstr(w, "author"),
                nsfw: false,
                thumb_img: None,
            });
        }
        Ok((res, more))
    } else {
        if page > 2 {
            return Ok((res, false));
        }
        let idx = if page == 1 { 0 } else { 8 };
        let url = format!(
            "https://www.bing.com/HPImageArchive.aspx?format=js&idx={}&n=8&mkt=en-US",
            idx
        );
        let bytes = http_get_bytes(&url, 20)?;
        let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if let Some(arr) = val.get("images").and_then(|v| v.as_array()) {
            for w in arr {
                let b = jstr(w, "urlbase");
                if b.is_empty() {
                    continue;
                }
                let raw_id = b
                    .find("id=")
                    .map(|p| &b[p + 3..])
                    .unwrap_or(b.as_str())
                    .split('&')
                    .next()
                    .unwrap_or("bing");
                let id = clean_wall_id(raw_id);
                let page_link = {
                    let cp = jstr(w, "copyrightlink");
                    if cp.starts_with("http") {
                        cp
                    } else if cp.starts_with('/') {
                        format!("https://www.bing.com{}", cp)
                    } else {
                        String::new()
                    }
                };
                res.push(OnlineWall {
                    provider: provider.to_string(),
                    id,
                    thumb: format!("https://www.bing.com{}_400x240.jpg", b),
                    full: format!("https://www.bing.com{}_UHD.jpg", b),
                    page: page_link,
                    res: "3840x2160".to_string(),
                    title: jstr(w, "title"),
                    nsfw: false,
                    thumb_img: None,
                });
            }
        }
        Ok((res, page < 2))
    }
}

pub fn fetch_online_thumb(url: &str) -> Option<BgraImage> {
    let bytes = http_get_bytes(url, 12).ok()?;
    BgraImage::from_bytes(&bytes, Some(280))
}

pub fn download_online_wall<F>(w: &OnlineWall, dir: &Path, mut on_prog: F) -> Result<String, String>
where
    F: FnMut(f64),
{
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let raw_ext = w
        .full
        .split('?')
        .next()
        .and_then(|p| Path::new(p).extension())
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 4)
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "jpg".to_string());
    let ext = if raw_ext == "webp" {
        ".png".to_string()
    } else {
        format!(".{}", raw_ext)
    };
    let safe_id = clean_wall_id(&w.id);
    let dst = dir.join(format!("{}-{}{}", w.provider, safe_id, ext));
    if let Ok(meta) = fs::metadata(&dst) {
        if meta.len() > 2048 {
            on_prog(1.0);
            return Ok(dst.to_string_lossy().into_owned());
        }
    }

    let dl_agent = http_agent_builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(45))
        .timeout(Duration::from_secs(75))
        .user_agent(concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DynamicIsland/", env!("CARGO_PKG_VERSION")))
        .build();

    let mut req = dl_agent.get(&w.full).set("Accept", "*/*");
    let referer = referer_for_url(&w.full);
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    let resp = req.call().map_err(|e| {
        log_write(&format!("download_online_wall {}: {}", redact_url(&w.full), e));
        e.to_string()
    })?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let tmp = dir.join(format!("{}-{}.part", w.provider, safe_id));
    let mut reader = resp.into_reader();
    let mut raw_bytes: Vec<u8> = Vec::with_capacity(if total > 0 && total < 32 * 1024 * 1024 {
        total as usize
    } else {
        2 * 1024 * 1024
    });
    let mut buf = [0u8; 65536];
    let mut last_emit = std::time::Instant::now();

    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        raw_bytes.extend_from_slice(&buf[..n]);
        if last_emit.elapsed() >= Duration::from_millis(80) {
            last_emit = std::time::Instant::now();
            let frac = if total > 0 {
                (raw_bytes.len() as f64 / total as f64).clamp(0.05, 0.96)
            } else {
                // Smooth asymptotic progress when server uses chunked transfer without Content-Length
                let mb = raw_bytes.len() as f64 / (1024.0 * 1024.0);
                (1.0 - (-mb * 0.55).exp()).clamp(0.10, 0.92)
            };
            on_prog(frac);
        }
    }

    if raw_bytes.len() < 512 {
        return Err("Downloaded image was empty or incomplete".to_string());
    }

    // If the downloaded bytes are WebP (even when served with a .jpg URL), transcode to PNG so
    // SystemParametersInfoW(SPI_SETDESKWALLPAPER) succeeds on every Windows 10/11 build!
    let is_webp = raw_bytes.len() >= 12 && &raw_bytes[0..4] == b"RIFF" && &raw_bytes[8..12] == b"WEBP";
    if is_webp || raw_ext == "webp" {
        let decoded = image::load_from_memory(&raw_bytes).map_err(|e| e.to_string())?;
        let png_dst = dir.join(format!("{}-{}.png", w.provider, safe_id));
        decoded.save(&png_dst).map_err(|e| e.to_string())?;
        on_prog(1.0);
        return Ok(png_dst.to_string_lossy().into_owned());
    }

    {
        let mut file = File::create(&tmp).map_err(|e| e.to_string())?;
        file.write_all(&raw_bytes).map_err(|e| e.to_string())?;
    }
    if dst.exists() {
        let _ = fs::remove_file(&dst);
    }
    fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    on_prog(1.0);
    Ok(dst.to_string_lossy().into_owned())
}

pub(super) fn abs_url(u: &str) -> String {
    if u.starts_with("//") {
        format!("https:{}", u)
    } else {
        u.to_string()
    }
}

pub(super) fn jstr(v: &serde_json::Value, key: &str) -> String {
    match v.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

