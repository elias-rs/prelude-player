//! Muda o equalizador com a música tocando, sem engasgar.
//!
//! `libvlc_media_player_set_equalizer` refaz toda a corrente de filtros a cada
//! chamada, e isso se ouve como um tranco. O filtro da libVLC, porém, escuta as
//! próprias variáveis: trocar só os números não refaz nada. Aqui falamos direto
//! com elas, pelas funções públicas que os módulos do VLC usam.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CString};

type Ptr = *mut c_void;

const STRING: c_int = 0x40;
const FLOAT: c_int = 0x50;
const BANDS: &std::ffi::CStr = c"equalizer-bands";
const PREAMP: &std::ffi::CStr = c"equalizer-preamp";

/// `vlc_list_t` da libVLC 3.
#[repr(C)]
struct List {
    kind: c_int,
    count: c_int,
    values: *const u64,
}

pub struct LiveEq {
    kind: unsafe extern "C" fn(Ptr, *const c_char) -> c_int,
    set: unsafe extern "C" fn(Ptr, *const c_char, c_int, u64) -> c_int,
    children: unsafe extern "C" fn(Ptr) -> *mut List,
    release: unsafe extern "C" fn(*mut List),
    // Último campo: os ponteiros acima só valem com a biblioteca carregada.
    _core: Library,
}

impl LiveEq {
    /// # Safety
    /// `core` precisa ser a libvlccore 3 (no Android, a libvlc 3, que a contém).
    pub unsafe fn new(core: Library) -> Option<Self> {
        // SAFETY: assinaturas de `vlc_variables.h` e `vlc_objects.h` da versão 3. A união
        // `vlc_value_t` tem 8 bytes e viaja como um inteiro.
        unsafe {
            Some(Self {
                kind: *core.get(b"var_Type\0").ok()?,
                set: *core.get(b"var_SetChecked\0").ok()?,
                children: *core.get(b"vlc_list_children\0").ok()?,
                release: *core.get(b"vlc_list_release\0").ok()?,
                _core: core,
            })
        }
    }

    /// Entrega os valores ao filtro. `false` = não há filtro ouvindo agora; mesmo
    /// assim a próxima música já nasce com eles.
    ///
    /// # Safety
    /// `player` precisa ser um `libvlc_media_player_t` vivo, já com um equalizador definido.
    pub unsafe fn apply(&self, player: *mut c_void, preamp: f32, bands: &[f32]) -> bool {
        let text: Vec<String> = bands.iter().map(|b| format!("{b:.3}")).collect();
        let Ok(text) = CString::new(text.join(" ")) else { return false };
        let give = |object: Ptr| {
            // SAFETY: objeto vivo; só mexe em variáveis que existem e têm o tipo certo, e o
            // VLC copia o texto.
            unsafe {
                let has = |name: &std::ffi::CStr, kind| (self.kind)(object, name.as_ptr()) & 0xf0 == kind;
                if !has(BANDS, STRING) || !has(PREAMP, FLOAT) {
                    return false;
                }
                (self.set)(object, PREAMP.as_ptr(), FLOAT, u64::from(preamp.to_bits()));
                (self.set)(object, BANDS.as_ptr(), STRING, text.as_ptr() as usize as u64);
            }
            true
        };
        give(player);
        // A saída de áudio é filha do player.
        // SAFETY: a lista segura uma referência a cada filho até ser devolvida.
        unsafe {
            let list = (self.children)(player);
            let Some(found) = list.as_ref() else { return false };
            let mut heard = false;
            for i in 0..usize::try_from(found.count).unwrap_or(0) {
                heard |= give(*found.values.add(i) as usize as Ptr);
            }
            (self.release)(list);
            heard
        }
    }
}

/// Caminho suave entre dois ajustes.
#[derive(Clone, Debug, PartialEq)]
pub struct Glide {
    now: Vec<f32>,
    from: Vec<f32>,
    to: Vec<f32>,
    step: u32,
    steps: u32,
}

/// De quanto em quanto tempo os valores mudam.
pub const STEP_MS: u64 = 15;
/// A libVLC lê os valores uma vez por bloco de som, de até 90 ms. Quanto maior a mudança,
/// mais ela demora: assim cada bloco muda pouco e não se ouve degrau.
const STEPS_PER_DB: f32 = 8.0;

impl Glide {
    /// O primeiro valor é o volume geral; os outros, as faixas.
    pub fn at(values: Vec<f32>) -> Self {
        Self { from: values.clone(), to: values.clone(), now: values, step: 1, steps: 1 }
    }
    pub fn go(&mut self, to: Vec<f32>) {
        if to != self.to {
            let far = self.now.iter().zip(&to).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            self.steps = ((far * STEPS_PER_DB) as u32).clamp(6, 100);
            (self.from, self.to, self.step) = (self.now.clone(), to, 0);
        }
    }
    pub fn moving(&self) -> bool {
        self.step < self.steps
    }
    pub fn advance(&mut self) -> &[f32] {
        self.step = (self.step + 1).min(self.steps);
        let k = self.step as f32 / self.steps as f32;
        for (now, (from, to)) in self.now.iter_mut().zip(self.from.iter().zip(&self.to)) {
            *now = from * (1.0 - k) + to * k;
        }
        &self.now
    }
    pub fn now(&self) -> &[f32] {
        &self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glides_without_jumps_even_when_interrupted() {
        let mut g = Glide::at(vec![12.0, 0.0]);
        assert!(!g.moving());
        g.go(vec![0.0, 12.0]);
        let mut last = 12.0;
        for turn in 0..120 {
            if turn == 7 {
                g.go(vec![12.0, -12.0]); // trocou de ideia no meio
            }
            let v = g.advance()[0];
            assert!((v - last).abs() < 0.3, "salto de {last} para {v}");
            last = v;
        }
        assert!(!g.moving());
        assert_eq!(g.now(), [12.0, -12.0]);
    }
}
