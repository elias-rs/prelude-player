//! Biblioteca: faixas, favoritas, playlists, pastas e busca.

use crate::model::{Accent, Group, Playlist, PlaylistCover, Rgb, Track, TrackId};
use crate::online::Found;
use crate::text::{fold, sort_key};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_SEARCHES: usize = 12;

/// O que o usuário criou. Fica num arquivo separado do catálogo, que pode ser
/// refeito a qualquer momento a partir das pastas.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserData {
    pub favorites: HashSet<TrackId>,
    pub playlists: Vec<Playlist>,
    pub searches: Vec<String>,
}

/// Ordem escolhida para as listas de músicas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Title,
    Artist,
    Album,
}

impl Order {
    /// Texto que decide o lugar da faixa na lista, e a letra dela na lateral.
    pub fn text(self, track: &Track) -> &str {
        match self {
            Order::Title => &track.title,
            Order::Artist => &track.artist,
            Order::Album => &track.album,
        }
    }
}

#[derive(Default)]
pub struct Library {
    tracks: Vec<Track>,
    index: HashMap<TrackId, usize>,
    /// Texto já normalizado de cada faixa, para a busca responder a cada tecla.
    keys: Vec<String>,
    pub user: UserData,
    /// Playlists antes da última mudança, para o "Desfazer". Não vai para o disco.
    before: Option<Vec<Playlist>>,
}

/// O que a tela "Editar playlist" devolve ao salvar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub tracks: Vec<TrackId>,
    pub cover: Option<PlaylistCover>,
}

/// Lugar de quem não tem número: depois dos numerados, por nome.
const NO_NUMBER: (u32, u32) = (u32::MAX, u32::MAX);

/// No álbum vale o número gravado na música; sem ele, o do nome do arquivo.
fn album_place(t: &Track) -> (u32, u32) {
    t.tag_number().or_else(|| t.file_number()).unwrap_or(NO_NUMBER)
}

/// Na pasta vale o número do nome do arquivo. O gravado na música só serve se a pasta
/// for um álbum só: numa pasta de músicas soltas ele embaralharia tudo.
fn folder_order(tracks: &mut Vec<&Track>) {
    fn parent(t: &Track) -> &str {
        t.uri.rfind(['/', '\\']).map_or("", |at| &t.uri[..at])
    }
    // Pastas diferentes podem ter o mesmo nome ("CD 1"): cada uma fica inteira.
    let mut album: HashMap<&str, Option<&str>> = HashMap::new();
    for t in tracks.iter() {
        let one = album.entry(parent(t)).or_insert(Some(&t.album));
        if *one != Some(&t.album) {
            *one = None;
        }
    }
    tracks.sort_by_cached_key(|t| {
        let tag = || t.tag_number().filter(|_| album[parent(t)].is_some());
        (sort_key(parent(t)), parent(t).to_owned(), t.file_number().or_else(tag).unwrap_or(NO_NUMBER))
    });
}

impl Library {
    pub fn new(tracks: Vec<Track>, user: UserData) -> Self {
        let mut lib = Self { user, ..Self::default() };
        lib.set_tracks(tracks);
        lib
    }

    pub fn set_tracks(&mut self, mut tracks: Vec<Track>) {
        tracks.sort_by_cached_key(|t| (sort_key(&t.title), fold(&t.artist), t.id));
        tracks.dedup_by_key(|t| t.id);
        self.index = tracks.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        self.keys = tracks
            .iter()
            .map(|t| fold(&format!("{}\n{}\n{}\n{}", t.title, t.artist, t.album, t.folder)))
            .collect();
        self.tracks = tracks;
    }

