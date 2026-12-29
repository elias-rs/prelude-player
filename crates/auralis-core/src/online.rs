//! Capas e letras da internet: o que perguntar e qual resposta serve.
//!
//! Este módulo não acessa a rede. Quem chama baixa os endereços (WinHTTP no
//! Windows, curl no Linux, HttpURLConnection no Android) e devolve o texto.
//!
//! Só saem do aparelho o nome da música, do artista e do álbum.

use crate::model::{Accent, Rgb, Track, TrackId};
use crate::palette::BRAND;
use crate::names::{artist_key, main_artist, same_artist, without_number, Name};
use crate::text::fold;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Como o app se apresenta. Sem nenhum dado da pessoa.
pub const USER_AGENT: &str = concat!("PreludePlayer/", env!("CARGO_PKG_VERSION"));
/// O MusicBrainz aceita no máximo um pedido por segundo.
pub const PAUSE_MS: u64 = 1200;
/// Depois deste tempo, vale perguntar de novo pelo que não existia.
const RETRY_DAYS: u64 = 14;
const DAY: u64 = 86_400;

/// O que já foi baixado ou procurado sem sucesso. Vai para o disco.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    /// Álbum → capa guardada.
    pub covers: BTreeMap<String, String>,
    /// O que não existe por lá, e quando foi procurado (segundos).
    pub missing: BTreeMap<String, u64>,
}

impl Found {
    pub fn is_missing(&self, what: &str, now: u64) -> bool {
        self.missing.get(what).is_some_and(|at| now < at + RETRY_DAYS * DAY)
    }
    pub fn mark_missing(&mut self, what: String, now: u64) {
        self.missing.insert(what, now);
    }

    /// Veste com as capas baixadas as músicas que não têm capa própria.
    /// `look` lê as cores de uma capa guardada; devolve se algo mudou.
    pub fn dress(&self, tracks: &mut [Track], look: impl Fn(&str) -> Option<(Accent, [Rgb; 4])>) -> bool {
        let ours: HashSet<&String> = self.covers.values().collect();
        let mut right: Vec<Option<&String>> = vec![None; tracks.len()];
        for album in albums(tracks) {
            let cover = self.cover(&album);
            album.tracks.iter().for_each(|i| right[*i] = cover);
        }
        let mut looks = HashMap::new();
        let mut changed = false;
        for (t, right) in tracks.iter_mut().zip(right) {
            // Capa própria não se toca; a baixada pode ter sido de outro disco com o mesmo nome.
            if t.cover.as_ref().is_some_and(|c| !ours.contains(c) || Some(c) == right) {
                continue;
            }
            if let Some(key) = right {
                if let Some((accent, tones)) = *looks.entry(key).or_insert_with(|| look(key)) {
                    (t.cover, t.accent, t.tones) = (Some(key.clone()), accent, Some(tones));
                    changed = true;
                }
            } else if t.cover.is_some() {
                (t.cover, t.accent, t.tones) = (None, BRAND, None);
                changed = true;
            }
        }
        changed
    }

    pub fn cover(&self, album: &Album) -> Option<&String> {
        // Até a 1.1.0 a chave era só o nome do álbum: ainda vale se não há outro igual.
        let old = || self.covers.get(&format!("album:{}", fold(&album.wanted.album))).filter(|_| album.only);
        self.covers.get(&album.wanted.key).or_else(old)
    }
}

pub fn lyrics_key(track: TrackId) -> String {
    format!("letra:{track:016x}")
}

/// Um álbum que dá para procurar.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub key: String,
    pub album: String,
    /// Vazio = vários artistas.
    pub artist: String,
}

/// Um disco de verdade: dois "Greatest Hits" de bandas diferentes são dois.
#[derive(Clone, Debug, PartialEq)]
pub struct Album {
    pub wanted: Wanted,
    /// Posições na lista de músicas.
    pub tracks: Vec<usize>,
    /// Nenhum outro disco tem o mesmo nome.
    only: bool,
}

