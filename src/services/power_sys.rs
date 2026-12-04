// Battery status, Caffeine execution state, and SystemStats (CPU, RAM, Disk, Uptime, Processes, Temp).
use crate::services::brightness::{connect_wmi, get_int_prop};
use std::collections::VecDeque;
use std::mem::size_of;
use std::time::Instant;
use windows::core::{w, BSTR, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED,
    ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::SystemInformation::{
    GetSystemDirectoryW, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::System::Wmi::{
    IWbemClassObject, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
};

#[derive(Clone, Copy, Debug)]
pub struct BatteryInfo {
    pub no_battery: bool,
    pub percent: i32,
    pub ac_online: bool,
}

pub fn query_battery() -> BatteryInfo {
    unsafe {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut sps).is_err() {
            return BatteryInfo {
                no_battery: true,
                percent: 100,
                ac_online: true,
            };
        }
        let no_battery = (sps.BatteryFlag & 0x80) != 0 || sps.BatteryLifePercent > 100;
        BatteryInfo {
            no_battery,
            percent: (sps.BatteryLifePercent as i32).clamp(0, 100),
            ac_online: sps.ACLineStatus == 1,
        }
    }
}

/// Must be called on the persistent main UI thread!
pub fn set_caffeine_execution_state(on: bool) {
    unsafe {
        let flags = if on {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        let _ = SetThreadExecutionState(flags);
    }
}

#[derive(Clone, Debug, Default)]
pub struct StatsSnapshot {
    pub cpu: f64,
    pub mem_used: u64,
    pub mem_total: u64,
    pub commit_used: u64,
    pub commit_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub uptime_ms: u64,
    pub proc_count: usize,
    pub temp_c: Option<f64>,
}

pub struct SystemStats {
    last_idle: u64,
    last_total: u64,
    has_baseline: bool,
    pub history: VecDeque<f64>,
    pub latest: StatsSnapshot,
    temp_tried: bool,
    temp_in_flight: bool,
    last_temp: Option<(Instant, Option<f64>)>,
}

impl SystemStats {
    pub fn new() -> Self {
        let mut s = Self {
            last_idle: 0,
            last_total: 0,
            has_baseline: false,
            history: VecDeque::with_capacity(40),
            latest: StatsSnapshot::default(),
            temp_tried: false,
            temp_in_flight: false,
            last_temp: None,
        };
        // Take initial CPU baseline
        let _ = s.sample_sync();
        s
    }

    pub fn sample_sync(&mut self) -> StatsSnapshot {
        unsafe {
            // 1. CPU
            let mut idle_ft = FILETIME::default();
            let mut kern_ft = FILETIME::default();
            let mut user_ft = FILETIME::default();
            let mut cpu = self.latest.cpu;
            if GetSystemTimes(Some(&mut idle_ft), Some(&mut kern_ft), Some(&mut user_ft)).is_ok() {
                let idle = ft_u64(idle_ft);
                let total = ft_u64(kern_ft) + ft_u64(user_ft);
                if self.has_baseline {
                    let dt = total.saturating_sub(self.last_total);
                    let di = idle.saturating_sub(self.last_idle);
                    cpu = if dt > 0 {
                        (1.0 - (di as f64 / dt as f64)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    if self.history.len() >= 40 {
                        self.history.pop_front();
                    }
                    self.history.push_back(cpu);
                }
                self.last_idle = idle;
                self.last_total = total;
                self.has_baseline = true;
            }

            // 2. RAM & Commit
            let mut ms = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            let _ = GlobalMemoryStatusEx(&mut ms);
            let mem_total = ms.ullTotalPhys;
            let mem_used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
            let commit_total = ms.ullTotalPageFile;
            let commit_used = ms.ullTotalPageFile.saturating_sub(ms.ullAvailPageFile);

            // 3. System Drive Disk Space
            let mut sys_buf = [0u16; 260];
            let len = GetSystemDirectoryW(Some(&mut sys_buf)) as usize;
            let root: Vec<u16> = if len >= 3 {
                vec![sys_buf[0], sys_buf[1], sys_buf[2], 0]
            } else {
                vec![b'C' as u16, b':' as u16, b'\\' as u16, 0]
            };
            let mut total_bytes = 0u64;
            let mut free_bytes = 0u64;
            let _ = GetDiskFreeSpaceExW(
                PCWSTR(root.as_ptr()),
                None,
                Some(&mut total_bytes),
                Some(&mut free_bytes),
            );
            let disk_used = total_bytes.saturating_sub(free_bytes);

            // 4. Uptime & Processes
            let uptime_ms = GetTickCount64();
            let mut pids = vec![0u32; 4096];
            let mut needed = 0u32;
            let proc_count = if K32EnumProcesses(
                pids.as_mut_ptr(),
                (pids.len() * 4) as u32,
                &mut needed,
            )
            .as_bool()
            {
                (needed as usize) / 4
            } else {
                0
            };

            // 5. Thermal zone temp is read off-thread (WMI is slow); keep the last value here.
            let temp_c = self.latest.temp_c;

            let snap = StatsSnapshot {
                cpu,
                mem_used,
                mem_total,
                commit_used,
                commit_total,
                disk_used,
                disk_total: total_bytes,
                uptime_ms,
                proc_count,
                temp_c,
            };
            self.latest = snap.clone();
            snap
        }
    }

    /// True when a background temperature read should start now: at most every 5 s, one at a
    /// time, and never again once the first attempt showed this PC has no readable sensor.
    pub fn begin_temp_read(&mut self) -> bool {
        if self.temp_in_flight || (self.temp_tried && self.latest.temp_c.is_none()) {
            return false;
        }
        let stale = self
            .last_temp
            .map(|(at, _)| at.elapsed().as_secs() >= 5)
            .unwrap_or(true);
        if stale {
            self.temp_tried = true;
            self.temp_in_flight = true;
        }
        stale
    }

    pub fn finish_temp_read(&mut self, temp_c: Option<f64>) {
        self.temp_in_flight = false;
        self.last_temp = Some((Instant::now(), temp_c));
        self.latest.temp_c = temp_c;
    }
}

/// Blocking WMI temperature query; call it from a worker thread.
pub fn read_cpu_temp_blocking() -> Option<f64> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let t = read_cpu_temp();
        CoUninitialize();
        t
    }
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

unsafe fn read_cpu_temp() -> Option<f64> {
    if let Some(svc) = connect_wmi(w!("ROOT\\CIMV2")) {
        let wql = BSTR::from("WQL");
        let q = BSTR::from(
            "SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation",
        );
        if let Ok(en) = svc.ExecQuery(
            &wql,
            &q,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        ) {
            loop {
                let mut row: [Option<IWbemClassObject>; 1] = [None];
                let mut ret = 0u32;
                if en.Next(1500, &mut row, &mut ret).is_err() || ret == 0 {
                    break;
                }
                if let Some(obj) = &row[0] {
                    if let Some(k) = get_int_prop(obj, w!("Temperature")) {
                        if k > 200 {
                            return Some(k as f64 - 273.15);
                        }
                    }
                }
            }
        }
    }
    if let Some(svc) = connect_wmi(w!("ROOT\\WMI")) {
        let wql = BSTR::from("WQL");
        let q = BSTR::from("SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature");
        if let Ok(en) = svc.ExecQuery(
            &wql,
            &q,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        ) {
            let mut row: [Option<IWbemClassObject>; 1] = [None];
            let mut ret = 0u32;
            if en.Next(1500, &mut row, &mut ret).is_ok() && ret == 1 {
                if let Some(obj) = &row[0] {
                    if let Some(dk) = get_int_prop(obj, w!("CurrentTemperature")) {
                        if dk > 2000 {
                            return Some((dk as f64) / 10.0 - 273.15);
                        }
                    }
                }
            }
        }
    }
    None
}
