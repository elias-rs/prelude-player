//! Ajustes prontos do equalizador, iguais no PC e no Android.

use crate::model::EQ_BANDS;

pub struct Preset {
    pub name: &'static str,
    /// Na libVLC, 12 dB é o volume original; quem reforça faixas baixa um pouco
    /// para o som não distorcer.
    pub preamp: f32,
    pub bands: [f32; EQ_BANDS],
}

/// Os do desenho do Prelude, na ordem em que aparecem.
pub const READY: [Preset; 5] = [
    Preset { name: "Plano", preamp: 12.0, bands: [0.0; EQ_BANDS] },
    Preset { name: "Grave", preamp: 7.0, bands: [7.0, 6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0] },
    Preset { name: "Voz", preamp: 9.0, bands: [-3.0, -2.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0] },
    Preset { name: "Rock", preamp: 8.0, bands: [5.0, 4.0, 2.0, 0.0, -1.0, 0.0, 2.0, 3.0, 4.0, 4.0] },
    Preset { name: "Acústico", preamp: 9.0, bands: [3.0, 3.0, 2.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 1.0] },
];

/// Nome em português de um ajuste que vem na libVLC.
/// `None` para os que já existem em [`READY`].
pub fn translate(name: &str) -> Option<&str> {
    Some(match name.trim() {
        "Flat" | "Rock" => return None,
        "Classical" => "Clássica",
        "Club" => "Clube",
        "Dance" => "Dança",
        "Full bass" => "Grave cheio",
        "Full bass and treble" => "Grave e agudo cheios",
        "Full treble" => "Agudo cheio",
        "Headphones" => "Fones de ouvido",
        "Large Hall" => "Salão grande",
        "Live" => "Ao vivo",
        "Party" => "Festa",
        "Soft" => "Suave",
        "Soft rock" => "Rock suave",
        "Techno" => "Tecno",
        other => other, // Pop, Reggae, Ska: iguais em português
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_do_not_repeat() {
        for vlc in ["Flat", "Rock", "Classical", "Full bass", "Pop"] {
            if let Some(name) = translate(vlc) {
                assert!(READY.iter().all(|p| p.name != name));
            }
        }
        assert_eq!(translate("Large Hall"), Some("Salão grande"));
        assert!(READY.iter().all(|p| p.bands.iter().all(|b| b.abs() <= 12.0)));
    }
}
