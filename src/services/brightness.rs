// Laptop/ACPI screen brightness via WMI root\WMI.
use crate::services::{AppEvent, EventSink};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows::core::{w, BSTR, VARIANT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};

pub struct BrightnessService {
    pub available: Arc<AtomicBool>,
    pub level: Arc<AtomicI32>,
    pending: Arc<AtomicI32>,
    busy: Arc<AtomicBool>,
}

impl BrightnessService {
    pub fn new(sink: EventSink) -> Self {
        let available = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicI32::new(50));
        let pending = Arc::new(AtomicI32::new(-1));
        let busy = Arc::new(AtomicBool::new(false));

        let avail_c = available.clone();
        let level_c = level.clone();
        let busy_c = busy.clone();
        thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Some(svc) = connect_wmi(w!("ROOT\\WMI")) {
                if let Some(init) = query_current_brightness(&svc) {
                    level_c.store(init, Ordering::SeqCst);
                    avail_c.store(true, Ordering::SeqCst);

                    let wql = BSTR::from("WQL");
                    let query = BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent");
                    if let Ok(en) = svc.ExecNotificationQuery(
                        &wql,
                        &query,
                        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                        None,
                    ) {
                        loop {
                            let mut row: [Option<IWbemClassObject>; 1] = [None];
                            let mut ret = 0u32;
                            let hr = en.Next(2000, &mut row, &mut ret);
                            if hr.is_ok() && ret == 1 {
                                if let Some(obj) = &row[0] {
                                    if let Some(b) = get_int_prop(obj, w!("Brightness")) {
                                        let prev = level_c.swap(b, Ordering::SeqCst);
                                        if !busy_c.load(Ordering::SeqCst) && prev != b {
                                            sink.send(AppEvent::BrightnessChanged(b));
                                        }
                                    }
                                }
                            } else {
                                thread::sleep(Duration::from_millis(250));
                            }
                        }
                    }
                }
            }
            CoUninitialize();
        });

        Self {
            available,
            level,
            pending,
            busy,
        }
    }

    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::Relaxed)
    }

    pub fn get(&self) -> i32 {
        self.level.load(Ordering::Relaxed)
    }

    pub fn set(&self, v: i32) {
        let v = v.clamp(0, 100);
        self.level.store(v, Ordering::SeqCst);
        self.pending.store(v, Ordering::SeqCst);
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let pending = self.pending.clone();
        let busy = self.busy.clone();
        thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Some(svc) = connect_wmi(w!("ROOT\\WMI")) {
                loop {
                    let target = pending.swap(-1, Ordering::SeqCst);
                    if target < 0 {
                        break;
                    }
                    set_wmi_brightness(&svc, target as u8);
                }
            }
            busy.store(false, Ordering::SeqCst);
            CoUninitialize();
        });
    }
}

pub unsafe fn connect_wmi(ns: windows::core::PCWSTR) -> Option<IWbemServices> {
    let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
    let ns_bstr = BSTR::from_wide(ns.as_wide()).ok()?;
    let svc = loc
        .ConnectServer(&ns_bstr, None, None, None, 0, None, None)
        .ok()?;
    let _ = CoSetProxyBlanket(
        &svc,
        10, // RPC_C_AUTHN_WINNT
        0,  // RPC_C_AUTHZ_NONE
        None,
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    );
    Some(svc)
}

unsafe fn query_current_brightness(svc: &IWbemServices) -> Option<i32> {
    let wql = BSTR::from("WQL");
    let q = BSTR::from("SELECT CurrentBrightness FROM WmiMonitorBrightness");
    let en = svc
        .ExecQuery(
            &wql,
            &q,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
        .ok()?;
    let mut row: [Option<IWbemClassObject>; 1] = [None];
    let mut ret = 0u32;
    if en.Next(WBEM_INFINITE, &mut row, &mut ret).is_ok() && ret == 1 {
        if let Some(obj) = &row[0] {
            return get_int_prop(obj, w!("CurrentBrightness"));
        }
    }
    None
}

pub unsafe fn get_int_prop(obj: &IWbemClassObject, name: windows::core::PCWSTR) -> Option<i32> {
    let mut val = VARIANT::new();
    if obj.Get(name, 0, &mut val, None, None).is_err() {
        return None;
    }
    let raw = val.as_raw();
    let vt = raw.Anonymous.Anonymous.vt;
    match vt {
        17 => return Some(raw.Anonymous.Anonymous.Anonymous.bVal as i32), // VT_UI1
        16 => return Some(raw.Anonymous.Anonymous.Anonymous.cVal as i32), // VT_I1
        2 => return Some(raw.Anonymous.Anonymous.Anonymous.iVal as i32),  // VT_I2
        18 => return Some(raw.Anonymous.Anonymous.Anonymous.uiVal as i32), // VT_UI2
        3 | 22 => return Some(raw.Anonymous.Anonymous.Anonymous.lVal),    // VT_I4 / VT_INT
        19 | 23 => return Some(raw.Anonymous.Anonymous.Anonymous.ulVal as i32), // VT_UI4 / VT_UINT
        _ => {}
    }
    if let Ok(i) = i32::try_from(&val) {
        return Some(i);
    }
    if let Ok(u) = u32::try_from(&val) {
        return Some(u as i32);
    }
    val.to_string().parse::<i32>().ok()
}

unsafe fn set_wmi_brightness(svc: &IWbemServices, brightness: u8) {
    let wql = BSTR::from("WQL");
    let q = BSTR::from("SELECT * FROM WmiMonitorBrightnessMethods");
    let Ok(en) = svc.ExecQuery(
        &wql,
        &q,
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    ) else {
        return;
    };
    let cls_name = BSTR::from("WmiMonitorBrightnessMethods");
    let method_name = BSTR::from("WmiSetBrightness");
    let mut cls_obj: Option<IWbemClassObject> = None;
    if svc
        .GetObject(&cls_name, Default::default(), None, Some(&mut cls_obj), None)
        .is_err()
    {
        return;
    }
    let Some(cls_obj) = cls_obj else { return };
    let mut in_sig: Option<IWbemClassObject> = None;
    if cls_obj
        .GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, std::ptr::null_mut())
        .is_err()
    {
        return;
    }
    let Some(in_sig) = in_sig else { return };

    loop {
        let mut row: [Option<IWbemClassObject>; 1] = [None];
        let mut ret = 0u32;
        if en.Next(WBEM_INFINITE, &mut row, &mut ret).is_err() || ret == 0 {
            break;
        }
        let Some(inst) = &row[0] else { continue };
        let mut path_var = VARIANT::new();
        if inst.Get(w!("__PATH"), 0, &mut path_var, None, None).is_err() {
            continue;
        }
        let Ok(path_bstr) = BSTR::try_from(&path_var) else {
            continue;
        };
        if let Ok(params) = in_sig.SpawnInstance(0) {
            let v_timeout = VARIANT::from(1u32);
            let _ = params.Put(w!("Timeout"), 0, &v_timeout, 0);

            let v_br = VARIANT::from(brightness);
            let _ = params.Put(w!("Brightness"), 0, &v_br, 0);

            let _ = svc.ExecMethod(
                &path_bstr,
                &method_name,
                Default::default(),
                None,
                &params,
                None,
                None,
            );
        }
    }
}
