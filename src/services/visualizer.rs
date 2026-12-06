// Live audio spectrum for the equalizer bars.
//
// Captures whatever the default output device is playing (WASAPI loopback: no permission, no
// virtual device), runs a small FFT over the latest ~21 ms, folds it into a handful of log-spaced
// bands and posts them straight to the QML bridge. The capture only runs while bars are actually
// on screen and music is playing; otherwise the device is released and the thread idles.
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};

pub const BANDS: usize = 5;
const FFT_N: usize = 1024;
/// Band edges in Hz: sub-bass/kick · bass · low mids · presence · air
const EDGES: [f32; BANDS + 1] = [45.0, 140.0, 380.0, 1000.0, 2600.0, 7500.0];
/// Bars left → right, by band: bass in the middle, brightness at the edges (reads balanced).
const BAR_ORDER: [usize; BANDS] = [3, 1, 0, 2, 4];
/// Upward tilt per band (dB) so treble moves as visibly as bass
const TILT_DB: f32 = 5.5;

const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

pub struct Visualizer {
    wanted: Arc<AtomicBool>,
    frame_ms: Arc<AtomicU32>,
}

impl Visualizer {
    pub fn new() -> Self {
        let wanted = Arc::new(AtomicBool::new(false));
        let frame_ms = Arc::new(AtomicU32::new(33));
        let (w, f) = (wanted.clone(), frame_ms.clone());
        let _ = thread::Builder::new()
            .name("visualizer".into())
            .spawn(move || run(w, f));
        Self { wanted, frame_ms }
    }

    /// Capture only while bars are visible and music plays. `frame_ms` is how often levels are
    /// posted (33 ≈ 30 fps for "Full", slower for "Reduced").
    pub fn set_wanted(&self, on: bool, frame_ms: u32) {
        self.frame_ms.store(frame_ms.max(16), Ordering::Relaxed);
        self.wanted.store(on, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
enum SampleKind {
    F32,
    I16,
    I24,
    I32,
}

struct Capture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    block_align: usize,
    rate: f32,
    kind: SampleKind,
    device_id: String,
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

fn pcm_kind(bits: u16) -> Option<SampleKind> {
    match bits {
        16 => Some(SampleKind::I16),
        24 => Some(SampleKind::I24),
        32 => Some(SampleKind::I32),
        _ => None,
    }
}

unsafe fn device_id_of(en: &IMMDeviceEnumerator) -> Option<String> {
    let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
    let id = dev.GetId().ok()?;
    let s = id.to_string().ok();
    CoTaskMemFree(Some(id.0 as *const _));
    s
}

unsafe fn open(en: &IMMDeviceEnumerator) -> Option<Capture> {
    let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
    let device_id = {
        let id = dev.GetId().ok()?;
        let s = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as *const _));
        s
    };
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).ok()?;
    let fmt_ptr = client.GetMixFormat().ok()?;
    let fmt: WAVEFORMATEX = std::ptr::read_unaligned(fmt_ptr);
    let (tag, bits, channels, rate, block_align, cb_size) = (
        fmt.wFormatTag,
        fmt.wBitsPerSample,
        fmt.nChannels.max(1) as usize,
        fmt.nSamplesPerSec as f32,
        fmt.nBlockAlign as usize,
        fmt.cbSize,
    );
    let kind = match tag {
        3 if bits == 32 => Some(SampleKind::F32),
        1 => pcm_kind(bits),
        0xFFFE if cb_size >= 22 => {
            let ext: WAVEFORMATEXTENSIBLE =
                std::ptr::read_unaligned(fmt_ptr as *const WAVEFORMATEXTENSIBLE);
            let sub = ext.SubFormat;
            if sub == SUBTYPE_IEEE_FLOAT && bits == 32 {
                Some(SampleKind::F32)
            } else if sub == SUBTYPE_PCM {
                pcm_kind(bits)
            } else {
                None
            }
        }
        _ => None,
    };

    let opened = (|| {
        let kind = kind?;
        // 100 ms shared-mode loopback buffer; we drain it every ~12 ms
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000,
                0,
                fmt_ptr,
                None,
            )
            .ok()?;
        let capture: IAudioCaptureClient = client.GetService().ok()?;
        client.Start().ok()?;
        Some(Capture {
            client: client.clone(),
            capture,
            channels,
            block_align,
            rate,
            kind,
            device_id,
        })
    })();
    CoTaskMemFree(Some(fmt_ptr as *const _));
    opened
}

