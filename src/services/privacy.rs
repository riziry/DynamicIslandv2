// Which apps are using the camera or the microphone right now, for the island's privacy dots
// (green = camera, orange = microphone, like a phone's status bar).
//
// - Microphone: the audio sessions on every active recording device. An *active* session is an
//   app capturing from it right now (what Windows' own microphone icon in the tray reflects).
//   Polled about once a second; an app counts after two polls in a row (a quick device probe
//   doesn't flash a dot) and stops counting after two misses.
// - Camera: Media Foundation's sensor activity monitor (Windows 10 1809+), which reports the
//   processes streaming from each camera, as it happens.
//
// (The registry's capability consent store, LastUsedTimeStart / LastUsedTimeStop, isn't written
// for desktop apps on current Windows 11 builds, so it can't tell when Firefox, Discord or Zoom
// use a device: measured 2026-12-05 by opening the microphone and watching it stay empty.)
use super::{AppEvent, EventSink};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{
    eCapture, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::Media::MediaFoundation::{
    IMFSensorActivitiesReport, IMFSensorActivitiesReportCallback,
    IMFSensorActivitiesReportCallback_Impl, IMFSensorActivityMonitor,
    MFCreateSensorActivityMonitor, MFStartup, MFSTARTUP_LITE, MF_VERSION,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrivacyState {
    /// friendly names of the apps using each device, sorted
    pub camera: Vec<String>,
    pub mic: Vec<String>,
}

pub fn start_privacy_monitor(sink: EventSink) {
    let _ = thread::Builder::new()
        .name("privacy-watch".into())
        .spawn(move || run(sink));
}

fn run(sink: EventSink) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    // camera reports arrive on Media Foundation's threads: they set the pids and wake us
    let (wake_tx, wake_rx) = channel::<()>();
    let cam_pids: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
    let _camera = CameraWatch::start(cam_pids.clone(), wake_tx);
    let mut mic = MicWatch::new(Some(std::process::id()));
    let mut names = Names::default();
    let mut last: Option<PrivacyState> = None;
    loop {
        let mic_pids = mic.poll();
        let cams = cam_pids.lock().map(|g| g.clone()).unwrap_or_default();
        let now = PrivacyState {
            camera: names.of(&cams),
            mic: names.of(&mic_pids),
        };
        if last.as_ref() != Some(&now) {
            sink.send(AppEvent::PrivacyChanged(now.clone()));
            last = Some(now);
        }
        // a camera report wakes us at once; the microphone is looked at about once a second
        match wake_rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                thread::sleep(Duration::from_millis(1000));
            }
        }
    }
}

// ---- Microphone -----------------------------------------------------------------------------

/// The processes capturing from any recording device, with a little hysteresis.
struct MicWatch {
    en: Option<IMMDeviceEnumerator>,
    managers: Vec<IAudioSessionManager2>,
    listed_at: Option<Instant>,
    /// pid → consecutive polls it was seen active (positive) or missing (negative)
    streak: HashMap<u32, i32>,
    exclude: Option<u32>,
}