    /// Põe as capas baixadas nas músicas sem capa; devolve se algo mudou.
    pub fn dress(&mut self, found: &Found, look: impl Fn(&str) -> Option<(Accent, [Rgb; 4])>) -> bool {
        found.dress(&mut self.tracks, look)
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn get(&self, id: TrackId) -> Option<&Track> {
        self.index.get(&id).map(|i| &self.tracks[*i])
    }

    pub fn all_ids(&self) -> Vec<TrackId> {
        self.tracks.iter().map(|t| t.id).collect()
    }

    pub fn favorites(&self) -> Vec<TrackId> {
        self.tracks.iter().map(|t| t.id).filter(|id| self.is_favorite(*id)).collect()
    }

    /// `ids` já vem por nome; as outras ordens mantêm o nome como desempate.
    pub fn sorted(&self, mut ids: Vec<TrackId>, order: Order) -> Vec<TrackId> {
        if order != Order::Title {
            ids.sort_by_cached_key(|id| {
                self.get(*id).map(|t| (sort_key(order.text(t)), if order == Order::Album { album_place(t) } else { NO_NUMBER }))
            });
        }
        ids
    }

    pub fn is_favorite(&self, id: TrackId) -> bool {
        self.user.favorites.contains(&id)
    }

    /// Devolve o novo estado.
    pub fn toggle_favorite(&mut self, id: TrackId) -> bool {
        self.user.favorites.insert(id) || !self.user.favorites.remove(&id)
    }

    /// Pastas, com as músicas na ordem dos números dos arquivos.
    pub fn folders(&self) -> Vec<Group> {
        self.group_by(|t| &t.folder, folder_order)
    }

    /// Álbuns, com as faixas na ordem do disco.
    pub fn albums(&self) -> Vec<Group> {
        self.group_by(|t| &t.album, |tracks| tracks.sort_by_key(|t| album_place(t)))
    }

    /// Artistas, com as músicas por álbum e, dentro dele, na ordem do disco.
    pub fn artists(&self) -> Vec<Group> {
        let mut groups = self.group_by(|t| &t.artist, |_| ());
        for g in &mut groups {
            g.tracks = self.sorted(std::mem::take(&mut g.tracks), Order::Album);
        }
        groups
    }

    /// "3 álbuns · 24 músicas"
    pub fn artist_info(&self, ids: &[TrackId]) -> String {
        let albums: HashSet<&str> = ids.iter().filter_map(|id| self.get(*id)).map(|t| t.album.as_str()).collect();
        let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        format!("{} · {}", count(albums.len(), "álbum", "álbuns"), count(ids.len(), "música", "músicas"))
    }

    fn group_by<'a>(&'a self, key: impl Fn(&'a Track) -> &'a str, arrange: impl Fn(&mut Vec<&Track>)) -> Vec<Group> {
        let mut groups: BTreeMap<_, (&str, Vec<&Track>)> = BTreeMap::new();
        for t in &self.tracks {
            let name = key(t);
            groups.entry((sort_key(name), fold(name))).or_insert((name, Vec::new())).1.push(t);
        }
        groups
            .into_values()
            .map(|(name, mut tracks)| {
                arrange(&mut tracks);
                Group { name: name.to_owned(), tracks: tracks.iter().map(|t| t.id).collect() }
            })
            .collect()
    }

    /// Todas as palavras precisam aparecer, em qualquer campo e sem acento.
    pub fn search(&self, query: &str) -> Vec<TrackId> {
        let query = fold(query);
        let words: Vec<&str> = query.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(bool, TrackId)> = self
            .keys
            .iter()
            .zip(&self.tracks)
            .filter(|(key, _)| words.iter().all(|w| key.contains(w)))
            .map(|(key, t)| (!key.starts_with(words[0]), t.id))
            .collect();
        hits.sort_by_key(|(later, _)| *later); // títulos que começam com o termo primeiro
        hits.into_iter().map(|(_, id)| id).collect()
    }

    pub fn remember_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.user.searches.retain(|s| fold(s) != fold(query));
        self.user.searches.insert(0, query.to_owned());
        self.user.searches.truncate(MAX_SEARCHES);
    }

    pub fn playlist(&self, id: u64) -> Option<&Playlist> {
        self.user.playlists.iter().find(|p| p.id == id)
    }

    /// Faixas da playlist que existem agora (as ausentes continuam salvas:
    /// podem estar num HD externo desconectado).
    pub fn playlist_tracks(&self, id: u64) -> Vec<TrackId> {
        self.playlist(id)
            .map(|p| p.tracks.iter().copied().filter(|t| self.index.contains_key(t)).collect())
            .unwrap_or_default()
    }

