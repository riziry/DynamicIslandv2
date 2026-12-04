// CoreAudio speaker volume/mute OSD & microphone mute listener.
use crate::services::{AppEvent, EventSink};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{implement, GUID, PCWSTR};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eMultimedia, eRender, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
    EDataFlow, ERole,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

const SELF_CTX: GUID = GUID::from_u128(0x44796e49_736c_4175_6469_6f4374783031);

#[implement(IAudioEndpointVolumeCallback)]
struct VolCallback {
    sink: EventSink,
    is_mic: bool,
    last_mic_mute: AtomicBool,
}

impl IAudioEndpointVolumeCallback_Impl for VolCallback_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if data.is_null() {
            return Ok(());
        }
        unsafe {
            let d = &*data;
            let muted = d.bMuted.as_bool();
            let level = d.fMasterVolume.clamp(0.0, 1.0);
            if self.is_mic {
                let prev = self.last_mic_mute.swap(muted, Ordering::SeqCst);
                if prev != muted {
                    self.sink.send(AppEvent::MicMuteChanged { muted });
                }
            } else {
                // Suppress OSD echo if we initiated the change via slider drag?
                // IslandWindow checks osdDragging directly, while scroll/step wants OSD!
                let _ = d.guidEventContext;
                self.sink.send(AppEvent::VolumeChanged { level, muted });
            }
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceClient {
    sink: EventSink,
}

impl IMMNotificationClient_Impl for DeviceClient_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        role: ERole,
        _id: &PCWSTR,
    ) -> windows::core::Result<()> {
        if role == eMultimedia {
            self.sink.send(AppEvent::AudioRehook);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

pub struct AudioService {
    sink: EventSink,
    enumerator: Option<IMMDeviceEnumerator>,
    dev_client: Option<IMMNotificationClient>,
    speaker: Option<IAudioEndpointVolume>,
    speaker_cb: Option<IAudioEndpointVolumeCallback>,
    mic: Option<IAudioEndpointVolume>,
    mic_cb: Option<IAudioEndpointVolumeCallback>,
    pub level: f32,
    pub muted: bool,
    pub available: bool,
}

impl AudioService {
    pub fn new(sink: EventSink) -> Self {
        let mut s = Self {
            sink: sink.clone(),
            enumerator: None,
            dev_client: None,
            speaker: None,
            speaker_cb: None,
            mic: None,
            mic_cb: None,
            level: 0.5,
            muted: false,
            available: false,
        };
        unsafe {
            if let Ok(en) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                let client: IMMNotificationClient = DeviceClient { sink }.into();
                let _ = en.RegisterEndpointNotificationCallback(&client);
                s.dev_client = Some(client);
                s.enumerator = Some(en);
            }
        }
        s.rehook();
        let _ = Arc::new(());
        s
    }

    pub fn rehook(&mut self) {
        unsafe {
            if let (Some(sp), Some(cb)) = (self.speaker.take(), self.speaker_cb.take()) {
                let _ = sp.UnregisterControlChangeNotify(&cb);
            }
            if let (Some(mc), Some(cb)) = (self.mic.take(), self.mic_cb.take()) {
                let _ = mc.UnregisterControlChangeNotify(&cb);
            }
            self.available = false;

            let Some(en) = &self.enumerator else {
                return;
            };

            if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Ok(lv) = vol.GetMasterVolumeLevelScalar() {
                        self.level = lv.clamp(0.0, 1.0);
                    }
                    if let Ok(m) = vol.GetMute() {
                        self.muted = m.as_bool();
                    }
                    let cb: IAudioEndpointVolumeCallback = VolCallback {
                        sink: self.sink.clone(),
                        is_mic: false,
                        last_mic_mute: AtomicBool::new(false),
                    }
                    .into();
                    let _ = vol.RegisterControlChangeNotify(&cb);
                    self.speaker_cb = Some(cb);
                    self.speaker = Some(vol);
                    self.available = true;
                }
            }

            if let Ok(mdev) = en.GetDefaultAudioEndpoint(eCapture, eMultimedia) {
                if let Ok(mvol) = mdev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let init_mute = mvol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    let cb: IAudioEndpointVolumeCallback = VolCallback {
                        sink: self.sink.clone(),
                        is_mic: true,
                        last_mic_mute: AtomicBool::new(init_mute),
                    }
                    .into();
                    let _ = mvol.RegisterControlChangeNotify(&cb);
                    self.mic_cb = Some(cb);
                    self.mic = Some(mvol);
                }
            }
        }
    }

    pub fn set_level(&mut self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.level = v;
        if let Some(sp) = &self.speaker {
            unsafe {
                let _ = sp.SetMasterVolumeLevelScalar(v, &SELF_CTX);
                if v > 0.0 && self.muted {
                    let _ = sp.SetMute(false, &SELF_CTX);
                    self.muted = false;
                }
            }
        }
    }

    pub fn step(&mut self, dir: i32) {
        let snapped = (self.level * 50.0).round() / 50.0 + (dir as f32) * 0.02;
        self.set_level(snapped);
    }

    pub fn toggle_mute(&mut self) {
        if let Some(sp) = &self.speaker {
            unsafe {
                let next = !self.muted;
                if sp.SetMute(next, &SELF_CTX).is_ok() {
                    self.muted = next;
                }
            }
        }
    }
}

impl Drop for AudioService {
    fn drop(&mut self) {
        unsafe {
            if let (Some(sp), Some(cb)) = (self.speaker.take(), self.speaker_cb.take()) {
                let _ = sp.UnregisterControlChangeNotify(&cb);
            }
            if let (Some(mc), Some(cb)) = (self.mic.take(), self.mic_cb.take()) {
                let _ = mc.UnregisterControlChangeNotify(&cb);
            }
            if let (Some(en), Some(cl)) = (self.enumerator.take(), self.dev_client.take()) {
                let _ = en.UnregisterEndpointNotificationCallback(&cl);
            }
        }
    }
}
