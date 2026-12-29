//! Equalizador que desliza de um ajuste para o outro, sem engasgar a música.
//!
//! O app Android usa a libVLC pela biblioteca Java dela, que só sabe trocar o
//! equalizador refazendo os filtros. As mudanças suaves passam por aqui, com o
//! mesmo código do PC.

use auralis_core::Equalizer;
use auralis_vlc::live_eq::{Glide, LiveEq, STEP_MS};
use auralis_vlc::sound;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(uniffi::Object)]
pub struct SmoothEq {
    live: Option<LiveEq>,
    glide: Mutex<Glide>,
}

impl SmoothEq {
    fn lock(&self) -> MutexGuard<'_, Glide> {
        self.glide.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// No Android a libvlc.so traz a libvlccore dentro, e o Java já a carregou.
#[cfg(target_os = "android")]
fn live() -> Option<LiveEq> {
    // SAFETY: a libVLC 3 que vem no app, já inicializada.
    unsafe { LiveEq::new(libloading::Library::new("libvlc.so").ok()?) }
}

#[cfg(not(target_os = "android"))]
fn live() -> Option<LiveEq> {
    None
}

#[uniffi::export]
impl SmoothEq {
    /// Criar depois da primeira `LibVLC` do Java.
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self { live: live(), glide: Mutex::new(Glide::at(sound(&Equalizer::default()))) }
    }

    /// Começa a deslizar até aqui. Desligado é o mesmo que plano.
    pub fn go(&self, enabled: bool, preamp: f32, bands: Vec<f32>) {
        let mut eq = Equalizer { enabled, preamp, ..Equalizer::default() };
        eq.bands.iter_mut().zip(bands).for_each(|(to, from)| *to = from);
        self.lock().go(sound(&eq));
    }

    /// Anda um passo; `false` quando chegou.
    pub fn step(&self) -> bool {
        let mut glide = self.lock();
        glide.advance();
        glide.moving()
    }

    /// Entrega os valores de agora à música que toca. `false` = nenhum filtro ouviu.
    ///
    /// `player` é o número que `MediaPlayer.getInstance()` devolve, com o player vivo.
    pub fn apply(&self, player: i64) -> bool {
        let (Some(live), true) = (&self.live, player != 0) else { return false };
        let now = self.lock().now().to_vec();
        // SAFETY: o Kotlin passa o player que ele mesmo mantém aberto durante a chamada.
        unsafe { live.apply(player as usize as *mut _, now[0], &now[1..]) }
    }

    /// Volume geral e faixas de agora.
    pub fn now(&self) -> Vec<f32> {
        self.lock().now().to_vec()
    }

    pub fn step_ms(&self) -> i64 {
        STEP_MS as i64
    }
}

impl Default for SmoothEq {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrives_and_ignores_a_missing_player() {
        let eq = SmoothEq::new();
        eq.go(true, 6.0, vec![4.0; 10]);
        while eq.step() {}
        assert_eq!((eq.now()[0], eq.now()[10]), (6.0, 4.0));
        eq.go(false, 6.0, vec![4.0; 10]);
        while eq.step() {}
        assert_eq!((eq.now()[0], eq.now()[1]), (12.0, 0.0));
        assert!(!eq.apply(0));
    }
}