impl MicWatch {
    fn new(exclude: Option<u32>) -> Self {
        let en = unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
        };
        Self {
            en,
            managers: Vec::new(),
            listed_at: None,
            streak: HashMap::new(),
            exclude,
        }
    }

    /// The recording devices' session managers, listed again every 15 s (a headset plugged in)
    fn refresh(&mut self) {
        if self.listed_at.is_some_and(|t| t.elapsed() < Duration::from_secs(15)) {
            return;
        }
        self.listed_at = Some(Instant::now());
        self.managers.clear();
        let Some(en) = &self.en else { return };
        unsafe {
            let Ok(col) = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else {
                return;
            };
            for i in 0..col.GetCount().unwrap_or(0) {
                if let Ok(dev) = col.Item(i) {
                    if let Ok(m) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                        self.managers.push(m);
                    }
                }
            }
        }
    }

    /// Processes with an active capture session right now (no hysteresis).
    fn active_now(&mut self) -> Vec<u32> {
        self.refresh();
        let mut out = Vec::new();
        for m in &self.managers {
            unsafe {
                let Ok(list) = m.GetSessionEnumerator() else { continue };
                for j in 0..list.GetCount().unwrap_or(0) {
                    let Ok(ctl) = list.GetSession(j) else { continue };
                    if ctl.GetState().ok() != Some(AudioSessionStateActive) {
                        continue;
                    }
                    let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                    let pid = ctl2.GetProcessId().unwrap_or(0);
                    if pid != 0 && Some(pid) != self.exclude {
                        out.push(pid);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Active for two polls in a row to count, missing for two to stop counting.
    fn poll(&mut self) -> Vec<u32> {
        let now = self.active_now();
        hysteresis(&mut self.streak, &now)
    }
}

/// One poll of the microphone's hysteresis: `streak` keeps, per pid, how many polls in a row it
/// was seen (positive) or missing (negative). Returns the pids that count.
fn hysteresis(streak: &mut HashMap<u32, i32>, now: &[u32]) -> Vec<u32> {
    for pid in now {
        let s = streak.entry(*pid).or_insert(0);
        *s = if *s < 0 { 1 } else { (*s + 1).min(2) };
    }
    streak.retain(|pid, s| {
        if !now.contains(pid) {
            *s = if *s > 0 { (*s).min(2) - 3 } else { *s - 1 };
        }
        *s > -2
    });
    // counting: seen 2 in a row, or recently counted and missing only once
    let mut out: Vec<u32> = streak
        .iter()
        .filter(|(_, s)| **s >= 2 || **s == -1)
        .map(|(p, _)| *p)
        .collect();
    out.sort_unstable();
    out
}

// ---- Camera ---------------------------------------------------------------------------------

#[implement(IMFSensorActivitiesReportCallback)]
struct CameraReports {
    pids: Arc<Mutex<Vec<u32>>>,
    wake: Mutex<Sender<()>>,
}

impl IMFSensorActivitiesReportCallback_Impl for CameraReports_Impl {
    fn OnActivitiesReport(
        &self,
        report: Option<&IMFSensorActivitiesReport>,
    ) -> windows::core::Result<()> {
        let Some(r) = report else { return Ok(()) };
        let mut pids = Vec::new();
        unsafe {
            for i in 0..r.GetCount().unwrap_or(0) {
                let Ok(a) = r.GetActivityReport(i) else { continue };
                for j in 0..a.GetProcessCount().unwrap_or(0) {
                    let Ok(p) = a.GetProcessActivity(j) else { continue };
                    if p.GetStreamingState().map(|b| b.as_bool()).unwrap_or(false) {
                        if let Ok(pid) = p.GetProcessId() {
                            pids.push(pid);
                        }
                    }
                }
            }
        }
        pids.sort_unstable();
        pids.dedup();
        if let Ok(mut g) = self.pids.lock() {
            *g = pids;
        }
        if let Ok(w) = self.wake.lock() {
            let _ = w.send(());
        }
        Ok(())
    }
}

/// Keeps the sensor activity monitor running (it stops when this is dropped).
struct CameraWatch {
    monitor: Option<IMFSensorActivityMonitor>,
}

impl CameraWatch {
    fn start(pids: Arc<Mutex<Vec<u32>>>, wake: Sender<()>) -> Self {
        let monitor = unsafe {
            let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
            let cb: IMFSensorActivitiesReportCallback = CameraReports {
                pids,
                wake: Mutex::new(wake),
            }
            .into();
            MFCreateSensorActivityMonitor(&cb)
                .ok()
                .filter(|m| m.Start().is_ok())
        };
        if monitor.is_none() {
            crate::app_info::log_trace("privacy: the camera activity monitor isn't available");
        }
        Self { monitor }
    }
}

impl Drop for CameraWatch {
    fn drop(&mut self) {
        if let Some(m) = &self.monitor {
            unsafe {
                let _ = m.Stop();
            }
        }
    }
}

// ---- Names ----------------------------------------------------------------------------------

/// pid → the app's name, remembered while the pid keeps the same exe.
#[derive(Default)]
struct Names {
    cache: HashMap<u32, (String, String)>,
}

impl Names {
    fn of(&mut self, pids: &[u32]) -> Vec<String> {
        let mut out: Vec<String> = pids.iter().filter_map(|&p| self.name(p)).collect();
        out.sort();
        out.dedup();
        out
    }

    fn name(&mut self, pid: u32) -> Option<String> {
        let path = process_path(pid).unwrap_or_default();
        if let Some((p, n)) = self.cache.get(&pid) {
            if *p == path {
                return Some(n.clone());
            }
        }
        let name = if path.is_empty() {
            // a process we may not look into (a service): still worth a dot
            "An app".to_string()
        } else {
            app_name(&path)
        };
        if self.cache.len() > 64 {
            self.cache.clear();
        }
        self.cache.insert(pid, (path, name.clone()));
        Some(name)
    }
}

fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// "C:\Program Files\Zoom\bin\Zoom.exe" → the exe's description ("Zoom Workplace"), else "Zoom".
fn app_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if file.eq_ignore_ascii_case("svchost.exe") {
        return "Windows".into();
    }
    if let Some(d) = file_description(path) {
        return d;
    }
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    let mut c = stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "An app".into(),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The FileDescription in an exe's version info ("Google Chrome", "Discord").
fn file_description(path: &str) -> Option<String> {
    unsafe {
        let wpath = wide(path);
        let mut handle = 0u32;
        let sz = GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), Some(&mut handle));
        if sz == 0 {
            return None;
        }
        let mut buf = vec![0u8; sz as usize];
        GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), 0, sz, buf.as_mut_ptr() as *mut c_void).ok()?;
        // the first language/codepage pair it lists
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let trans = wide("\\VarFileInfo\\Translation");
        let (lang, cp) = if VerQueryValueW(
            buf.as_ptr() as *const c_void,
            PCWSTR(trans.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            && !ptr.is_null()
            && len >= 4
        {
            let p = ptr as *const u16;
            (*p, *p.add(1))
        } else {
            (0x0409, 0x04B0)
        };
        let q = wide(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", lang, cp));
        ptr = std::ptr::null_mut();
        len = 0;
        if !VerQueryValueW(buf.as_ptr() as *const c_void, PCWSTR(q.as_ptr()), &mut ptr, &mut len)
            .as_bool()
            || ptr.is_null()
            || len == 0
        {
            return None;
        }
        let s = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        let d = String::from_utf16_lossy(&s[..end]).trim().to_string();
        // some exes describe themselves as "Application" or leave it blank
        (!d.is_empty() && d.len() <= 48 && !d.eq_ignore_ascii_case("application")).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fall_back_to_the_file_name() {
        assert_eq!(app_name("Z:\\nowhere\\obs64.exe"), "Obs64");
        assert_eq!(app_name("C:\\Windows\\System32\\svchost.exe"), "Windows");
    }

    #[test]
    fn mic_hysteresis_needs_two_polls_each_way() {
        let mut streak = HashMap::new();
        let mut step = |now: &[u32]| hysteresis(&mut streak, now);
        assert_eq!(step(&[7]), Vec::<u32>::new()); // a quick probe: not yet
        assert_eq!(step(&[]), Vec::<u32>::new()); // gone again: never shown
        assert_eq!(step(&[7]), Vec::<u32>::new());
        assert_eq!(step(&[7]), vec![7]); // two in a row: shown
        assert_eq!(step(&[7]), vec![7]);
        assert_eq!(step(&[]), vec![7]); // one miss: still shown
        assert_eq!(step(&[]), Vec::<u32>::new()); // two: gone
    }

    // Opens the default microphone for a few seconds (the audio is thrown away) and prints what
    // the watcher sees: `cargo test live_privacy_mic -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_privacy_mic() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use windows::Win32::Media::Audio::{
            eConsole, IAudioCaptureClient, IAudioClient, AUDCLNT_SHAREMODE_SHARED,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // this test's own process is the one capturing: don't leave it out
        let mut watch = MicWatch::new(None);
        let mut names = Names::default();
        let mut report = |label: &str, w: &mut MicWatch| {
            let pids = w.poll();
            println!("{:<8} counted: {:?}", label, names.of(&pids));
        };
        report("before", &mut watch);
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let cap = thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).expect("enumerator");
            let dev = en.GetDefaultAudioEndpoint(eCapture, eConsole).expect("a microphone");
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).expect("audio client");
            let fmt = client.GetMixFormat().expect("format");
            client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, fmt, None)
                .expect("initialize");
            let capc: IAudioCaptureClient = client.GetService().expect("capture client");
            client.Start().expect("start");
            println!("(mic open)");
            while !stop2.load(Ordering::SeqCst) {
                while capc.GetNextPacketSize().unwrap_or(0) > 0 {
                    let mut data = std::ptr::null_mut();
                    let (mut frames, mut flags) = (0u32, 0u32);
                    if capc.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                        break;
                    }
                    let _ = capc.ReleaseBuffer(frames);
                }
                thread::sleep(Duration::from_millis(20));
            }
            let _ = client.Stop();
            println!("(mic closed)");
        });
        for i in 0..5 {
            thread::sleep(Duration::from_millis(1000));
            report(&format!("open {}", i), &mut watch);
        }
        stop.store(true, Ordering::SeqCst);
        let _ = cap.join();
        for i in 0..3 {
            thread::sleep(Duration::from_millis(1000));
            report(&format!("after {}", i), &mut watch);
        }
    }

    // Starts the camera activity monitor and prints its reports for a few seconds (open the
    // Camera app meanwhile to see one): `cargo test live_privacy_camera -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_privacy_camera() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let secs: u64 = std::env::var("PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
        let (tx, rx) = channel();
        let pids = Arc::new(Mutex::new(Vec::new()));
        let w = CameraWatch::start(pids.clone(), tx);
        println!("monitor running: {}", w.monitor.is_some());
        let t0 = Instant::now();
        let mut names = Names::default();
        while t0.elapsed() < Duration::from_secs(secs) {
            if rx.recv_timeout(Duration::from_millis(500)).is_ok() {
                let p = pids.lock().unwrap().clone();
                println!("{:5.1}s report: streaming {:?}", t0.elapsed().as_secs_f64(), names.of(&p));
            }
        }
    }
}
