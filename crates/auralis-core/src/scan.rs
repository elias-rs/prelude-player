//! Varre as pastas do usuário, lê as tags e prepara as capas.

use crate::model::{hash_bytes, track_id, Accent, Rgb, Track};
use crate::palette;
pub use crate::lyrics::find_lyrics;
use image::imageops::FilterType;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

/// Extensões de áudio que a libVLC reproduz.
const AUDIO: &[&str] = &[
    "mp3", "flac", "m4a", "m4b", "aac", "alac", "ogg", "oga", "opus", "wav", "wma", "aiff", "aif", "ape",
    "wv", "mka", "mpc", "tta", "ac3", "dts", "amr", "au", "caf", "dsf", "dff", "spx", "mp2", "mid", "midi",
    "mod", "xm", "it", "s3m", "voc", "ra",
];

pub const COVER_SIZE: u32 = 640;
pub const THUMB_SIZE: u32 = 112;

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO.contains(&e.to_ascii_lowercase().as_str()))
}

/// O que se tira de uma capa: as duas cores da interface e os 4 tons das ondas.
pub type Look = (Accent, [Rgb; 4]);

fn look(pixels: &[u8]) -> Look {
    let accent = palette::extract(pixels, 3).unwrap_or(palette::BRAND);
    (accent, palette::tones(pixels, 3).unwrap_or_else(|| palette::tones_from(accent)))
}

/// Onde ficam as versões prontas de cada capa.
#[derive(Clone, Debug)]
pub struct CoverCache {
    dir: PathBuf,
    /// Fotos de playlists. Ficam com os dados, não no cache: não há de onde refazer.
    photos: PathBuf,
}

const PHOTO: &str = "foto-";
const PHOTO_SIZE: u32 = 800;

impl CoverCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { photos: dir.clone(), dir }
    }
    pub fn with_photos(self, photos: PathBuf) -> Self {
        Self { photos, ..self }
    }
    fn home(&self, key: &str) -> &Path {
        if key.starts_with(PHOTO) { &self.photos } else { &self.dir }
    }
    /// Copia uma foto (ou uma capa baixada) para a pasta do app, reduzida. Devolve a chave dela.
    pub fn add_photo(&self, bytes: &[u8]) -> Option<String> {
        let key = format!("{PHOTO}{:016x}", hash_bytes(bytes));
        self.store_at(&key, bytes, PHOTO_SIZE).map(|_| key)
    }
    pub fn full(&self, key: &str) -> PathBuf {
        self.home(key).join(format!("{key}.jpg"))
    }
    pub fn thumb(&self, key: &str) -> PathBuf {
        self.home(key).join(format!("{key}-p.jpg"))
    }
    /// Capa minúscula já desfocada: esticada, vira o fundo colorido sem que a
    /// placa de vídeo precise calcular desfoque a cada quadro.
    pub fn ambient(&self, key: &str) -> PathBuf {
        self.home(key).join(format!("{key}-f.png"))
    }

    fn store(&self, key: &str, bytes: &[u8]) -> Option<Look> {
        self.store_at(key, bytes, COVER_SIZE)
    }

    fn store_at(&self, key: &str, bytes: &[u8], size: u32) -> Option<Look> {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
        // Capa malformada não pode esgotar a memória.
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(12_000);
        limits.max_image_height = Some(12_000);
        limits.max_alloc = Some(512 * 1024 * 1024);
        reader.limits(limits);
        let img = reader.decode().ok()?;

        let side = img.width().min(img.height());
        let square = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side);
        let full = square.resize_exact(side.min(size), side.min(size), FilterType::Triangle).to_rgb8();
        let thumb = image::imageops::resize(&full, THUMB_SIZE, THUMB_SIZE, FilterType::Triangle);
        let small = image::imageops::resize(&thumb, 48, 48, FilterType::Triangle);
        let look = look(small.as_raw());

        fs::create_dir_all(self.home(key)).ok()?;
        full.save(self.full(key)).ok()?;
        thumb.save(self.thumb(key)).ok()?;
        image::imageops::blur(&small, 7.0).save(self.ambient(key)).ok()?;
        Some(look)
    }

    /// Tons de uma capa já guardada.
    fn tones(&self, key: &str) -> Option<[Rgb; 4]> {
        Some(self.look(key)?.1)
    }

    /// Cores e tons de uma capa já guardada, lidos da miniatura.
    pub fn look(&self, key: &str) -> Option<Look> {
        let thumb = image::open(self.thumb(key)).ok()?.to_rgb8();
        Some(look(image::imageops::resize(&thumb, 48, 48, FilterType::Triangle).as_raw()))
    }
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub cancel: AtomicBool,
}

