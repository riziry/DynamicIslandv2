// Wi-Fi / Ethernet adapter status + SSID & WinRT Bluetooth Classic + BLE DeviceWatcher.
use crate::services::{AppEvent, EventSink};
use regex::Regex;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::Devices::Bluetooth::{
    BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice,
};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;

pub fn start_network_monitor(sink: EventSink) {
    thread::spawn(move || {
        let mut last: Option<String> = None;
        loop {
            let (state, ssid) = probe_network();
            let key = format!("{}:{}", state, ssid);
            if let Some(prev) = &last {
                if prev != &key {
                    last = Some(key);
                    sink.send(AppEvent::NetworkChanged { state, ssid });
                }
            } else {
                // Record baseline at startup without firing toast
                last = Some(key);
            }
            thread::sleep(Duration::from_millis(3000));
        }
    });
}

fn probe_network() -> (String, String) {
    unsafe {
        let mut size = 32768u32;
        let mut buf = vec![0u8; size as usize];
        let mut rc = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            GAA_FLAG_INCLUDE_GATEWAYS,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut size,
        );
        if rc == ERROR_BUFFER_OVERFLOW.0 {
            buf.resize(size as usize, 0);
            rc = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                GAA_FLAG_INCLUDE_GATEWAYS,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut size,
            );
        }
        if rc != 0 {
            return ("off".to_string(), String::new());
        }

        let mut state = "off";
        let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !cur.is_null() {
            let a = &*cur;
            if a.OperStatus == IfOperStatusUp && !a.FirstGatewayAddress.is_null() {
                let desc = a.Description.to_string().unwrap_or_default();
                let friendly = a.FriendlyName.to_string().unwrap_or_default();
                let low = format!("{} {}", desc, friendly).to_ascii_lowercase();
                let virtual_nic = [
                    "virtual",
                    "hyper-v",
                    "vmware",
                    "loopback",
                    "bluetooth",
                    "tap-",
                    "wsl",
                ]
                .iter()
                .any(|v| low.contains(v));

                if !virtual_nic {
                    if a.IfType == IF_TYPE_IEEE80211 {
                        state = "wifi";
                        break;
                    } else if a.IfType == IF_TYPE_ETHERNET_CSMACD {
                        state = "eth";
                    }
                }
            }
            cur = a.Next;
        }

        let ssid = if state == "wifi" {
            query_wifi_ssid()
        } else {
            String::new()
        };
        (state.to_string(), ssid)
    }
}

fn query_wifi_ssid() -> String {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if let Ok(re) = Regex::new(r"(?m)^\s*SSID\s*:\s*(.+)$") {
        if let Some(cap) = re.captures(&text) {
            return cap[1].trim().to_string();
        }
    }
    String::new()
}

pub struct BluetoothService {
    _watchers: Vec<DeviceWatcher>,
    pub available: bool,
}

impl BluetoothService {
    pub fn new(sink: EventSink) -> Self {
        let names: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
        let mut watchers = Vec::new();

        let mut selectors = Vec::new();
        if let Ok(s1) =
            BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)
        {
            selectors.push(s1);
        }
        if let Ok(s2) = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ) {
            selectors.push(s2);
        }

        for aqs in selectors {
            let Ok(w) = DeviceInformation::CreateWatcherAqsFilter(&aqs) else {
                continue;
            };
            let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));

            {
                let names = names.clone();
                let ready = ready.clone();
                let sink = sink.clone();
                let _ = w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
                    move |_, info| {
                        if let Some(info) = info {
                            let id = info.Id().map(|s| s.to_string()).unwrap_or_default();
                            let name = info.Name().map(|s| s.to_string()).unwrap_or_default();
                            if !id.is_empty() {
                                let mut map = names.lock().unwrap();
                                let known = map.contains_key(&id);
                                map.insert(id, name.clone());
                                drop(map);
                                if ready.load(std::sync::atomic::Ordering::SeqCst)
                                    && !known
                                    && !name.is_empty()
                                {
                                    sink.send(AppEvent::BluetoothChanged {
                                        name,
                                        connected: true,
                                    });
                                }
                            }
                        }
                        Ok(())
                    },
                ));
            }

            {
                let names = names.clone();
                let sink = sink.clone();
                let _ = w.Removed(
                    &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                        move |_, upd| {
                            if let Some(upd) = upd {
                                let id = upd.Id().map(|s| s.to_string()).unwrap_or_default();
                                let removed = names.lock().unwrap().remove(&id);
                                if let Some(name) = removed {
                                    if !name.is_empty() {
                                        sink.send(AppEvent::BluetoothChanged {
                                            name,
                                            connected: false,
                                        });
                                    }
                                }
                            }
                            Ok(())
                        },
                    ),
                );
            }

            {
                let ready = ready.clone();
                let _ = w.EnumerationCompleted(&TypedEventHandler::<
                    DeviceWatcher,
                    windows::core::IInspectable,
                >::new(move |_, _| {
                    ready.store(true, std::sync::atomic::Ordering::SeqCst);
                    Ok(())
                }));
            }

            if w.Start().is_ok() {
                watchers.push(w);
            }
        }

        let available = !watchers.is_empty();
        Self {
            _watchers: watchers,
            available,
        }
    }
}