const UNKNOWN: &[&str] = &["", "album desconhecido", "unknown album", "artista desconhecido", "unknown artist", "<unknown>", "unknown"];

fn known(name: &str) -> bool {
    !UNKNOWN.contains(&fold(name.trim()).as_str())
}

/// No Android o endereço não diz a pasta.
fn place(t: &Track) -> &str {
    match t.uri.rsplit_once(['/', '\\']) {
        Some((dir, _)) if !t.uri.starts_with("content:") => dir,
        _ => &t.folder,
    }
}

/// Os discos com nome e artista conhecidos. Sem o artista nos dados da música,
/// qualquer resposta da internet seria um palpite: esses ficam de fora.
pub fn albums(tracks: &[Track]) -> Vec<Album> {
    let mut names: BTreeMap<String, BTreeMap<&str, Vec<usize>>> = BTreeMap::new();
    for (i, t) in tracks.iter().enumerate().filter(|(_, t)| known(&t.album)) {
        names.entry(fold(t.album.trim())).or_default().entry(place(t)).or_default().push(i);
    }
    let mut all = Vec::new();
    for (name, places) in names {
        // artista → (como se escreve, músicas); as partes de um disco em pastas diferentes se juntam aqui
        let mut discs: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
        for ids in places.into_values() {
            for (artist, ids) in split(tracks, ids) {
                discs.entry(artist_key(&artist)).or_insert_with(|| (artist, Vec::new())).1.extend(ids);
            }
        }
        let only = discs.len() == 1;
        all.extend(discs.into_iter().map(|(key, (artist, ids))| Album {
            wanted: Wanted { key: format!("capa:{name}|{key}"), album: tracks[ids[0]].album.trim().to_owned(), artist },
            tracks: ids,
            only,
        }));
    }
    all
}

/// Músicas da mesma pasta e com o mesmo nome de álbum: um disco com convidados, uma
/// coletânea ou discos diferentes de mesmo nome.
fn split(tracks: &[Track], ids: Vec<usize>) -> Vec<(String, Vec<usize>)> {
    let mut artists: BTreeMap<String, (&str, Vec<usize>)> = BTreeMap::new();
    let mut nobody = Vec::new();
    for i in ids {
        let artist = lead(&tracks[i].artist);
        if known(artist) {
            artists.entry(artist_key(artist)).or_insert((artist, Vec::new())).1.push(i);
        } else {
            nobody.push(i);
        }
    }
    let mut artists: Vec<(&str, Vec<usize>)> = artists.into_values().collect();
    artists.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
    // "Queen & David Bowie" é do disco de "Queen".
    let mut discs: Vec<(String, Vec<usize>)> = Vec::new();
    for (artist, ids) in artists {
        match discs.iter_mut().find(|(owner, _)| same_artist(owner, artist)) {
            Some((_, own)) => own.extend(ids),
            None => discs.push((artist.to_owned(), ids)),
        }
    }
    let mut numbers = HashSet::new();
    let mut fits = |ids: &[usize]| ids.iter().all(|i| tracks[*i].track_no > 0 && numbers.insert(tracks[*i].track_no));
    let total: usize = discs.iter().map(|(_, ids)| ids.len()).sum();
    if discs.len() > 2 && discs[0].1.len() * 2 <= total {
        // Coletânea: ninguém domina, e cada faixa tem o seu número.
        if discs.iter().all(|(_, ids)| fits(ids)) {
            discs = vec![(String::new(), discs.into_iter().flat_map(|(_, ids)| ids).collect())];
        }
    } else if discs.len() > 1 {
        // O artista do disco e os convidados.
        let rest = discs.split_off(1);
        let (owner, mut own) = discs.remove(0);
        fits(&own);
        let mut others = Vec::new();
        for (artist, ids) in rest {
            if own.len() > ids.len() && fits(&ids) {
                own.extend(ids);
            } else {
                others.push((artist, ids));
            }
        }
        discs = vec![(owner, own)];
        discs.extend(others);
    }
    if let [(_, ids)] = &mut discs[..] {
        ids.extend(nobody);
    }
    discs
}