    pub fn create_playlist(&mut self, name: &str) -> Option<u64> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let id = self.user.playlists.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.user.playlists.push(Playlist { id, name: name.to_owned(), tracks: Vec::new(), cover: None });
        Some(id)
    }

    /// Grava a edição; `None` cria uma playlist nova. Sem nome, vira "Nova playlist".
    ///
    /// Músicas de um HD desligado não aparecem na tela de edição, então não podem
    /// ter sido tiradas de propósito: continuam na playlist, no fim.
    pub fn save_playlist(&mut self, id: Option<u64>, draft: Draft) -> u64 {
        let before = self.user.playlists.clone();
        let name = Some(draft.name.trim()).filter(|n| !n.is_empty()).unwrap_or("Nova playlist").to_owned();
        let id = id.filter(|id| self.playlist(*id).is_some()).or_else(|| self.create_playlist(&name)).unwrap_or(0);
        let mut seen = HashSet::new();
        let mut tracks: Vec<TrackId> = draft.tracks.into_iter().filter(|t| seen.insert(*t)).collect();
        if let Some(p) = self.user.playlists.iter_mut().find(|p| p.id == id) {
            tracks.extend(p.tracks.iter().filter(|t| !self.index.contains_key(t) && seen.insert(**t)));
            *p = Playlist { id, name, tracks, cover: draft.cover };
        }
        self.before = Some(before);
        id
    }

    /// Volta as playlists para antes de salvar, tirar uma música ou apagar.
    pub fn undo_playlists(&mut self) -> bool {
        let Some(before) = self.before.take() else { return false };
        self.user.playlists = before;
        true
    }

    /// Até 4 capas diferentes, na ordem das músicas: o mosaico da playlist.
    pub fn covers(&self, ids: &[TrackId]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for key in ids.iter().filter_map(|id| self.get(*id)?.cover.as_ref()) {
            if !out.contains(key) {
                out.push(key.clone());
                if out.len() == 4 {
                    break;
                }
            }
        }
        out
    }

    /// As capas que a playlist mostra: a escolhida ou o mosaico.
    pub fn playlist_covers(&self, id: u64) -> Vec<String> {
        let chosen = self.playlist(id).and_then(|p| match p.cover.as_ref()? {
            PlaylistCover::Track(t) => self.get(*t)?.cover.clone(),
            PlaylistCover::Photo(name) => Some(name.clone()),
        });
        chosen.map_or_else(|| self.covers(&self.playlist_tracks(id)), |c| vec![c])
    }

    pub fn duration_ms(&self, ids: &[TrackId]) -> u64 {
        ids.iter().filter_map(|id| self.get(*id)).map(|t| t.duration_ms).sum()
    }

    /// Artista do conjunto; vários viram "Vários artistas".
    pub fn artist_of(&self, ids: &[TrackId]) -> String {
        let mut names = ids.iter().filter_map(|id| self.get(*id)).map(|t| t.artist.as_str());
        let first = names.next().unwrap_or_default();
        if names.all(|n| n == first) { first.to_owned() } else { "Vários artistas".to_owned() }
    }

    pub fn year_of(&self, ids: &[TrackId]) -> Option<u32> {
        ids.iter().filter_map(|id| self.get(*id)?.year).find(|y| *y > 0)
    }

    /// Caminho da pasta em que a música está.
    pub fn folder_path(&self, ids: &[TrackId]) -> String {
        let path = ids.first().and_then(|id| self.get(*id)).map(|t| std::path::Path::new(&t.uri));
        path.and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default()
    }

    /// Só a playlist: as músicas continuam na biblioteca.
    pub fn delete_playlist(&mut self, id: u64) {
        self.before = Some(self.user.playlists.clone());
        self.user.playlists.retain(|p| p.id != id);
    }

    /// Põe no fim as que ainda não estão lá, na ordem dada; devolve quantas entraram.
    pub fn add_to_playlist(&mut self, playlist: u64, tracks: &[TrackId]) -> usize {
        let before = self.user.playlists.clone();
        let Some(p) = self.user.playlists.iter_mut().find(|p| p.id == playlist) else { return 0 };
        let mut have: HashSet<TrackId> = p.tracks.iter().copied().collect();
        let new: Vec<TrackId> = tracks.iter().copied().filter(|t| have.insert(*t)).collect();
        p.tracks.extend(&new);
        if !new.is_empty() {
            self.before = Some(before);
        }
        new.len()
    }

    /// Adiciona ou remove a faixa; devolve se ela ficou na playlist.
    pub fn toggle_in_playlist(&mut self, playlist: u64, track: TrackId) -> bool {
        let before = self.user.playlists.clone();
        let Some(p) = self.user.playlists.iter_mut().find(|p| p.id == playlist) else {
            return false;
        };
        self.before = Some(before);
        if p.tracks.contains(&track) {
            p.tracks.retain(|t| *t != track);
            false
        } else {
            p.tracks.push(track);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::track_id, palette};

    fn track(title: &str, artist: &str, album: &str, no: u32) -> Track {
        Track {
            id: track_id(title),
            uri: title.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            folder: "Masters".into(),
            duration_ms: 1000,
            track_no: no,
            disc: None,
            stamp: (0, 0),
            cover: None,
            accent: palette::BRAND,
            tones: None,
            year: None,
        }
    }

    fn library() -> Library {
        Library::new(
            vec![
                track("Velvet Meridian", "Trio Botânica", "Maré Alta", 2),
                track("Água Viva", "Trio Botânica", "Maré Alta", 1),
                track("Glass Corridor", "Kira Vance", "Refraction", 1),
            ],
            UserData::default(),
        )
    }

    #[test]
    fn sorts_ignoring_accents() {
        let lib = library();
        let titles: Vec<_> = lib.tracks().iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Água Viva", "Glass Corridor", "Velvet Meridian"]);
    }

    #[test]
    fn follows_the_chosen_order() {
        let lib = library();
        let names = |order| {
            let ids = lib.sorted(lib.all_ids(), order);
            ids.iter().map(|id| lib.get(*id).unwrap().title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(Order::Artist), ["Glass Corridor", "Água Viva", "Velvet Meridian"]);
        assert_eq!(names(Order::Album), ["Água Viva", "Velvet Meridian", "Glass Corridor"]);
        assert_eq!(names(Order::Title)[0], "Água Viva");
    }

    #[test]
    fn searches_all_fields() {
        let lib = library();
        assert_eq!(lib.search("mare botanica").len(), 2);
        assert_eq!(lib.search("GLASS"), [track_id("Glass Corridor")]);
        assert!(lib.search("  ").is_empty());
        assert!(lib.search("nada disso").is_empty());
    }

    #[test]
    fn albums_follow_disc_order() {
        let albums = library().albums();
        assert_eq!(albums[0].name, "Maré Alta");
        assert_eq!(albums[0].tracks, [track_id("Água Viva"), track_id("Velvet Meridian")]);
    }

    fn at(uri: &str, title: &str, album: &str, no: u32) -> Track {
        let folder = uri.rsplit('/').nth(1).unwrap_or_default().to_owned();
        Track { id: track_id(uri), uri: uri.into(), folder, ..track(title, "A", album, no) }
    }

    fn titles(lib: &Library, ids: &[TrackId]) -> Vec<String> {
        ids.iter().map(|id| lib.get(*id).unwrap().title.clone()).collect()
    }

    #[test]
    fn folders_follow_the_numbers_and_so_do_playlists() {
        let mut lib = Library::new(
            vec![
                at("/m/Curso/10 - Abertura.mp3", "Abertura", "x", 0),
                at("/m/Curso/2 - Zebra.mp3", "Zebra", "y", 0),
                at("/m/Curso/01 - Meio.mp3", "Meio", "z", 9),
                at("/m/Curso/Avulsa.mp3", "Avulsa", "z", 1),
            ],
            UserData::default(),
        );
        let folder = lib.folders().remove(0);
        assert_eq!(titles(&lib, &folder.tracks), ["Meio", "Zebra", "Abertura", "Avulsa"]);
        let p = lib.create_playlist("Aulas").unwrap();
        lib.add_to_playlist(p, &folder.tracks);
        assert_eq!(lib.playlist_tracks(p), folder.tracks);
    }

    #[test]
    fn folders_use_the_tags_only_when_they_are_one_album() {
        let lib = Library::new(
            vec![
                at("/m/Disco/Zebra.mp3", "Zebra", "Disco", 1),
                at("/m/Disco/7 Rings.mp3", "7 Rings", "Disco", 3),
                at("/m/Disco/Abelha.mp3", "Abelha", "Disco", 2),
                at("/m/Soltas/B.mp3", "B", "Um", 1),
                at("/m/Soltas/A.mp3", "A", "Dois", 8),
            ],
            UserData::default(),
        );
        let folders = lib.folders();
        assert_eq!(titles(&lib, &folders[0].tracks), ["Zebra", "Abelha", "7 Rings"]);
        assert_eq!(titles(&lib, &folders[1].tracks), ["A", "B"]);
    }

    #[test]
    fn folders_with_the_same_name_stay_whole() {
        let lib = Library::new(
            vec![
                at("/m/B/CD 1/01 b1.mp3", "b1", "B", 0),
                at("/m/A/CD 1/02 a2.mp3", "a2", "A", 0),
                at("/m/B/CD 1/02 b2.mp3", "b2", "B", 0),
                at("/m/A/CD 1/01 a1.mp3", "a1", "A", 0),
            ],
            UserData::default(),
        );
        assert_eq!(titles(&lib, &lib.folders()[0].tracks), ["a1", "a2", "b1", "b2"]);
    }

    #[test]
    fn albums_follow_discs_numbers_and_file_names() {
        let two = |title: &str, disc, no| Track { disc: Some(disc), ..at(&format!("/m/X/{title}.mp3"), title, "Vol. 10", no) };
        let lib = Library::new(
            vec![
                two("a", 2, 1), two("b", 1, 2), two("c", 1, 1), two("sem número", 0, 0),
                // como o Android entrega: disco 2, faixa 1
                at("/m/Y/d.mp3", "d", "Vol. 2", 2001), at("/m/Y/e.mp3", "e", "Vol. 2", 1010),
                at("/m/Z/10 f.mp3", "f", "Vol. 3", 0), at("/m/Z/9 g.mp3", "g", "Vol. 3", 0),
            ],
            UserData::default(),
        );
        let albums = lib.albums();
        assert_eq!(albums.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Vol. 2", "Vol. 3", "Vol. 10"]);
        assert_eq!(titles(&lib, &albums[0].tracks), ["e", "d"]);
        assert_eq!(titles(&lib, &albums[1].tracks), ["g", "f"]);
        assert_eq!(titles(&lib, &albums[2].tracks), ["c", "b", "a", "sem número"]);
        assert_eq!(titles(&lib, &lib.sorted(lib.all_ids(), Order::Album)), ["e", "d", "g", "f", "c", "b", "a", "sem número"]);
    }

    #[test]
    fn artists_list_their_albums_in_order() {
        let lib = library();
        let artists = lib.artists();
        assert_eq!(artists.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Kira Vance", "Trio Botânica"]);
        assert_eq!(artists[1].tracks, [track_id("Água Viva"), track_id("Velvet Meridian")]);
        assert_eq!(lib.artist_info(&artists[1].tracks), "1 álbum · 2 músicas");
        assert_eq!(lib.artist_info(&lib.all_ids()), "2 álbuns · 3 músicas");
    }

    #[test]
    fn adds_a_whole_folder_without_repeating() {
        let mut lib = library();
        let ids = lib.all_ids();
        let p = lib.create_playlist("Noite").unwrap();
        lib.toggle_in_playlist(p, ids[1]);
        assert_eq!(lib.add_to_playlist(p, &ids), 2);
        assert_eq!(lib.playlist_tracks(p), [ids[1], ids[0], ids[2]]);
        assert_eq!(lib.add_to_playlist(p, &ids), 0);
        assert!(lib.undo_playlists());
        assert_eq!(lib.playlist_tracks(p), [ids[1]]);
        assert_eq!(lib.add_to_playlist(99, &ids), 0);
    }

    #[test]
    fn favorites_and_playlists() {
        let mut lib = library();
        let id = track_id("Glass Corridor");
        assert!(lib.toggle_favorite(id));
        assert_eq!(lib.favorites(), [id]);
        assert!(!lib.toggle_favorite(id));

        assert_eq!(lib.create_playlist("  "), None);
        let p = lib.create_playlist("Noite").unwrap();
        assert!(lib.toggle_in_playlist(p, id));
        assert!(lib.toggle_in_playlist(p, 12345)); // arquivo ausente
        assert_eq!(lib.playlist_tracks(p), [id]);
        assert_eq!(lib.playlist(p).unwrap().tracks.len(), 2);
        assert!(!lib.toggle_in_playlist(p, id));
        lib.delete_playlist(p);
        assert!(lib.playlist(p).is_none());
        assert!(!lib.toggle_in_playlist(p, id));
    }

    #[test]
    fn edits_playlists_and_undoes() {
        let mut lib = library();
        let ids = lib.all_ids();
        let p = lib.create_playlist("Noite").unwrap();
        for t in [ids[0], 777, ids[1]] {
            lib.toggle_in_playlist(p, t); // 777: num HD desligado
        }
        // renomear, reordenar, tirar e escolher a capa de uma vez
        let cover = Some(PlaylistCover::Track(ids[2]));
        let draft = Draft { name: " Madrugada ".into(), tracks: vec![ids[2], ids[0], ids[0]], cover: cover.clone() };
        assert_eq!(lib.save_playlist(Some(p), draft), p);
        let saved = lib.playlist(p).unwrap();
        assert_eq!((saved.name.as_str(), saved.tracks.as_slice()), ("Madrugada", &[ids[2], ids[0], 777][..]));
        assert_eq!(saved.cover, cover);
        assert!(lib.undo_playlists());
        assert_eq!(lib.playlist(p).unwrap().tracks, [ids[0], 777, ids[1]]);
        assert!(!lib.undo_playlists());

        lib.delete_playlist(p);
        assert!(lib.playlist(p).is_none() && lib.tracks().len() == 3);
        assert!(lib.undo_playlists() && lib.playlist(p).is_some());

        let new = lib.save_playlist(None, Draft { tracks: vec![ids[1]], ..Draft::default() });
        assert_eq!(lib.playlist(new).unwrap().name, "Nova playlist");
        assert!(lib.undo_playlists() && lib.playlist(new).is_none());
        // a playlist sumiu enquanto era editada: nada se perde
        let id = lib.save_playlist(Some(99), Draft { name: "Volta".into(), tracks: vec![ids[0]], cover: None });
        assert_eq!(lib.playlist(id).unwrap().tracks, [ids[0]]);
    }

    #[test]
    fn mosaic_and_details() {
        let mut tracks: Vec<Track> = (0..6).map(|i| track(&format!("{i}"), "Trio", "Maré", i)).collect();
        for (t, key) in tracks.iter_mut().zip(["a", "a", "b", "c", "d", "e"]) {
            t.cover = Some(key.into());
            t.year = Some(if key == "b" { 1998 } else { 0 });
        }
        tracks[5].artist = "Outro".into();
        let mut lib = Library::new(tracks, UserData::default());
        let ids = lib.all_ids();
        assert_eq!(lib.covers(&ids), ["a", "b", "c", "d"]);
        assert_eq!((lib.artist_of(&ids), lib.artist_of(&ids[..5])), ("Vários artistas".into(), "Trio".into()));
        assert_eq!((lib.year_of(&ids), lib.year_of(&ids[..2]), lib.duration_ms(&ids)), (Some(1998), None, 6000));
        let p = lib.save_playlist(None, Draft { name: "X".into(), tracks: ids[..3].to_vec(), cover: None });
        assert_eq!(lib.playlist_covers(p), ["a", "b"]);
        let photo = Some(PlaylistCover::Photo("foto-1".into()));
        lib.save_playlist(Some(p), Draft { name: "X".into(), tracks: vec![], cover: photo });
        assert_eq!(lib.playlist_covers(p), ["foto-1"]);
    }

    #[test]
    fn opens_playlists_saved_by_older_versions() {
        let old = r#"{"favorites":[9],"playlists":[{"id":3,"name":"Noite","tracks":[1,2]}],"searches":["maré"]}"#;
        let user: UserData = serde_json::from_str(old).unwrap();
        let expected = Playlist { id: 3, name: "Noite".into(), tracks: vec![1, 2], cover: None };
        assert_eq!(user.playlists, [expected]);
        assert!(user.favorites.contains(&9));
    }

    #[test]
    fn recent_searches_do_not_repeat() {
        let mut lib = library();
        for q in ["maré", "glass", "MARE", " "] {
            lib.remember_search(q);
        }
        assert_eq!(lib.user.searches, ["MARE", "glass"]);
    }
}