/// Mono sample (channel average) of frame `f`.
unsafe fn read_mono(data: *const u8, f: usize, c: &Capture) -> f32 {
    let base = data.add(f * c.block_align);
    let mut sum = 0.0f32;
    for ch in 0..c.channels {
        sum += match c.kind {
            SampleKind::F32 => std::ptr::read_unaligned(base.add(ch * 4) as *const f32),
            SampleKind::I16 => std::ptr::read_unaligned(base.add(ch * 2) as *const i16) as f32 / 32768.0,
            SampleKind::I24 => {
                let p = base.add(ch * 3);
                let v = ((*p as i32) | ((*p.add(1) as i32) << 8) | ((*p.add(2) as i32) << 16)) << 8 >> 8;
                v as f32 / 8_388_608.0
            }
            SampleKind::I32 => {
                std::ptr::read_unaligned(base.add(ch * 4) as *const i32) as f32 / 2_147_483_648.0
            }
        };
    }
    sum / c.channels as f32
}

/// Demo mode (`FLUX_DEBUG=1` + `FLUX_DEMO_MEDIA`, see services/media/demo.rs): the demo song makes no
/// sound, and the PC's own audio mustn't move the bars in a screenshot or recording either, so they
/// follow a made-up beat instead of the loopback.
fn demo_levels_enabled() -> bool {
    crate::app_info::debug_enabled()
        && std::env::var("FLUX_DEMO_MEDIA").is_ok_and(|v| !v.eq_ignore_ascii_case("none"))
}

/// The bars for demo mode: a 120 bpm kick in the low bands, an off-beat hat up top, and slow
/// drifts in between, with the same fast attack / slower release feel as the live analyzer.
fn run_demo(wanted: &AtomicBool, frame_ms: &AtomicU32) -> ! {
    let start = Instant::now();
    let mut last = Instant::now();
    let mut level = [0.0f32; BANDS];
    let mut posted_live = false;
    loop {
        if !wanted.load(Ordering::Relaxed) {
            if posted_live {
                crate::qt::post_viz(&[], false);
                posted_live = false;
                level = [0.0; BANDS];
            }
            thread::sleep(Duration::from_millis(150));
            continue;
        }
        let dt = last.elapsed().as_secs_f32().min(0.25);
        last = Instant::now();
        let t = start.elapsed().as_secs_f32();
        let kick = (-(t * 2.0).fract() * 7.0).exp();
        let hat = (-(t * 2.0 + 0.5).fract() * 9.0).exp();
        let drift = |speed: f32, phase: f32| 0.5 + 0.5 * (t * speed + phase).sin();
        // bands: sub/kick · bass · low mids · presence · air
        let target = [
            0.25 + 0.70 * kick,
            0.30 + 0.45 * kick + 0.15 * drift(3.1, 0.0),
            0.35 + 0.35 * drift(4.3, 1.0) + 0.15 * kick,
            0.25 + 0.40 * drift(5.7, 2.0) + 0.25 * hat,
            0.15 + 0.30 * drift(7.9, 3.0) + 0.40 * hat,
        ];
        for (l, goal) in level.iter_mut().zip(target) {
            let rate = if goal > *l { 30.0 } else { 9.0 };
            *l += (goal - *l) * (1.0 - (-dt * rate).exp());
        }
        let mut bars = [0.0f32; BANDS];
        for (i, b) in BAR_ORDER.iter().enumerate() {
            bars[i] = level[*b].clamp(0.0, 1.0);
        }
        crate::qt::post_viz(&bars, true);
        posted_live = true;
        thread::sleep(Duration::from_millis(frame_ms.load(Ordering::Relaxed) as u64));
    }
}