/// Os discos em que nenhuma música tem capa.
pub fn albums_without_cover(tracks: &[Track]) -> Vec<Wanted> {
    let bare = |a: &Album| a.tracks.iter().all(|i| tracks[*i].cover.is_none());
    albums(tracks).into_iter().filter(bare).map(|a| a.wanted).collect()
}

/// Só os que têm alguma destas músicas.
pub fn wanted_among(tracks: &[Track], ids: &[TrackId]) -> Vec<Wanted> {
    let ids: HashSet<&TrackId> = ids.iter().collect();
    let here = |a: &Album| a.tracks.iter().any(|i| ids.contains(&tracks[*i].id));
    let bare = |a: &Album| a.tracks.iter().all(|i| tracks[*i].cover.is_none());
    albums(tracks).into_iter().filter(|a| here(a) && bare(a)).map(|a| a.wanted).collect()
}

// ---------- perguntas e respostas ----------

/// Por que um site não respondeu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    NotFound,
    /// O site pediu para tentar mais tarde.
    Busy,
    /// Sem internet, ou algo no caminho bloqueia o site.
    Offline,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer<T> {
    Found(T),
    /// Os sites responderam, e nada combinou.
    Missing,
    Busy,
    Offline,
    /// A pessoa desistiu.
    Stopped,
}

impl<T> Answer<T> {
    fn failed(fail: Fail) -> Self {
        match fail {
            Fail::NotFound => Self::Missing,
            Fail::Busy => Self::Busy,
            Fail::Offline => Self::Offline,
        }
    }
}

type Got = Result<Vec<u8>, Fail>;

/// Pergunta de mais de um jeito até uma letra combinar.
pub fn find_lyrics(track: &Track, get: impl Fn(&str) -> Got, stop: impl Fn() -> bool) -> Answer<String> {
    for url in lyrics_searches(track) {
        let answer = get(&url);
        if stop() {
            return Answer::Stopped;
        }
        match answer.map(|body| pick_lyrics(&body, track)) {
            Ok(Some(text)) => return Answer::Found(text),
            Ok(None) | Err(Fail::NotFound) => {}
            Err(fail) => return Answer::failed(fail),
        }
    }
    Answer::Missing
}

/// Como `find_lyrics`. `keep` guarda a imagem; `rest` espera a vez no MusicBrainz.
pub fn find_cover<T>(
    album: &Wanted, get: impl Fn(&str) -> Got, keep: impl Fn(&[u8]) -> Option<T>, rest: impl Fn(), stop: impl Fn() -> bool,
) -> Answer<T> {
    let mut tried = HashSet::new();
    for (i, search) in album_searches(album).iter().enumerate() {
        if i > 0 {
            rest();
        }
        let mut urls = match get(search) {
            _ if stop() => return Answer::Stopped,
            Ok(body) => album_covers(&body, album),
            Err(Fail::NotFound) => continue,
            Err(fail) => return Answer::failed(fail),
        };
        urls.retain(|u| tried.insert(u.clone()));
        for url in urls {
            match get(&url) {
                _ if stop() => return Answer::Stopped,
                Ok(image) => {
                    if let Some(kept) = keep(&image) {
                        return Answer::Found(kept);
                    }
                }
                Err(Fail::NotFound) => {}
                Err(fail) => return Answer::failed(fail),
            }
        }
    }
    Answer::Missing
}

