//! Teclas de mídia, tela de bloqueio e painel de som do sistema
//! (SMTC no Windows, MPRIS no Linux).

use auralis_core::Track;
use slint::ComponentHandle;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::path::Path;
use std::time::Duration;

pub struct MediaKeys(Option<MediaControls>);

impl MediaKeys {
    pub fn none() -> Self {
        Self(None)
    }

    /// Se o sistema não oferecer o recurso, o player funciona sem ele.
    pub fn new(window: &crate::ui::AppWindow, on_event: impl Fn(MediaControlEvent) + Send + 'static) -> Self {
        let hwnd = native_window(window);
        if cfg!(windows) && hwnd.is_none() {
            return Self(None);
        }
        #[cfg(target_os = "linux")]
        if !crate::session_bus::available() {
            return Self(None);
        }
        // Cada janela tem um nome próprio: dois nomes iguais no D-Bus dão erro.
        let dbus_name = format!("prelude_player.instance{}", std::process::id());
        let config = PlatformConfig { dbus_name: &dbus_name, display_name: "Prelude Player", hwnd };
        let controls = MediaControls::new(config).ok().and_then(|mut c| c.attach(on_event).ok().map(|()| c));
        Self(controls)
    }

    pub fn available(&self) -> bool {
        self.0.is_some()
    }

    pub fn track(&mut self, track: &Track, cover: Option<&Path>) {
        let Some(controls) = &mut self.0 else { return };
        let cover = cover.map(|p| format!("file://{}", p.display()));
        let _ = controls.set_metadata(MediaMetadata {
            title: Some(&track.title),
            artist: Some(&track.artist),
            album: Some(&track.album),
            cover_url: cover.as_deref(),
            duration: Some(Duration::from_millis(track.duration_ms)),
        });
    }

    pub fn state(&mut self, playing: bool, position_ms: u64) {
        let Some(controls) = &mut self.0 else { return };
        let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
        let _ = controls.set_playback(if playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        });
    }
}

#[cfg(windows)]
pub fn native_window(window: &crate::ui::AppWindow) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window().window_handle();
    let raw = handle.window_handle().ok()?.as_raw();
    match raw {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn native_window(window: &crate::ui::AppWindow) -> Option<*mut std::ffi::c_void> {
    let _ = window.window();
    None
}