fn run(wanted: Arc<AtomicBool>, frame_ms: Arc<AtomicU32>) {
    if demo_levels_enabled() {
        run_demo(&wanted, &frame_ms);
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Some(en) = (unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
    }) else {
        return;
    };

    let mut cap: Option<Capture> = None;
    let mut ring = vec![0.0f32; FFT_N];
    let mut ring_pos = 0usize;
    let mut an = Analyzer::new();
    let mut posted_live = false;
    let mut last_post = Instant::now();
    let mut last_data = Instant::now();
    let mut last_dev_check = Instant::now();
    let mut retry_at: Option<Instant> = None;

    loop {
        if !wanted.load(Ordering::Relaxed) {
            cap = None;
            if posted_live {
                crate::qt::post_viz(&[], false);
                posted_live = false;
                an.reset();
                ring.iter_mut().for_each(|s| *s = 0.0);
            }
            thread::sleep(Duration::from_millis(150));
            continue;
        }

        if cap.is_none() {
            if retry_at.map(|t| Instant::now() < t).unwrap_or(false) {
                thread::sleep(Duration::from_millis(200));
                continue;
            }
            cap = unsafe { open(&en) };
            if cap.is_none() {
                // no device / unsupported format: hand the bars back to their own animation
                retry_at = Some(Instant::now() + Duration::from_secs(3));
                if posted_live {
                    crate::qt::post_viz(&[], false);
                    posted_live = false;
                }
                continue;
            }
            retry_at = None;
            last_dev_check = Instant::now();
            last_data = Instant::now();
            if crate::app_info::debug_enabled() {
                if let Some(c) = cap.as_ref() {
                    crate::app_info::log_trace(&format!("viz: capturing {} Hz, {} ch", c.rate, c.channels));
                }
            }
        }

        // follow the user switching output (speakers → headphones…)
        if last_dev_check.elapsed() >= Duration::from_secs(2) {
            last_dev_check = Instant::now();
            let now_id = unsafe { device_id_of(&en) }.unwrap_or_default();
            if cap.as_ref().map(|c| c.device_id != now_id).unwrap_or(false) {
                cap = None;
                continue;
            }
        }

        let mut healthy = true;
        if let Some(c) = cap.as_ref() {
            unsafe {
                loop {
                    let n = match c.capture.GetNextPacketSize() {
                        Ok(n) => n,
                        Err(_) => {
                            healthy = false;
                            break;
                        }
                    };
                    if n == 0 {
                        break;
                    }
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let mut frames = 0u32;
                    let mut flags = 0u32;
                    if c
                        .capture
                        .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                        .is_err()
                    {
                        healthy = false;
                        break;
                    }
                    let silent = (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null();
                    for f in 0..frames as usize {
                        ring[ring_pos] = if silent { 0.0 } else { read_mono(data, f, c) };
                        ring_pos = (ring_pos + 1) % FFT_N;
                    }
                    let _ = c.capture.ReleaseBuffer(frames);
                    if frames > 0 {
                        last_data = Instant::now();
                    }
                }
            }
        }
        if !healthy {
            // device invalidated (unplugged, format change…): reopen on the next pass
            cap = None;
            continue;
        }

        let every = Duration::from_millis(frame_ms.load(Ordering::Relaxed) as u64);
        if last_post.elapsed() >= every {
            let dt = last_post.elapsed().as_secs_f32().min(0.25);
            last_post = Instant::now();
            // loopback delivers no packets while nothing is being rendered: let the bars settle
            let bands = if last_data.elapsed() > Duration::from_millis(150) {
                an.decay(dt)
            } else {
                let rate = cap.as_ref().map(|c| c.rate).unwrap_or(48_000.0);
                an.analyze(&ring, ring_pos, rate, dt)
            };
            let mut bars = [0.0f32; BANDS];
            for (i, b) in BAR_ORDER.iter().enumerate() {
                bars[i] = bands[*b];
            }
            crate::qt::post_viz(&bars, true);
            posted_live = true;
        }

        thread::sleep(Duration::from_millis(12));
    }
}

struct Analyzer {
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    level: [f32; BANDS],
    ref_db: f32,
    // debug: raw band levels (dB, before tilt), dumped every couple of seconds with FLUX_DEBUG=1
    dbg_at: Option<Instant>,
}

impl Analyzer {
    fn new() -> Self {
        let window = (0..FFT_N)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / (FFT_N as f32 - 1.0)).cos())
            .collect();
        Self {
            window,
            re: vec![0.0; FFT_N],
            im: vec![0.0; FFT_N],
            level: [0.0; BANDS],
            ref_db: 0.0,
            dbg_at: None,
        }
    }

    fn reset(&mut self) {
        self.level = [0.0; BANDS];
        self.ref_db = 0.0;
    }

    fn decay(&mut self, dt: f32) -> [f32; BANDS] {
        let k = (1.0 - 6.0 * dt).clamp(0.0, 1.0);
        for v in self.level.iter_mut() {
            *v *= k;
        }
        self.level
    }

    fn analyze(&mut self, ring: &[f32], pos: usize, rate: f32, dt: f32) -> [f32; BANDS] {
        for i in 0..FFT_N {
            self.re[i] = ring[(pos + i) % FFT_N] * self.window[i];
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im);

        let bin_hz = rate / FFT_N as f32;
        let mut db = [0.0f32; BANDS];
        for b in 0..BANDS {
            let lo = ((EDGES[b] / bin_hz).floor() as usize).max(1);
            let hi = ((EDGES[b + 1] / bin_hz).ceil() as usize)
                .min(FFT_N / 2)
                .max(lo + 1);
            let mut p = 0.0f32;
            for k in lo..hi {
                p += self.re[k] * self.re[k] + self.im[k] * self.im[k];
            }
            p /= (hi - lo) as f32;
            // music loses energy as pitch rises; tilt upward so hi-hats and vocals move as
            // visibly as the kick
            db[b] = 10.0 * (p + 1e-12).log10() + TILT_DB * b as f32;
        }
        if crate::app_info::debug_enabled()
            && self.dbg_at.map(|t| t.elapsed() >= Duration::from_secs(2)).unwrap_or(true)
        {
            self.dbg_at = Some(Instant::now());
            let raw: Vec<String> = (0..BANDS).map(|b| format!("{:.1}", db[b] - TILT_DB * b as f32)).collect();
            crate::app_info::log_trace(&format!("viz: raw dB [{}] ref {:.1} levels {:?}", raw.join(", "), self.ref_db, self.level));
        }

        // automatic gain: the reference follows the loudest band up at once and drifts down
        // slowly, so quiet passages still move and loud drops don't pin every bar at the top
        let peak = db.iter().cloned().fold(f32::MIN, f32::max);
        self.ref_db = if peak > self.ref_db {
            peak
        } else {
            (self.ref_db - 9.0 * dt).max(peak)
        };
        let reference = self.ref_db.max(4.0);
        const RANGE: f32 = 30.0;

        for b in 0..BANDS {
            let target = ((db[b] - (reference - RANGE)) / RANGE).clamp(0.0, 1.0);
            // fast attack, softer release (scaled to the frame rate)
            let k = if target > self.level[b] {
                (0.75 * dt * 30.0).min(1.0)
            } else {
                (0.22 * dt * 30.0).min(1.0)
            };
            self.level[b] += (target - self.level[b]) * k;
        }
        self.level
    }
}