/// Lê as pastas em paralelo. `known` são as faixas da varredura anterior:
/// arquivos com mesmo tamanho e data são reaproveitados sem abrir.
///
/// Devolve `None` se for cancelada.
pub fn scan(roots: &[PathBuf], known: &[Track], covers: &CoverCache, progress: &Progress) -> Option<Vec<Track>> {
    let mut files = Vec::new();
    for root in roots {
        for entry in walkdir::WalkDir::new(root).into_iter().filter_map(Result::ok) {
            if progress.cancel.load(Ordering::Relaxed) {
                return None;
            }
            if entry.file_type().is_file() && is_audio(entry.path()) {
                files.push(entry.into_path());
            }
        }
    }
    // Pastas podem estar uma dentro da outra.
    files.sort_unstable();
    files.dedup();
    progress.total.store(files.len(), Ordering::Relaxed);

    // HD externo desligado: as músicas dele continuam na biblioteca e na fila.
    let missing: Vec<&PathBuf> = roots.iter().filter(|r| !r.exists()).collect();
    let kept: Vec<Track> =
        known.iter().filter(|t| missing.iter().any(|r| Path::new(&t.uri).starts_with(r))).cloned().collect();

    let known: HashMap<&str, &Track> = known.iter().map(|t| (t.uri.as_str(), t)).collect();
    let looks = Mutex::new(HashMap::new());
    let next = AtomicUsize::new(0);
    let out = Mutex::new(kept);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 8));

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                let mut local = Vec::new();
                while !progress.cancel.load(Ordering::Relaxed) {
                    let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                    local.push(read_track(path, &known, covers, &looks));
                    progress.done.fetch_add(1, Ordering::Relaxed);
                }
                lock(&out).append(&mut local);
            });
        }
    });
    if progress.cancel.load(Ordering::Relaxed) {
        return None;
    }
    Some(out.into_inner().unwrap_or_else(|e| e.into_inner()))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn stamp(path: &Path) -> (u64, u64) {
    fs::metadata(path)
        .map(|m| {
            let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            (m.len(), time.map_or(0, |d| d.as_secs()))
        })
        .unwrap_or_default()
}

fn read_track(
    path: &Path,
    known: &HashMap<&str, &Track>,
    covers: &CoverCache,
    looks: &Mutex<HashMap<String, Option<Look>>>,
) -> Track {
    let uri = path.to_string_lossy().into_owned();
    let stamp = stamp(path);
    if let Some(old) = known.get(uri.as_str()) {
        let cover_ok = old.cover.as_ref().is_none_or(|k| covers.thumb(k).exists());
        if old.stamp == stamp && cover_ok {
            let mut track = (*old).clone();
            if track.cover.is_none() {
                track.accent = palette::BRAND; // versões antigas sorteavam outra cor
            }
            if let (Some(key), None) = (&track.cover, track.tones) {
                let ready = lock(looks).get(key).copied().flatten();
                track.tones = ready.map(|l| l.1).or_else(|| covers.tones(key));
                if let Some(tones) = track.tones {
                    lock(looks).insert(key.clone(), Some((track.accent, tones)));
                }
            }
            if track.year.is_none() || track.disc.is_none() {
                let (year, disc) = read_year_and_disc(path);
                (track.year, track.disc) = (Some(year), Some(disc));
            }
            return track;
        }
    }

    let id = track_id(&uri);
    let name = |p: Option<&Path>| {
        p.and_then(|p| p.file_name()).map_or_else(|| "—".to_owned(), |n| n.to_string_lossy().into_owned())
    };
    let mut track = Track {
        id,
        title: path.file_stem().map_or_else(|| uri.clone(), |s| s.to_string_lossy().into_owned()),
        artist: "Artista desconhecido".into(),
        album: name(path.parent()),
        folder: name(path.parent()),
        duration_ms: 0,
        track_no: 0,
        disc: Some(0),
        stamp,
        cover: None,
        accent: palette::BRAND,
        tones: None,
        year: Some(0),
        uri,
    };

    // Um arquivo estragado não pode derrubar a varredura: fica com o nome do arquivo.
    let mut picture = None;
    if let Ok(file) = lofty::read_from_path(path) {
        track.duration_ms = file.properties().duration().as_millis() as u64;
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            let set = |field: &mut String, value: Option<std::borrow::Cow<'_, str>>| {
                if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                    *field = v.to_owned();
                }
            };
            set(&mut track.title, tag.title());
            set(&mut track.artist, tag.artist());
            set(&mut track.album, tag.album());
            track.track_no = tag.track().unwrap_or(0);
            track.disc = Some(tag.disk().unwrap_or(0));
            track.year = Some(tag.date().map_or(0, |d| u32::from(d.year)));
            picture = tag.pictures().first().map(|p| p.data().to_vec());
        }
    }
    let picture = picture.or_else(|| folder_cover(path));

    if let Some(bytes) = picture {
        let key = format!("{:016x}", hash_bytes(&bytes));
        // Um álbum inteiro costuma ter a mesma capa: processa só uma vez.
        let ready = lock(looks).get(&key).copied();
        let look = ready.unwrap_or_else(|| {
            let look = covers.store(&key, &bytes);
            lock(looks).insert(key.clone(), look);
            look
        });
        if let Some((accent, tones)) = look {
            track.accent = accent;
            track.tones = Some(tones);
            track.cover = Some(key);
        }
    }
    track
}

