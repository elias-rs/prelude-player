//! Ponte entre o núcleo em Rust e o app Android em Jetpack Compose.
//!
//! O Kotlin cuida do que é do Android (MediaStore, libVLC, notificação, telas).
//! Biblioteca, fila, playlists, busca, letras, cores e ajustes ficam aqui, com
//! as mesmas regras do PC. Todo o `unsafe` da fronteira é gerado pelo UniFFI.

use auralis_core::library::Draft;
use auralis_core::model::PlaylistCover;
use auralis_core::online::{self, Wanted};
use auralis_core::sleep::{Sleep, Tick};
use auralis_core::{az, eq, fundo, lyrics, model, palette, store, text, wave, Equalizer, Library, Lyrics, Order, Queue, Repeat, UserData};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

mod smooth;

uniffi::setup_scaffolding!();

/// Música encontrada pelo MediaStore.
#[derive(uniffi::Record)]
pub struct Found {
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub folder: String,
    pub duration_ms: u64,
    pub track_no: u32,
    pub year: u32,
    pub cover: Option<String>,
}

/// Os ids são i64 porque o Compose e o Media3 não aceitam ULong como chave.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Song {
    pub id: i64,
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub cover: Option<String>,
    pub favorite: bool,
    /// Letra para a lateral A–Z, na ordem escolhida.
    pub letter: String,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum Kind {
    Album,
    Artist,
    Folder,
    Playlist,
}

/// Um álbum que a internet pode vestir; `covers` são as capas próprias a conferir.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BareAlbum {
    pub key: String,
    pub album: String,
    pub artist: String,
    pub covers: Vec<String>,
}