/// In-place radix-2 FFT (`re.len()` must be a power of two).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len / 2;
        let mut start = 0;
        while start < n {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..half {
                let a = start + k;
                let b = a + half;
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            start += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_finds_a_pure_tone() {
        let rate = 48_000.0f32;
        let hz = 1_500.0f32;
        let mut re: Vec<f32> = (0..FFT_N)
            .map(|i| (2.0 * PI * hz * i as f32 / rate).sin())
            .collect();
        let mut im = vec![0.0f32; FFT_N];
        fft(&mut re, &mut im);
        let peak_bin = (1..FFT_N / 2)
            .max_by(|&a, &b| {
                let pa = re[a] * re[a] + im[a] * im[a];
                let pb = re[b] * re[b] + im[b] * im[b];
                pa.partial_cmp(&pb).unwrap()
            })
            .unwrap();
        let expected = (hz / (rate / FFT_N as f32)).round() as usize;
        assert!((peak_bin as i64 - expected as i64).abs() <= 1, "peak {} vs {}", peak_bin, expected);
    }

    #[test]
    fn a_tone_lights_its_own_band_most() {
        // 1.5 kHz sits in the "presence" band (1000–2600 Hz → band index 3)
        let rate = 48_000.0f32;
        let ring: Vec<f32> = (0..FFT_N)
            .map(|i| 0.5 * (2.0 * PI * 1_500.0 * i as f32 / rate).sin())
            .collect();
        let mut an = Analyzer::new();
        let mut lv = [0.0f32; BANDS];
        for _ in 0..30 {
            lv = an.analyze(&ring, 0, rate, 1.0 / 30.0);
        }
        let loudest = (0..BANDS)
            .max_by(|&a, &b| lv[a].partial_cmp(&lv[b]).unwrap())
            .unwrap();
        assert_eq!(loudest, 3, "levels {:?}", lv);
    }
}