/// Onde procurar o álbum no MusicBrainz: como está escrito e, depois, só o essencial.
pub fn album_searches(w: &Wanted) -> Vec<String> {
    let name = Name::new(&w.album);
    let artist = if w.artist.is_empty() { "Various Artists" } else { &w.artist };
    let url = |query: String| format!("https://musicbrainz.org/ws/2/release-group/?fmt=json&limit=12&query={}", encode(&query));
    let mut all = vec![url(format!("releasegroup:{} AND artist:{}", quoted(&name.shown), quoted(artist)))];
    // Sem aspas, palavras em outra ordem ou com outra pontuação também servem.
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase();
    let loose = words(&name.base);
    if !loose.is_empty() && !w.artist.is_empty() {
        all.push(url(format!("releasegroup:({loose}) AND artist:({})", words(main_artist(artist)))));
    }
    all
}

/// Os endereços da capa, do mais provável para o menos. Só o mesmo álbum do mesmo artista.
pub fn album_covers(body: &[u8], w: &Wanted) -> Vec<String> {
    #[derive(Deserialize)]
    struct Reply {
        #[serde(rename = "release-groups", default)]
        groups: Vec<Group>,
    }
    #[derive(Deserialize)]
    struct Group {
        id: String,
        title: String,
        #[serde(rename = "artist-credit", default)]
        credit: Vec<Credit>,
    }
    #[derive(Deserialize)]
    struct Credit {
        #[serde(default)]
        name: String,
        #[serde(default)]
        artist: Option<Person>,
    }
    #[derive(Deserialize)]
    struct Person {
        #[serde(default)]
        name: String,
    }
    let Ok(answer) = serde_json::from_slice::<Reply>(body) else { return Vec::new() };
    let name = Name::new(&w.album);
    let artist = if w.artist.is_empty() { "Various Artists" } else { &w.artist };
    let by = |c: &Credit| same_artist(artist, &c.name) || c.artist.as_ref().is_some_and(|p| same_artist(artist, &p.name));
    answer
        .groups
        .iter()
        .filter(|g| name.same(&Name::new(&g.title)) && g.credit.iter().any(by))
        // O número vai num endereço: só o formato esperado.
        .filter(|g| g.id.len() == 36 && g.id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .take(3)
        .map(|g| format!("https://coverartarchive.org/release-group/{}/front-500", g.id))
        .collect()
}

/// Nome e artista. Muitos arquivos trazem os dois no título: "Oasis - Wonderwall".
fn song_of(track: &Track) -> Option<(Name, &str)> {
    let title = without_number(&track.title);
    let whole = Name::new(title);
    let at = title.split_once(" - ");
    let (name, artist) = if known(&track.artist) {
        match at {
            // "Oasis - Wonderwall" com o artista já preenchido
            Some((left, right)) if same_artist(left, &track.artist) && !Name::new(right).is_empty() => (Name::new(right), track.artist.as_str()),
            _ => (whole, track.artist.as_str()),
        }
    } else {
        // "Maré - Ao Vivo" não é o artista "Maré": o traço já saiu do nome.
        at.filter(|(left, _)| whole.base != left.trim()).map(|(left, right)| (Name::new(right), left.trim()))?
    };
    (!name.is_empty()).then_some((name, artist))
}

/// Onde procurar a letra no LRCLIB, do mais exato para o mais aberto.
pub fn lyrics_searches(track: &Track) -> Vec<String> {
    let Some((name, artist)) = song_of(track) else { return Vec::new() };
    let ask = |title: &str, artist: &str| format!("track_name={}&artist_name={}", encode(title), encode(artist));
    let search = |q: String| format!("https://lrclib.net/api/search?{q}");
    let mut all = vec![search(ask(&name.shown, lead(artist)))];
    let simple = ask(&name.base, main_artist(artist));
    if !all[0].ends_with(&simple) {
        all.push(search(simple.clone()));
    }
    // A busca devolve só 20: nas músicas muito gravadas, a certa pode ficar de fora.
    if track.duration_ms > 0 {
        all.push(format!("https://lrclib.net/api/get?{simple}&duration={}", (track.duration_ms + 500) / 1000));
    }
    all
}

/// A melhor letra da resposta: mesma gravação e duração parecida, de preferência
/// sincronizada. Na dúvida, nenhuma.
pub fn pick_lyrics(body: &[u8], track: &Track) -> Option<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Item {
        track_name: Option<String>,
        artist_name: Option<String>,
        album_name: Option<String>,
        duration: Option<f64>,
        plain_lyrics: Option<String>,
        synced_lyrics: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Reply {
        Many(Vec<Item>),
        One(Item),
    }
    let items = match serde_json::from_slice(body).ok()? {
        Reply::Many(items) => items,
        Reply::One(item) => vec![item],
    };
    let (name, artist) = song_of(track)?;
    let disc = Name::new(&track.album);
    let long = track.duration_ms as f64 / 1000.0;
    let full = |s: &Option<String>| s.as_ref().filter(|s| !s.trim().is_empty()).cloned();
    let mut best: Option<(f64, String)> = None;
    for item in &items {
        let theirs = item.artist_name.as_deref().unwrap_or_default();
        let title = item.track_name.as_deref().unwrap_or_default();
        // Lá também há títulos como "Oasis - Wonderwall".
        let title = title.split_once(" - ").filter(|(a, _)| same_artist(a, theirs)).map_or(title, |(_, t)| t);
        let their_disc = Name::new(item.album_name.as_deref().unwrap_or_default());
        if !same_artist(artist, theirs) || !name.same_song(&disc, &Name::song(title), &their_disc) {
            continue;
        }
        let Some(far) = item.duration.filter(|_| long > 0.0).map(|d| (d - long).abs()) else { continue };
        // Fora do tempo, a letra sincronizada atrapalha mais do que ajuda.
        let (cost, text) = match (full(&item.synced_lyrics), full(&item.plain_lyrics)) {
            (Some(s), _) if far <= 3.0 => (far, s),
            (_, Some(p)) if far <= 12.0 => (far + 100.0, p),
            _ => continue,
        };
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, text));
        }
    }
    best.map(|b| b.1)
}