/// Álbum, artista, pasta ou playlist (`id` só existe em playlists).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Collection {
    pub kind: Kind,
    pub id: Option<i64>,
    pub name: String,
    pub songs: Vec<i64>,
    pub cover: Option<String>,
    /// Até 4 capas diferentes, para o mosaico; uma só se a pessoa escolheu.
    pub covers: Vec<String>,
    pub letter: String,
    pub artist: String,
    /// 0 = desconhecido
    pub year: i32,
    /// Caminho da pasta; no artista, "2 álbuns · 24 músicas".
    pub path: String,
    pub duration_ms: i64,
    /// Capa escolhida na edição da playlist.
    pub cover_song: Option<i64>,
    pub photo: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct QueueState {
    pub songs: Vec<i64>,
    pub position: i32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LyricLine {
    pub at_ms: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SongLyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum SortOrder {
    #[default]
    Title,
    Artist,
    Album,
}

impl From<SortOrder> for Order {
    fn from(order: SortOrder) -> Self {
        match order {
            SortOrder::Title => Order::Title,
            SortOrder::Artist => Order::Artist,
            SortOrder::Album => Order::Album,
        }
    }
}

/// Ajuste pronto do equalizador.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EqReady {
    pub name: String,
    pub preamp: f32,
    pub bands: Vec<f32>,
}

/// Cores 0xAARRGGBB.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Colors {
    pub main: u32,
    pub second: u32,
    /// Os 4 tons das ondas, da primeira à quarta.
    pub tones: Vec<u32>,
    /// Contorno da gota no tema claro e no escuro.
    pub rim_light: u32,
    pub rim_dark: u32,
    /// A cor da capa para textos e ícones, sempre legível.
    pub text_light: u32,
    pub text_dark: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct Prefs {
    /// 0 Original · 1 e 2 Vidro · 3 Expressivo · 4 Líquido
    pub look: i32,
    pub dark: bool,
    pub eq_enabled: bool,
    pub eq_preamp: f32,
    pub eq_bands: Vec<f32>,
    pub order: SortOrder,
    /// Claro ou escuro conforme o sistema; `dark` guarda a escolha manual.
    pub auto_theme: bool,
    /// Trilho do tablet aberto, com nomes.
    pub rail: bool,
    pub rate: f32,
    /// Buscar na internet a letra que falta. Só se a pessoa ligar.
    pub online_lyrics: bool,
    pub online_covers: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        let eq = Equalizer::default();
        Self { look: 2, dark: true, eq_enabled: eq.enabled, eq_preamp: eq.preamp, eq_bands: eq.bands.to_vec(), order: SortOrder::Title, auto_theme: false, rail: false, rate: 1.0, online_lyrics: false, online_covers: false }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Session {
    queue: Queue,
    position_ms: i64,
    prefs: Prefs,
}

struct State {
    library: Library,
    found: online::Found,
    session: Session,
}

#[derive(uniffi::Object)]
pub struct Auralis {
    dir: PathBuf,
    state: Mutex<State>,
}

// O bit a bit do u64 cabe inteiro no i64: a conversão não perde informação.
fn out(id: u64) -> i64 {
    id as i64
}

fn back(id: i64) -> u64 {
    id as u64
}

fn argb(c: model::Rgb) -> u32 {
    u32::from_be_bytes([0xFF, c.0, c.1, c.2])
}

fn colors(a: model::Accent, tones: [model::Rgb; 4]) -> Colors {
    Colors {
        main: argb(a.main),
        second: argb(a.second),
        tones: tones.map(argb).to_vec(),
        rim_light: argb(palette::rim(a.main, false)),
        rim_dark: argb(palette::rim(a.main, true)),
        text_light: argb(palette::legible(a.main, false)),
        text_dark: argb(palette::legible(a.main, true)),
    }
}

impl Auralis {
    /// Um panic em outra chamada não deve travar o app: segue com os dados atuais.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Solta a trava antes de gravar: o disco pode demorar, e a tela usa a mesma
    /// trava. O app faz as gravações uma por vez, então a ordem não se perde.
    fn save_user(&self, s: MutexGuard<'_, State>) {
        let user = s.library.user.clone();
        drop(s);
        // Sem espaço em disco, o app continua; a próxima mudança tenta de novo.
        let _ = store::save(&self.dir.join("biblioteca.json"), &user);
    }
}

/// A capa própria e, depois de `#`, a baixada, que só vale se a própria não existir:
/// quem sabe disso é o Android, na hora de abrir a imagem.
fn with_spare(own: Option<String>, spare: Option<&String>) -> Option<String> {
    match (own, spare) {
        (Some(own), Some(spare)) => Some(format!("{own}#{spare}")),
        (own, spare) => own.or_else(|| spare.cloned()),
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn verses(l: Lyrics) -> SongLyrics {
    SongLyrics { synced: l.synced, lines: l.lines.into_iter().map(|l| LyricLine { at_ms: l.at_ms as i64, text: l.text }).collect() }
}

impl State {
    fn song(&self, id: u64) -> Option<Song> {
        self.song_in(id, Order::Title)
    }

    fn song_in(&self, id: u64, order: Order) -> Option<Song> {
        let t = self.library.get(id)?;
        Some(Song {
            id: out(t.id),
            uri: t.uri.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            duration_ms: t.duration_ms as i64,
            cover: t.cover.clone(),
            favorite: self.library.is_favorite(id),
            letter: text::index_letter(order.text(t)).to_string(),
        })
    }

    fn songs(&self, ids: &[u64]) -> Vec<Song> {
        ids.iter().filter_map(|id| self.song(*id)).collect()
    }

    /// Na ordem escolhida em Biblioteca.
    fn ordered(&self, ids: Vec<u64>) -> Vec<Song> {
        let order = self.session.prefs.order.into();
        self.library.sorted(ids, order).into_iter().filter_map(|id| self.song_in(id, order)).collect()
    }

    /// Até 4 capas, uma por álbum: no Android cada música tem o próprio endereço de
    /// capa, e sem isso o mosaico repetiria a mesma imagem.
    fn covers(&self, ids: &[u64]) -> Vec<String> {
        let mut albums = Vec::new();
        let mut covers = Vec::new();
        for t in ids.iter().filter_map(|id| self.library.get(*id)) {
            let Some(cover) = t.cover.as_ref().filter(|_| !albums.contains(&&t.album)) else { continue };
            albums.push(&t.album);
            covers.push(cover.clone());
            if covers.len() == 4 {
                break;
            }
        }
        covers
    }

    fn collection(&self, kind: Kind, id: Option<u64>, name: &str, ids: &[u64]) -> Collection {
        let lib = &self.library;
        let chosen = id.and_then(|id| lib.playlist(id)?.cover.clone());
        let covers = chosen.as_ref().and(id).map_or_else(|| self.covers(ids), |id| lib.playlist_covers(id));
        Collection {
            kind,
            id: id.map(out),
            name: name.to_owned(),
            songs: ids.iter().copied().map(out).collect(),
            cover: covers.first().cloned(),
            covers,
            letter: text::index_letter(name).to_string(),
            artist: lib.artist_of(ids),
            year: lib.year_of(ids).unwrap_or(0) as i32,
            path: if kind == Kind::Artist { lib.artist_info(ids) } else { lib.folder_path(ids) },
            duration_ms: lib.duration_ms(ids) as i64,
            cover_song: match &chosen {
                Some(PlaylistCover::Track(t)) => Some(out(*t)),
                _ => None,
            },
            photo: match chosen {
                Some(PlaylistCover::Photo(p)) => Some(p),
                _ => None,
            },
        }
    }

    fn groups(&self, kind: Kind, groups: Vec<model::Group>) -> Vec<Collection> {
        groups.iter().map(|g| self.collection(kind, None, &g.name, &g.tracks)).collect()
    }
}

#[uniffi::export]
impl Auralis {
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Self {
        let dir = PathBuf::from(data_dir);
        let user: UserData = store::load(&dir.join("biblioteca.json"));
        let found = store::load(&dir.join("online.json"));
        let session: Session = store::load(&dir.join("sessao.json"));
        Self { dir, state: Mutex::new(State { library: Library::new(Vec::new(), user), found, session }) }
    }

    /// Troca o catálogo pelo que o MediaStore encontrou.
    pub fn set_library(&self, found: Vec<Found>) {
        let mut s = self.lock();
        let mut tracks: Vec<model::Track> = found
            .into_iter()
            .map(|f| {
                model::Track {
                    id: model::track_id(&f.uri),
                    uri: f.uri,
                    title: f.title,
                    artist: f.artist,
                    album: f.album,
                    folder: f.folder,
                    duration_ms: f.duration_ms,
                    track_no: f.track_no,
                    disc: None,
                    stamp: (0, 0),
                    cover: f.cover,
                    accent: palette::BRAND,
                    tones: None,
                    year: Some(f.year),
                }
            })
            .collect();
        for album in online::albums(&tracks) {
            let spare = s.found.cover(&album);
            for i in album.tracks {
                tracks[i].cover = with_spare(tracks[i].cover.take(), spare);
            }
        }
        let State { library, session, .. } = &mut *s;
        library.set_tracks(tracks);
        session.queue.retain(|id| library.get(id).is_some());
    }

    pub fn song(&self, id: i64) -> Option<Song> {
        self.lock().song(back(id))
    }

    pub fn songs(&self, ids: Vec<i64>) -> Vec<Song> {
        let ids: Vec<u64> = ids.into_iter().map(back).collect();
        self.lock().songs(&ids)
    }

    pub fn all_songs(&self) -> Vec<Song> {
        let s = self.lock();
        s.ordered(s.library.all_ids())
    }

    pub fn favorites(&self) -> Vec<Song> {
        let s = self.lock();
        s.ordered(s.library.favorites())
    }

    pub fn search(&self, query: String) -> Vec<Song> {
        let s = self.lock();
        s.songs(&s.library.search(&query))
    }

    pub fn albums(&self) -> Vec<Collection> {
        let s = self.lock();
        s.groups(Kind::Album, s.library.albums())
    }

    pub fn folders(&self) -> Vec<Collection> {
        let s = self.lock();
        s.groups(Kind::Folder, s.library.folders())
    }

    pub fn artists(&self) -> Vec<Collection> {
        let s = self.lock();
        s.groups(Kind::Artist, s.library.artists())
    }

    pub fn playlists(&self) -> Vec<Collection> {
        let s = self.lock();
        let lists = &s.library.user.playlists;
        lists.iter().map(|p| s.collection(Kind::Playlist, Some(p.id), &p.name, &s.library.playlist_tracks(p.id))).collect()
    }

    pub fn toggle_favorite(&self, id: i64) -> bool {
        let mut s = self.lock();
        let on = s.library.toggle_favorite(back(id));
        self.save_user(s);
        on
    }

    pub fn create_playlist(&self, name: String) -> Option<i64> {
        let mut s = self.lock();
        let id = s.library.create_playlist(&name)?;
        self.save_user(s);
        Some(out(id))
    }

    /// Grava a edição de uma playlist; sem `id`, cria outra.
    pub fn save_playlist(&self, id: Option<i64>, name: String, songs: Vec<i64>, cover_song: Option<i64>, photo: Option<String>) -> i64 {
        let cover = photo.map(PlaylistCover::Photo).or(cover_song.map(|s| PlaylistCover::Track(back(s))));
        let mut s = self.lock();
        let draft = Draft { name, tracks: songs.into_iter().map(back).collect(), cover };
        let id = s.library.save_playlist(id.map(back), draft);
        self.save_user(s);
        out(id)
    }

    /// Desfaz a última mudança nas playlists.
    pub fn undo_playlists(&self) -> bool {
        let mut s = self.lock();
        let done = s.library.undo_playlists();
        if done {
            self.save_user(s);
        }
        done
    }

    pub fn delete_playlist(&self, id: i64) {
        let mut s = self.lock();
        s.library.delete_playlist(back(id));
        self.save_user(s);
    }

    /// Devolve `true` se a música entrou e `false` se saiu.
    pub fn toggle_in_playlist(&self, playlist: i64, song: i64) -> bool {
        let mut s = self.lock();
        let on = s.library.toggle_in_playlist(back(playlist), back(song));
        self.save_user(s);
        on
    }

    /// Quantas entraram; as que já estavam não se repetem.
    pub fn add_to_playlist(&self, playlist: i64, songs: Vec<i64>) -> i32 {
        let songs: Vec<u64> = songs.into_iter().map(back).collect();
        let mut s = self.lock();
        let new = s.library.add_to_playlist(back(playlist), &songs);
        self.save_user(s);
        new as i32
    }

    pub fn searches(&self) -> Vec<String> {
        self.lock().library.user.searches.clone()
    }

    pub fn remember_search(&self, query: String) {
        let mut s = self.lock();
        s.library.remember_search(&query);
        self.save_user(s);
    }

    /// `None` apaga todas.
    pub fn forget_search(&self, query: Option<String>) {
        let mut s = self.lock();
        match query {
            Some(q) => s.library.user.searches.retain(|x| *x != q),
            None => s.library.user.searches.clear(),
        }
        self.save_user(s);
    }

    pub fn queue(&self) -> QueueState {
        let s = self.lock();
        let q = &s.session.queue;
        QueueState {
            songs: q.items().iter().copied().map(out).collect(),
            position: q.position() as i32,
            shuffle: q.shuffle(),
            repeat: match q.repeat {
                Repeat::Off => RepeatMode::Off,
                Repeat::All => RepeatMode::All,
                Repeat::One => RepeatMode::One,
            },
        }
    }

    pub fn current(&self) -> Option<Song> {
        let s = self.lock();
        s.song(s.session.queue.current()?)
    }

    pub fn play(&self, songs: Vec<i64>, start: i32) -> Option<Song> {
        let mut s = self.lock();
        let ids = songs.into_iter().map(back).collect();
        let id = s.session.queue.replace(ids, start.max(0) as usize)?;
        s.song(id)
    }

    pub fn jump(&self, index: i32) -> Option<Song> {
        let mut s = self.lock();
        let id = s.session.queue.jump(usize::try_from(index).unwrap_or(usize::MAX))?;
        s.song(id)
    }

    pub fn next(&self) -> Option<Song> {
        let mut s = self.lock();
        let id = s.session.queue.next()?;
        s.song(id)
    }

    pub fn prev(&self) -> Option<Song> {
        let mut s = self.lock();
        let id = s.session.queue.prev()?;
        s.song(id)
    }

    /// A música acabou: respeita "repetir 1" e "não repetir".
    pub fn finished(&self) -> Option<Song> {
        let mut s = self.lock();
        let id = s.session.queue.finished()?;
        s.song(id)
    }

    pub fn play_next(&self, id: i64) {
        self.lock().session.queue.play_next(back(id));
    }

    pub fn remove_from_queue(&self, index: i32) -> bool {
        usize::try_from(index).is_ok_and(|i| self.lock().session.queue.remove(i))
    }

    /// Desfaz a última remoção da fila.
    pub fn undo_remove(&self) -> bool {
        self.lock().session.queue.undo_remove()
    }

    pub fn toggle_shuffle(&self, seed: i64) {
        let q = &mut self.lock().session.queue;
        let on = !q.shuffle();
        q.set_shuffle(on, back(seed));
    }

    pub fn cycle_repeat(&self) {
        let q = &mut self.lock().session.queue;
        q.repeat = q.repeat.cycle();
    }

    pub fn prefs(&self) -> Prefs {
        self.lock().session.prefs.clone()
    }

    pub fn set_prefs(&self, mut prefs: Prefs) {
        prefs.eq_bands.resize(model::EQ_BANDS, 0.0);
        prefs.rate = prefs.rate.clamp(0.5, 2.0);
        self.lock().session.prefs = prefs;
    }

    pub fn saved_position(&self) -> i64 {
        self.lock().session.position_ms
    }

    /// Grava fila, posição e ajustes. Chamado ao pausar e ao sair da tela.
    pub fn save_session(&self, position_ms: i64) {
        let mut s = self.lock();
        s.session.position_ms = position_ms.max(0);
        let session = s.session.clone();
        drop(s);
        let _ = store::save(&self.dir.join("sessao.json"), &session);
    }
}

/// Recursos Online. Os endereços e a escolha das respostas ficam aqui; quem acessa
/// a internet é o Kotlin.
#[uniffi::export]
impl Auralis {
    /// Álbuns com nome e artista conhecidos, ainda sem capa baixada. Com `fresh`,
    /// pula os que já foram procurados há pouco.
    pub fn bare_albums(&self, fresh: bool) -> Vec<BareAlbum> {
        let s = self.lock();
        let tracks = s.library.tracks();
        let one = |a: online::Album| {
            let skip = s.found.cover(&a).is_some() || fresh && s.found.is_missing(&a.wanted.key, now());
            let covers = a.tracks.iter().filter_map(|i| tracks[*i].cover.clone()).collect();
            let Wanted { key, album, artist } = a.wanted;
            (!skip).then_some(BareAlbum { key, album, artist, covers })
        };
        online::albums(tracks).into_iter().filter_map(one).collect()
    }

    /// `None` = não existe na internet.
    pub fn cover_answer(&self, key: String, file: Option<String>) {
        let mut s = self.lock();
        match file {
            Some(file) => {
                s.found.covers.insert(key, file);
            }
            None => s.found.mark_missing(key, now()),
        }
        self.save_found(s);
    }

    /// A letra baixada antes, se houver.
    pub fn saved_lyrics(&self, id: i64) -> Option<SongLyrics> {
        let text = std::fs::read_to_string(self.lyrics_file(id)).ok()?;
        Some(verses(Lyrics::parse(&text))).filter(|l| !l.lines.is_empty())
    }

    /// Onde procurar, em ordem; vazio se faltam dados ou se já foi procurada há pouco.
    pub fn lyrics_searches(&self, id: i64) -> Vec<String> {
        let s = self.lock();
        if s.found.is_missing(&online::lyrics_key(back(id)), now()) {
            return Vec::new();
        }
        s.library.get(back(id)).map(online::lyrics_searches).unwrap_or_default()
    }

    /// Escolhe, guarda e devolve a letra. Se nenhuma pergunta deu certo, chame `drop_lyrics`.
    pub fn lyrics_answer(&self, id: i64, body: Vec<u8>) -> Option<SongLyrics> {
        let track = self.lock().library.get(back(id)).cloned()?;
        let text = online::pick_lyrics(&body, &track)?;
        let file = self.lyrics_file(id);
        // Sem espaço em disco, ainda dá para ler agora.
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, &text);
        Some(verses(Lyrics::parse(&text)))
    }

    /// Letra errada ou inexistente: sai, e não é procurada de novo tão cedo.
    pub fn drop_lyrics(&self, id: i64) {
        let _ = std::fs::remove_file(self.lyrics_file(id));
        let mut s = self.lock();
        s.found.mark_missing(online::lyrics_key(back(id)), now());
        self.save_found(s);
    }

    /// A pessoa pediu para procurar outra vez.
    pub fn retry_lyrics(&self, id: i64) {
        self.lock().found.missing.remove(&online::lyrics_key(back(id)));
    }
}

impl Auralis {
    fn lyrics_file(&self, id: i64) -> PathBuf {
        self.dir.join("letras").join(format!("{:016x}.lrc", back(id)))
    }

    fn save_found(&self, s: MutexGuard<'_, State>) {
        let found = s.found.clone();
        drop(s);
        let _ = store::save(&self.dir.join("online.json"), &found);
    }
}

fn wanted(album: BareAlbum) -> Wanted {
    Wanted { key: album.key, album: album.album, artist: album.artist }
}

#[uniffi::export]
pub fn album_searches(album: BareAlbum) -> Vec<String> {
    online::album_searches(&wanted(album))
}

/// Os endereços da capa, do mais provável para o menos.
#[uniffi::export]
pub fn album_covers(body: Vec<u8>, album: BareAlbum) -> Vec<String> {
    online::album_covers(&body, &wanted(album))
}

/// Como o app se apresenta aos sites, sem nenhum dado da pessoa.
#[uniffi::export]
pub fn user_agent() -> String {
    online::USER_AGENT.to_owned()
}

/// Temporizador para dormir. `now_ms` vem de um relógio que não volta.
#[derive(Default, uniffi::Object)]
pub struct SleepTimer(Mutex<Sleep>);

#[uniffi::export]
impl SleepTimer {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// 0 desliga.
    pub fn set(&self, minutes: i32, now_ms: i64) {
        self.lock().set(minutes.max(0) as u32, now_ms.max(0) as u64);
    }

    pub fn minutes(&self) -> i32 {
        self.lock().minutes() as i32
    }

    /// Quanto do volume usar agora: de 1 a 0 nos últimos segundos, negativo quando
    /// é hora de pausar, e nada se estiver desligado.
    pub fn tick(&self, now_ms: i64) -> Option<f32> {
        match self.lock().tick(now_ms.max(0) as u64) {
            Tick::Off => None,
            Tick::Gain(g) => Some(g),
            Tick::Stop => Some(-1.0),
        }
    }
}

impl SleepTimer {
    fn lock(&self) -> MutexGuard<'_, Sleep> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// As ondas paradas do widget, em comandos de desenho SVG: a quarta, a terceira,
/// a segunda, a primeira e o fio já tocado.
#[uniffi::export]
pub fn wave_still(width: f32, height: f32, progress: f32, seconds: f32, playing: bool) -> Vec<String> {
    use wave::Layer::{Core, First, Fourth, Second, Third};
    let one = |layer| {
        let mut path = String::new();
        wave::path_into(&mut path, width, height, progress, seconds, if playing { 1.0 } else { 0.12 }, 0.0, layer, true);
        path
    };
    [Fourth, Third, Second, First, Core].map(one).to_vec()
}

/// Letra do arquivo .lrc ao lado da música ou gravada dentro dela.
#[uniffi::export]
pub fn find_lyrics(path: String) -> SongLyrics {
    verses(lyrics::find_lyrics(std::path::Path::new(&path)))
}

/// Posição na lista para cada letra de `#` a `Z` (27 valores); vazio se não há itens.
#[uniffi::export]
pub fn letter_index(letters: Vec<String>) -> Vec<i32> {
    let at = az::index(letters.iter().map(|l| l.chars().next().unwrap_or('#')));
    at.map_or(Vec::new(), |at| at.iter().map(|i| *i as i32).collect())
}

#[uniffi::export]
pub fn eq_ready() -> Vec<EqReady> {
    let one = |p: &eq::Preset| EqReady { name: p.name.into(), preamp: p.preamp, bands: p.bands.to_vec() };
    eq::READY.iter().map(one).collect()
}

/// Nome em português de um ajuste da libVLC; `None` se o Prelude já tem um igual.
#[uniffi::export]
pub fn eq_translate(name: String) -> Option<String> {
    eq::translate(&name).map(str::to_owned)
}

/// Um quadro do fundo vivo: 48 x 72 pixels RGBA.
#[uniffi::export]
pub fn paint_backdrop(seconds: f32, main: u32, second: u32, dark: bool) -> Vec<u8> {
    let rgb = |c: u32| {
        let [_, r, g, b] = c.to_be_bytes();
        [r, g, b]
    };
    let mut px = vec![0; fundo::WIDTH * fundo::HEIGHT * 4];
    fundo::paint(&mut px, seconds, rgb(main), rgb(second), dark);
    px
}

/// Cores da capa, a partir de pixels RGBA; sem cor viva, usa as da marca.
#[uniffi::export]
pub fn cover_colors(rgba: Vec<u8>) -> Colors {
    let accent = palette::extract(&rgba, 4).unwrap_or(palette::BRAND);
    colors(accent, palette::tones(&rgba, 4).unwrap_or_else(|| palette::tones_from(accent)))
}

#[uniffi::export]
pub fn format_time(ms: i64) -> String {
    model::format_time(ms.max(0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(title: &str) -> Found {
        Found {
            uri: format!("content://{title}"),
            title: title.into(),
            artist: "Artista".into(),
            album: "Álbum".into(),
            folder: "Music".into(),
            duration_ms: 1000,
            track_no: 0,
            year: 0,
            cover: None,
        }
    }

    #[test]
    fn session_survives_restart_and_missing_files() {
        let dir = std::env::temp_dir().join(format!("auralis-ffi-{}", std::process::id()));
        let path = dir.to_string_lossy().into_owned();
        let app = Auralis::new(path.clone());
        app.set_library(vec![found("A"), found("B"), found("C")]);
        let ids: Vec<i64> = app.all_songs().iter().map(|s| s.id).collect();
        assert_eq!(app.play(ids.clone(), 1).unwrap().title, "B");
        assert!(app.toggle_favorite(ids[2]));
        let list = app.create_playlist("Noite".into()).unwrap();
        assert!(app.toggle_in_playlist(list, ids[0]));
        app.set_prefs(Prefs { look: 3, eq_bands: vec![1.0], ..Prefs::default() });
        app.save_session(777);
        drop(app);

        let app = Auralis::new(path);
        assert!(app.current().is_none()); // biblioteca ainda não carregada
        app.set_library(vec![found("B"), found("C")]);
        assert_eq!(app.current().unwrap().title, "B");
        assert_eq!(app.saved_position(), 777);
        assert_eq!(app.favorites()[0].title, "C");
        assert_eq!(app.playlists()[0].songs, Vec::<i64>::new());
        assert_eq!((app.prefs().look, app.prefs().eq_bands.len()), (3, 10));
        let ids: Vec<i64> = app.all_songs().iter().map(|s| s.id).collect();
        assert_eq!(app.save_playlist(Some(list), "Dia".into(), ids.clone(), Some(ids[1]), None), list);
        assert_eq!((app.playlists()[0].name.as_str(), app.playlists()[0].cover_song), ("Dia", Some(ids[1])));
        assert!(app.undo_playlists() && app.playlists()[0].name == "Noite");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn online_answers_are_kept_and_own_covers_come_first() {
        let dir = std::env::temp_dir().join(format!("prelude-online-{}", std::process::id()));
        let path = dir.to_string_lossy().into_owned();
        let app = Auralis::new(path.clone());
        let songs = || vec![Found { cover: Some("content://1".into()), ..found("A") }, found("B")];
        app.set_library(songs());
        let bare = app.bare_albums(true);
        assert_eq!((bare.len(), bare[0].covers.as_slice()), (1, ["content://1".to_owned()].as_slice()));
        app.cover_answer(bare[0].key.clone(), Some("file:///x.jpg".into()));
        assert!(app.bare_albums(false).is_empty());
        drop(app);

        let app = Auralis::new(path);
        app.set_library(songs());
        let covers: Vec<_> = app.all_songs().into_iter().map(|s| s.cover.unwrap()).collect();
        assert_eq!(covers, ["content://1#file:///x.jpg", "file:///x.jpg"]);
        let artist = &app.artists()[0];
        assert_eq!((artist.kind, artist.path.as_str()), (Kind::Artist, "1 álbum · 2 músicas"));

        let id = app.all_songs()[0].id;
        assert!(app.lyrics_searches(id)[0].starts_with("https://lrclib.net/"));
        let body = br#"[{"trackName":"A","artistName":"Artista","duration":1.0,"syncedLyrics":"[00:00.10] oi"}]"#;
        assert!(app.lyrics_answer(id, body.to_vec()).unwrap().synced);
        assert_eq!(app.saved_lyrics(id).unwrap().lines[0].text, "oi");
        app.drop_lyrics(id);
        assert!(app.saved_lyrics(id).is_none() && app.lyrics_searches(id).is_empty());
        app.retry_lyrics(id);
        assert!(!app.lyrics_searches(id).is_empty());

        let list = app.create_playlist("Noite".into()).unwrap();
        let ids: Vec<i64> = app.all_songs().iter().map(|s| s.id).collect();
        assert_eq!((app.add_to_playlist(list, ids.clone()), app.add_to_playlist(list, ids)), (2, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bad_indexes_are_harmless() {
        let app = Auralis::new(std::env::temp_dir().join("auralis-vazio").to_string_lossy().into());
        assert!(app.play(vec![], -5).is_none());
        assert!(app.jump(-1).is_none());
        assert!(!app.remove_from_queue(-1));
        assert!(app.next().is_none() && app.prev().is_none() && app.finished().is_none());
        assert!(app.song(i64::MIN).is_none());
        assert!(!app.toggle_in_playlist(1, 1));
    }

    #[test]
    fn order_letters_and_backdrop() {
        let dir = std::env::temp_dir().join(format!("prelude-ordem-{}", std::process::id()));
        let app = Auralis::new(dir.to_string_lossy().into());
        app.set_library(vec![Found { artist: "Zé".into(), ..found("Água") }, Found { artist: "Bia".into(), ..found("Mar") }]);
        let letters = || app.all_songs().into_iter().map(|s| s.letter).collect::<Vec<_>>();
        assert_eq!(letters(), ["A", "M"]);
        assert_eq!(letter_index(letters())[1..4], [0, 1, 1]);
        app.set_prefs(Prefs { order: SortOrder::Artist, ..Prefs::default() });
        assert_eq!(letters(), ["B", "Z"]);
        assert!(letter_index(vec![]).is_empty());
        let px = paint_backdrop(6.0, 0xFF2F_E9CF, 0xFFB8_5CFF, true);
        assert_eq!((px.len(), px[3]), (48 * 72 * 4, 255));
        assert!(!app.undo_remove());
    }

    #[test]
    fn sleep_timer_and_still_wave() {
        let timer = SleepTimer::new();
        assert_eq!(timer.tick(0), None);
        timer.set(15, 0);
        assert_eq!((timer.minutes(), timer.tick(1_000)), (15, Some(1.0)));
        assert_eq!((timer.tick(900_000), timer.tick(900_001)), (Some(-1.0), None));
        let paths = wave_still(210.0, 30.0, 0.8, 9.0, true);
        assert!(paths.len() == 5 && paths.iter().all(|p| p.starts_with('M')));
    }

    #[test]
    fn colors_are_opaque() {
        assert_eq!((cover_colors(vec![]).main, cover_colors(vec![]).second), (0xFF2F_E9CF, 0xFFB8_5CFF));
        assert_eq!(cover_colors([200, 40, 40, 255].repeat(50)).main >> 24, 0xFF);
    }
}