/// Só o ano e o disco, sem carregar a capa: para bibliotecas salvas antes de eles existirem.
fn read_year_and_disc(path: &Path) -> (u32, u32) {
    let options = lofty::config::ParseOptions::new().read_properties(false).read_cover_art(false);
    let file = lofty::probe::Probe::open(path).and_then(|p| p.options(options).guess_file_type()?.read());
    let Ok(file) = file else { return (0, 0) };
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else { return (0, 0) };
    (tag.date().map_or(0, |d| u32::from(d.year)), tag.disk().unwrap_or(0))
}

fn folder_cover(path: &Path) -> Option<Vec<u8>> {
    let dir = path.parent()?;
    ["cover", "folder", "front", "Cover", "Folder"]
        .iter()
        .flat_map(|n| ["jpg", "jpeg", "png"].map(|e| dir.join(format!("{n}.{e}"))))
        .find(|p| p.is_file())
        .and_then(|p| fs::read(p).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WAV mudo mínimo, para não depender de arquivos de fora.
    fn wav(path: &Path, seconds: u32) {
        let data = vec![0u8; (8000 * seconds) as usize];
        let mut f = b"RIFF".to_vec();
        f.extend((36 + data.len() as u32).to_le_bytes());
        f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        f.extend(8000u32.to_le_bytes());
        f.extend(8000u32.to_le_bytes());
        f.extend(b"\x01\0\x08\0data");
        f.extend((data.len() as u32).to_le_bytes());
        f.extend(data);
        fs::write(path, f).unwrap();
    }

    #[test]
    fn scans_folder_with_cover_lyrics_and_broken_file() {
        let root = std::env::temp_dir().join(format!("auralis-scan-{}", std::process::id()));
        let album = root.join("Maré Alta");
        fs::create_dir_all(&album).unwrap();
        wav(&album.join("Canção.wav"), 2);
        fs::write(album.join("Canção.lrc"), "[00:01.00]Oi").unwrap();
        fs::write(album.join("quebrada.mp3"), b"isto nao e mp3").unwrap();
        fs::write(album.join("notas.txt"), b"x").unwrap();
        image::RgbImage::from_pixel(300, 200, image::Rgb([230, 90, 40])).save(album.join("cover.png")).unwrap();

        let covers = CoverCache::new(root.join("cache"));
        let progress = Progress::default();
        // a mesma pasta duas vezes não duplica faixas
        let mut tracks = scan(&[root.clone(), album.clone()], &[], &covers, &progress).unwrap();
        tracks.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(tracks.len(), 2);
        assert_eq!((tracks[0].title.as_str(), tracks[0].duration_ms), ("Canção", 2000));
        assert_eq!(tracks[1].title, "quebrada");
        assert_eq!(tracks[0].folder, "Maré Alta");
        let key = tracks[0].cover.clone().unwrap();
        assert!(covers.full(&key).exists() && covers.thumb(&key).exists() && covers.ambient(&key).exists());
        assert!(find_lyrics(Path::new(&tracks[0].uri)).synced);
        // foto de playlist: vai para a pasta dos dados, não para o cache
        let with = covers.clone().with_photos(root.join("fotos"));
        let photo = with.add_photo(&fs::read(album.join("cover.png")).unwrap()).unwrap();
        assert!(with.full(&photo).starts_with(root.join("fotos")) && with.thumb(&photo).exists());
        assert!(with.add_photo(b"nao e foto").is_none());

        // segunda varredura reaproveita tudo
        let mut again = scan(std::slice::from_ref(&root), &tracks, &covers, &Progress::default()).unwrap();
        again.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(again, tracks);

        // biblioteca salva antes dos tons: abre, e ganha os tons pela miniatura
        let old = serde_json::to_string(&Track { tones: None, ..tracks[0].clone() }).unwrap().replace(",\"tones\":null", "");
        assert!(!old.contains("tones"));
        let old: Track = serde_json::from_str(&old).unwrap();
        assert_eq!(old.tones(), palette::tones_from(old.accent));
        let renewed = scan(std::slice::from_ref(&root), &[old], &covers, &Progress::default()).unwrap();
        assert!(renewed.iter().find(|t| t.title == "Canção").unwrap().tones.is_some());

        // pasta fora do ar (HD desligado) não apaga as músicas da biblioteca
        let away = root.join("fora");
        fs::rename(&album, &away).unwrap();
        let mut offline = scan(std::slice::from_ref(&album), &tracks, &covers, &Progress::default()).unwrap();
        offline.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(offline, tracks);
        // já um arquivo apagado de uma pasta que existe sai da lista
        fs::create_dir_all(&album).unwrap();
        assert!(scan(std::slice::from_ref(&album), &tracks, &covers, &Progress::default()).unwrap().is_empty());

        let cancelled = Progress::default();
        cancelled.cancel.store(true, Ordering::Relaxed);
        assert!(scan(std::slice::from_ref(&root), &[], &covers, &cancelled).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