/// Sem os convidados: "Trio feat. Ana" → "Trio".
fn lead(artist: &str) -> &str {
    let low = artist.to_ascii_lowercase(); // mantém os mesmos bytes, ao contrário de to_lowercase
    let cut = [";", " feat", " ft.", " / "].iter().filter_map(|m| low.find(m)).filter(|i| *i > 0).min();
    artist[..cut.unwrap_or(artist.len())].trim()
}

/// Texto entre aspas na busca do MusicBrainz.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{palette, track_id};

    fn track(title: &str, artist: &str, album: &str, seconds: u64) -> Track {
        Track {
            id: track_id(title),
            uri: title.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            folder: "x".into(),
            duration_ms: seconds * 1000,
            track_no: 1,
            disc: None,
            stamp: (0, 0),
            cover: None,
            accent: palette::BRAND,
            tones: None,
            year: None,
        }
    }

    fn numbered(title: &str, artist: &str, album: &str, folder: &str, no: u32) -> Track {
        Track { track_no: no, uri: format!("C:\\{folder}\\{title}.mp3"), id: track_id(&format!("{folder}{title}")), ..track(title, artist, album, 200) }
    }
    fn found(tracks: &[Track]) -> Vec<(String, String, usize)> {
        albums(tracks).into_iter().map(|a| (a.wanted.album, a.wanted.artist, a.tracks.len())).collect()
    }
    fn is(album: &str, artist: &str, n: usize) -> (String, String, usize) {
        (album.into(), artist.into(), n)
    }

    #[test]
    fn discs_with_the_same_name_are_not_mixed() {
        let hits = "Greatest Hits";
        // cada um na sua pasta, e os dois na mesma pasta
        for (a, b) in [("queen", "abba"), ("musicas", "musicas")] {
            let list = [
                numbered("1", "Queen", hits, a, 1), numbered("2", "Queen", hits, a, 2), numbered("3", "ABBA", hits, b, 1),
                numbered("4", "Queen & David Bowie", hits, a, 3),
            ];
            assert_eq!(found(&list), [is(hits, "ABBA", 1), is(hits, "Queen", 3)]);
        }
        // sem número de faixa não há como saber que é um convidado
        let list = [numbered("1", "Queen", hits, "m", 0), numbered("2", "Queen", hits, "m", 0), numbered("3", "ABBA", hits, "m", 0)];
        assert_eq!(found(&list).len(), 2);
    }

    #[test]
    fn guests_compilations_and_two_discs_stay_together() {
        let guest = [numbered("1", "Trio", "Maré", "m", 1), numbered("2", "Trio", "Maré", "m", 2), numbered("3", "Ana", "maré", "m", 3)];
        assert_eq!(found(&guest), [is("Maré", "Trio", 3)]);
        let many: Vec<_> = (1..=4).map(|i| numbered(&i.to_string(), &format!("Banda {i}"), "Verão", "v", i)).collect();
        assert_eq!(found(&many), [is("Verão", "", 4)]);
        let two = [numbered("1", "Trio", "Maré", "cd1", 1), numbered("2", "Trio", "Maré", "cd2", 1)];
        assert_eq!(found(&two), [is("Maré", "Trio", 2)]);
        let unsaid = [numbered("1", "Trio", "Maré", "m", 1), numbered("2", "Artista desconhecido", "Maré", "m", 2)];
        assert_eq!(found(&unsaid), [is("Maré", "Trio", 2)]);
        assert!(found(&unsaid[1..]).is_empty() && found(&[numbered("1", "Trio", "Álbum desconhecido", "m", 1)]).is_empty());
    }

    #[test]
    fn asks_only_for_albums_without_any_cover() {
        let mut list = [numbered("1", "Trio", "Maré", "a", 1), numbered("2", "Trio", "Maré", "a", 2), numbered("3", "Trio", "Sol", "b", 1)];
        list[1].cover = Some("k".into());
        assert_eq!(albums_without_cover(&list).iter().map(|w| w.album.as_str()).collect::<Vec<_>>(), ["Sol"]);
        assert_eq!((wanted_among(&list, &[list[2].id]).len(), wanted_among(&list, &[list[0].id]).len()), (1, 0));
    }

    #[test]
    fn covers_follow_artist_and_album() {
        let hits = "Greatest Hits";
        let mut list = [numbered("1", "Queen", hits, "a", 1), numbered("2", "ABBA", hits, "b", 1), numbered("3", "Trio", "Maré", "c", 1)];
        let look = |_: &str| Some((palette::BRAND, [Rgb(1, 2, 3); 4]));
        // guardadas pela versão 1.1.0, só com o nome do álbum
        let mut found = Found::default();
        found.covers.insert("album:greatest hits".into(), "foto-velha".into());
        found.covers.insert("album:mare".into(), "foto-mare".into());
        list[0].cover = Some("foto-velha".into());
        list[1].cover = Some("foto-velha".into());
        assert!(found.dress(&mut list, look));
        let covers = |l: &[Track]| l.iter().map(|t| t.cover.clone().unwrap_or_default()).collect::<Vec<_>>();
        assert_eq!(covers(&list), ["", "", "foto-mare"], "a de nome repetido sai; a outra continua");

        let queen = albums_without_cover(&list).into_iter().find(|w| w.artist == "Queen").unwrap();
        found.covers.insert(queen.key, "foto-queen".into());
        assert!(found.dress(&mut list, look));
        assert_eq!(covers(&list), ["foto-queen", "", "foto-mare"]);
        assert!(!found.dress(&mut list, look));
        list[1].cover = Some("do-arquivo".into());
        assert!(!found.dress(&mut list, look), "capa própria não se toca");

        found.mark_missing("x".into(), 1000);
        assert!(found.is_missing("x", 1000 + DAY) && !found.is_missing("x", 1000 + 15 * DAY));
        assert!(!found.is_missing("y", 0));
    }

    const ID: &str = "9162580e-5df4-32de-80cc-f45a8d8a9b1d";

    fn group(id: &str, title: &str, artist: &str) -> String {
        format!(r#"{{"id":"{id}","title":"{title}","artist-credit":[{{"name":"{artist}","artist":{{"name":"{artist}"}}}}]}}"#)
    }
    fn groups(all: &[String]) -> Vec<u8> {
        format!(r#"{{"release-groups":[{}]}}"#, all.join(",")).into_bytes()
    }
    fn mare() -> Wanted {
        Wanted { key: "k".into(), album: "Maré Alta (Deluxe Edition)".into(), artist: "The Trio".into() }
    }

    #[test]
    fn accepts_only_the_same_album_by_the_same_artist() {
        let other = "0".repeat(36);
        let body = groups(&[
            group(&other, "Outro", "Trio"), group("../../x", "Maré Alta", "Trio"), group(&other, "Maré Alta", "Quarteto"),
            group(&other, "Maré Alta (Ao Vivo)", "Trio"), group(ID, "Mare alta", "Trio"),
        ]);
        assert_eq!(album_covers(&body, &mare()), [format!("https://coverartarchive.org/release-group/{ID}/front-500")]);
        assert!(album_covers(b"<html>", &mare()).is_empty());
        let url = &album_searches(&Wanted { album: "A \"B\" & C (Deluxe)".into(), ..mare() })[0];
        assert!(url.is_ascii() && url.contains("A%20%5C%22B%5C%22%20%26%20C%22%20AND"), "{url}");
        assert!(album_searches(&Wanted { artist: String::new(), ..mare() })[0].contains("Various%20Artists"));
    }

    #[test]
    fn asks_for_lyrics_in_more_than_one_way() {
        let t = track("03 - Canção (Remastered 2009) (Ao Vivo)", "The Trio & Ana feat. Bia", "x", 125);
        assert_eq!(lyrics_searches(&t), [
            "https://lrclib.net/api/search?track_name=Can%C3%A7%C3%A3o%20%28Ao%20Vivo%29&artist_name=The%20Trio%20%26%20Ana",
            "https://lrclib.net/api/search?track_name=Can%C3%A7%C3%A3o&artist_name=Trio",
            "https://lrclib.net/api/get?track_name=Can%C3%A7%C3%A3o&artist_name=Trio&duration=125",
        ]);
        let of = |title, artist| lyrics_searches(&track(title, artist, "x", 1)).first().cloned().unwrap_or_default();
        for (title, artist) in [("Oasis - Maré", "Artista desconhecido"), ("02 - Oasis - Maré", ""), ("Oasis - Maré", "Oasis")] {
            assert!(of(title, artist).ends_with("track_name=Mar%C3%A9&artist_name=Oasis"), "{title}: {}", of(title, artist));
        }
        assert_eq!([of("...", "Trio"), of("Maré", "Artista desconhecido"), of("03 - Maré", "")], ["", "", ""]);
    }

    #[test]
    fn picks_lyrics_of_the_same_recording() {
        let t = track("Canção (Remastered 2009)", "Trio feat. Ana", "x", 125);
        let body = br#"[
            {"trackName":"Cancao","artistName":"Trio","duration":300,"syncedLyrics":"[00:01.00]longe"},
            {"trackName":"Outra","artistName":"Trio","duration":125,"syncedLyrics":"[00:01.00]outra"},
            {"trackName":"Cancao","artistName":"Quarteto","duration":125,"syncedLyrics":"[00:01.00]outro artista"},
            {"trackName":"Cancao (Ao Vivo)","artistName":"Trio","duration":125,"syncedLyrics":"[00:01.00]ao vivo"},
            {"trackName":"Cancao","artistName":"Trio","syncedLyrics":"[00:01.00]sem tempo"},
            {"trackName":"Cancao","artistName":"Trio","duration":124,"plainLyrics":"simples","syncedLyrics":null},
            {"trackName":"Trio - Can\u00e7\u00e3o","artistName":"Trio","duration":126.4,"syncedLyrics":"[00:01.00]certa"}]"#;
        assert_eq!(pick_lyrics(body, &t).unwrap(), "[00:01.00]certa");
        assert_eq!(pick_lyrics(body, &track("Canção (Live)", "Trio", "x", 125)).unwrap(), "[00:01.00]ao vivo");
        assert_eq!(pick_lyrics(body, &track("Canção", "Artista desconhecido", "x", 125)), None);
        assert_eq!(pick_lyrics(body, &track("Canção", "Trio", "x", 0)), None);
        let one = br#"{"trackName":"Cancao","artistName":"Trio","duration":125,"plainLyrics":"so esta"}"#;
        assert_eq!(pick_lyrics(one, &t).unwrap(), "so esta");
        assert_eq!([pick_lyrics(b"[]", &t), pick_lyrics(b"{}", &t), pick_lyrics(b"<", &t)], [None, None, None]);
    }

    /// Um site de mentira: cada pergunta recebe a próxima resposta.
    fn site(answers: Vec<Got>) -> (impl Fn(&str) -> Got, std::rc::Rc<std::cell::Cell<usize>>) {
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = asked.clone();
        (move |_: &str| { let i = count.get(); count.set(i + 1); answers.get(i).cloned().unwrap_or(Err(Fail::NotFound)) }, asked)
    }

    #[test]
    fn lyrics_found_missing_busy_offline_and_stopped() {
        let t = track("Canção", "The Trio", "x", 125);
        let good = br#"[{"trackName":"Cancao","artistName":"Trio","duration":125,"plainLyrics":"oi"}]"#.to_vec();
        let run = |answers, stop: bool| { let (get, asked) = site(answers); (find_lyrics(&t, get, || stop), asked.get()) };
        let ok = || Answer::Found("oi".to_owned());
        assert_eq!(run(vec![Ok(good.clone())], false), (ok(), 1));
        assert_eq!(run(vec![Ok(b"[]".to_vec()), Err(Fail::NotFound), Ok(good.clone())], false), (ok(), 3));
        assert_eq!(run(vec![], false), (Answer::Missing, 3));
        assert_eq!(run(vec![Err(Fail::Busy)], false), (Answer::Busy, 1));
        assert_eq!(run(vec![Ok(b"[]".to_vec()), Err(Fail::Offline)], false), (Answer::Offline, 2));
        assert_eq!(run(vec![Ok(good)], true), (Answer::Stopped, 1));
    }

    #[test]
    fn covers_found_missing_busy_offline_and_stopped() {
        let hit = || Ok(groups(&[group(ID, "Maré Alta", "Trio")]));
        let run = |answers, stop: bool| {
            let (get, asked) = site(answers);
            let keep = |image: &[u8]| (image == b"jpg").then_some(1);
            (find_cover(&mare(), get, keep, || (), || stop), asked.get())
        };
        assert_eq!(run(vec![hit(), Ok(b"jpg".to_vec())], false), (Answer::Found(1), 2));
        assert_eq!(run(vec![Ok(groups(&[])), hit(), Ok(b"jpg".to_vec())], false), (Answer::Found(1), 3));
        // a mesma capa inexistente não é pedida de novo na segunda busca
        assert_eq!(run(vec![hit(), Err(Fail::NotFound), hit()], false), (Answer::Missing, 3));
        assert_eq!(run(vec![hit(), Ok(b"lixo".to_vec())], false), (Answer::Missing, 3));
        assert_eq!(run(vec![Err(Fail::Busy)], false), (Answer::Busy, 1));
        assert_eq!(run(vec![hit(), Err(Fail::Offline)], false), (Answer::Offline, 2));
        assert_eq!(run(vec![hit()], true), (Answer::Stopped, 1));
    }
}
