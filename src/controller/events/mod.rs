//! Background events (`AppEvent`, sent by the services over the channel) handled on the main thread.
//!
//! `handle_app_event` sorts each event into its domain's file; the match is exhaustive, so a new
//! `AppEvent` variant has to be given a home here before it compiles.

mod ai;
mod input;
mod launcher;
mod media;
mod notify;
mod system;

use super::*;

impl AppController {
    pub(crate) fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_app_event(ev);
        }
    }

    fn handle_app_event(&mut self, ev: AppEvent) {
        use AppEvent as E;
        match ev {
            E::Ipc { .. }
            | E::HotkeyPressed { .. }
            | E::BounceHotkey { .. }
            | E::WinKeyAction { .. }
            | E::ClipboardUpdated { .. }
            | E::OutsideMouseDown { .. }
            | E::WindowTopologyChanged { .. } => self.on_input_event(ev),
            E::ConfigChanged { .. }
            | E::PowerBroadcast { .. }
            | E::DisplayChanged { .. }
            | E::AudioRehook { .. }
            | E::VolumeChanged { .. }
            | E::MicMuteChanged { .. }
            | E::BrightnessChanged { .. }
            | E::NetworkChanged { .. }
            | E::BluetoothChanged { .. }
            | E::CpuTempRead { .. }
            | E::UpdaterStateChanged { .. }
            | E::UpdaterAutoFound { .. }
            | E::UpdaterRestart { .. }
            | E::WeatherLoaded { .. }
            | E::PrivacyChanged { .. } => self.on_system_event(ev),
            E::AppNotification { .. }
            | E::NotifyStatus { .. } => self.on_notify_event(ev),
            E::MediaUpdated { .. }
            | E::MediaSessionsCount { .. }
            | E::LyricsLoaded { .. } => self.on_media_event(ev),
            E::AiStatusUpdated { .. }
            | E::AiThinking { .. }
            | E::AiStreamDelta { .. }
            | E::AiDone { .. }
            | E::AiModelsLoaded { .. }
            | E::AiUsageLoaded { .. }
            | E::SudokuGenerated { .. } => self.on_ai_event(ev),
            E::AppsIndexed { .. }
            | E::FilesIndexed { .. }
            | E::AppIconsBatch { .. }
            | E::WallpaperApplied { .. }
            | E::LocalWallThumb { .. }
            | E::OnlineWallsLoaded { .. }
            | E::OnlineWallThumb { .. }
            | E::OnlineWallDownloadProgress { .. }
            | E::OnlineWallDownloaded { .. } => self.on_launcher_event(ev),
        }
    }
}
