use serde::{Deserialize, Serialize};

pub type TrackId = u64;

/// Cor RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// As duas cores que "vestem" a interface enquanto a faixa toca.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accent {
    pub main: Rgb,
    pub second: Rgb,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    /// Caminho no PC; `content://…` no Android.
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Nome da pasta em que o arquivo está.
    pub folder: String,
    pub duration_ms: u64,
    /// Número da faixa. O Android junta o disco: 2011 = disco 2, faixa 11.
    pub track_no: u32,
    /// Disco; 0 = o arquivo não diz. Vazio em bibliotecas salvas antes de ele existir.
    #[serde(default)]
    pub disc: Option<u32>,
    /// Tamanho e data do arquivo: evita reler tags de quem não mudou.
    #[serde(default)]
    pub stamp: (u64, u64),
    /// Chave da capa no cache (faixas do mesmo álbum compartilham a mesma).
    pub cover: Option<String>,
    pub accent: Accent,
    /// Tons da capa para as ondas. Vazio em bibliotecas salvas antes de eles existirem.
    #[serde(default)]
    pub tones: Option<[Rgb; 4]>,
    /// Ano do disco; 0 = o arquivo não diz. Vazio em bibliotecas salvas antes de ele existir.
    #[serde(default)]
    pub year: Option<u32>,
}

impl Track {
    /// Os 4 tons das ondas; sem capa lida, saem das duas cores já conhecidas.
    pub fn tones(&self) -> [Rgb; 4] {
        self.tones.unwrap_or_else(|| crate::palette::tones_from(self.accent))
    }

    /// `(disco, faixa)` gravados no arquivo.
    pub fn tag_number(&self) -> Option<(u32, u32)> {
        let (disc, no) = match (self.disc.unwrap_or(0), self.track_no) {
            (0, no) if no > 1000 => (no / 1000, no % 1000),
            known => known,
        };
        (no > 0).then_some((disc.max(1), no))
    }

    /// `(disco, faixa)` do começo do nome do arquivo: "03 - Título.mp3".
    pub fn file_number(&self) -> Option<(u32, u32)> {
        let stem = std::path::Path::new(&self.uri).file_stem()?.to_string_lossy();
        let (disc, no) = crate::text::leading_number(&stem)?;
        // "7 Rings.mp3" com a faixa 3 gravada: o 7 é do título.
        if self.track_no > 0 && crate::text::fold(&stem) == crate::text::fold(&self.title) {
            return None;
        }
        Some((disc.max(1), no))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: u64,
    pub name: String,
    pub tracks: Vec<TrackId>,
    /// Capa escolhida pela pessoa. Vazio = mosaico automático, como nas playlists antigas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<PlaylistCover>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlaylistCover {
    /// A capa de uma das músicas.
    Track(TrackId),
    /// Uma foto copiada para a pasta do app.
    Photo(String),
}

/// Pasta ou outro agrupamento mostrado na biblioteca.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub tracks: Vec<TrackId>,
}

pub const EQ_BANDS: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equalizer {
    pub enabled: bool,
    pub preamp: f32,
    pub bands: [f32; EQ_BANDS],
    pub preset: String,
}

impl Default for Equalizer {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, bands: [0.0; EQ_BANDS], preset: String::new() }
    }
}

/// Identificador estável: o mesmo arquivo tem sempre o mesmo id (FNV-1a 64).
pub fn track_id(uri: &str) -> TrackId {
    hash_bytes(uri.as_bytes())
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// `3:48`, ou `1:02:09` a partir de uma hora.
pub fn format_time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_time() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(228_999), "3:48");
        assert_eq!(format_time(3_729_000), "1:02:09");
    }

    #[test]
    fn ids_are_stable() {
        assert_eq!(track_id("a"), track_id("a"));
        assert_ne!(track_id("a"), track_id("b"));
    }
}
