//! Recursos Online: letras (LRCLIB) e capas (MusicBrainz e Cover Art Archive).
//!
//! Tudo o que é do aparelho vem antes, e nada é gravado nos arquivos de música:
//! o que chega da internet fica na pasta de dados do Prelude.

use super::{post, with, State};
use crate::models::count_of;
use crate::ui::{App, View};
use crate::web;
use auralis_core::online::{self, Answer, Found, Wanted};
use auralis_core::scan::{self, CoverCache};
use auralis_core::{store, Lyrics, Track, TrackId};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Quem passa músicas depressa não precisa da letra de cada uma.
const SETTLE: Duration = Duration::from_millis(800);
/// Álbuns seguidos sem vez no site antes de parar.
const MOST_BUSY: usize = 3;
/// Uma falha pode ser um tropeço da rede; duas seguidas já dizem que não há resposta.
const MOST_OFFLINE: usize = 2;
/// O MusicBrainz aceita um pedido por segundo.
const MB_TURN: Duration = Duration::from_millis(online::PAUSE_MS);

pub(super) struct Online {
    pub found: Found,
    /// A música que ainda interessa; as buscas das outras desistem.
    wanted: Arc<AtomicU64>,
    /// Busca de capas em andamento.
    job: Option<Arc<AtomicBool>>,
}

impl Online {
    pub fn new(found: Found) -> Self {
        Self { found, wanted: Arc::default(), job: None }
    }
    /// As buscas em andamento param assim que puderem.
    pub fn stop(&self) {
        self.wanted.store(0, Ordering::Relaxed);
        if let Some(job) = &self.job {
            job.store(true, Ordering::Relaxed);
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Uma capa: acha o álbum, baixa e guarda. Bloqueia; é para outra thread.
fn fetch_cover(covers: &CoverCache, album: &Wanted, gone: impl Fn() -> bool + Copy) -> Answer<String> {
    let get = |url: &str| web::get_patiently(url, gone);
    online::find_cover(album, get, |image| covers.add_photo(image), || web::pause(MB_TURN, gone), gone)
}

impl State {
    // ---------- letras ----------

    fn lyrics_file(&self, id: TrackId) -> PathBuf {
        self.paths.lyrics.join(format!("{id:016x}.lrc"))
    }

    /// Do aparelho, depois da pasta do Prelude e só então da internet.
    pub(super) fn look_for_lyrics(&mut self, track: &Track) {
        let id = track.id;
        self.online.wanted.store(id, Ordering::Relaxed);
        self.api().set_lyrics_note("".into());
        self.api().set_lyrics_online(false);
        let ask = self.settings.online_lyrics && !self.online.found.is_missing(&online::lyrics_key(id), now());
        let (track, saved, wanted) = (track.clone(), self.lyrics_file(id), self.online.wanted.clone());
        // Ler a letra abre o arquivo da música: fora da thread da interface.
        std::thread::spawn(move || {
            let show = move |lyrics: Lyrics, online| post(move |s| s.lyrics_ready(id, lyrics, online));
            let mine = scan::find_lyrics(&PathBuf::from(&track.uri));
            if !mine.is_empty() {
                return show(mine, false);
            }
            if let Ok(text) = std::fs::read_to_string(&saved) {
                return show(Lyrics::parse(&text), true);
            }
            if !ask || online::lyrics_searches(&track).is_empty() {
                return;
            }
            let gone = || wanted.load(Ordering::Relaxed) != id;
            web::pause(SETTLE, gone);
            if gone() {
                return;
            }
            post(move |s| s.lyrics_note(id, "Procurando a letra…"));
            match online::find_lyrics(&track, |url| web::get_patiently(url, gone), gone) {
                Answer::Found(text) => {
                    let _ = saved.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(&saved, &text);
                    show(Lyrics::parse(&text), true);
                }
                Answer::Missing => post(move |s| {
                    s.online.found.mark_missing(online::lyrics_key(id), now());
                    s.save_found();
                    s.lyrics_note(id, "Também não encontrei na internet.");
                }),
                Answer::Stopped => {}
                Answer::Busy => post(move |s| s.lyrics_note(id, "O lrclib.net está ocupado agora.")),
                Answer::Offline => post(move |s| s.lyrics_note(id, "Sem resposta de lrclib.net. Confira a internet e o firewall.")),
            }
        });
    }

    fn is_current(&self, id: TrackId) -> bool {
        self.current.as_ref().is_some_and(|t| t.id == id)
    }

    fn lyrics_note(&mut self, id: TrackId, note: &str) {
        if self.is_current(id) {
            self.api().set_lyrics_note(note.into());
        }
    }

    fn lyrics_ready(&mut self, id: TrackId, lyrics: Lyrics, online: bool) {
        if self.is_current(id) {
            self.api().set_lyrics_note("".into());
            self.api().set_lyrics_online(online);
            self.set_lyrics(lyrics);
        }
    }

    /// Letra errada: sai, e não volta a ser baixada.
    fn drop_lyrics(&mut self) {
        let Some(id) = self.current.as_ref().map(|t| t.id) else { return };
        let _ = std::fs::remove_file(self.lyrics_file(id));
        self.online.found.mark_missing(online::lyrics_key(id), now());
        self.save_found();
        self.lyrics_ready(id, Lyrics::default(), false);
        self.notify("Letra tirada");
    }

    fn set_online_lyrics(&mut self, on: bool) {
        self.settings.online_lyrics = on;
        self.save_later();
        self.show_online();
        if let Some(track) = self.current.clone().filter(|_| on && self.lyrics.is_empty()) {
            // Ligar de novo também vale como "procure outra vez".
            self.online.found.missing.remove(&online::lyrics_key(track.id));
            self.look_for_lyrics(&track);
        }
    }

    // ---------- capas ----------

    pub(super) fn show_online(&self) {
        let app = self.api();
        app.set_online_lyrics(self.settings.online_lyrics);
        app.set_online_covers(self.settings.online_covers);
        app.set_covers_missing(online::albums_without_cover(self.catalog.borrow().library.tracks()).len() as i32);
    }

    /// Todas as que faltam. `quiet` pula as já procuradas há pouco e não avisa no fim.
    pub(super) fn download_covers(&mut self, quiet: bool) {
        let mut list = online::albums_without_cover(self.catalog.borrow().library.tracks());
        if quiet {
            list.retain(|w| !self.online.found.is_missing(&w.key, now()));
        }
        self.start_covers(list, quiet);
    }

    /// Só as do álbum aberto na tela.
    fn download_cover_here(&mut self) {
        let list = online::wanted_among(self.catalog.borrow().library.tracks(), &self.list.ids());
        if list.is_empty() {
            self.notify("Falta o nome do artista nos dados destas músicas");
        }
        self.start_covers(list, false);
    }

    fn start_covers(&mut self, list: Vec<Wanted>, quiet: bool) {
        if self.online.job.is_some() || list.is_empty() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.online.job = Some(stop.clone());
        self.api().set_covers_busy(true);
        self.api().set_covers_status("Procurando…".into());
        let covers = self.covers.clone();
        std::thread::spawn(move || {
            let (total, mut got, mut offline) = (list.len(), 0, false);
            let (mut waiting, mut silent, mut skipped) = (0, 0, 0);
            for (i, album) in list.into_iter().enumerate() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let gone = || stop.load(Ordering::Relaxed);
                let answer = fetch_cover(&covers, &album, gone);
                got += usize::from(matches!(answer, Answer::Found(_)));
                // Ocupado agora não é ocupado sempre: segue com os outros antes de desistir.
                let busy = matches!(answer, Answer::Busy);
                let lost = matches!(answer, Answer::Offline);
                skipped += usize::from(busy || lost);
                waiting = if busy { waiting + 1 } else { 0 };
                silent = if lost { silent + 1 } else { 0 };
                offline = silent == MOST_OFFLINE || lost && total == 1;
                post(move |s| {
                    s.cover_answer(album, answer);
                    s.api().set_covers_status(format!("{} de {total} · {}", i + 1, count_of(got, "encontrada", "encontradas")).into());
                });
                if offline || waiting == MOST_BUSY {
                    break;
                }
                web::pause(MB_TURN, gone);
            }
            post(move |s| s.covers_done(got, skipped, offline, quiet));
        });
    }

    fn cover_answer(&mut self, album: Wanted, answer: Answer<String>) {
        match answer {
            Answer::Found(key) => {
                self.online.found.covers.insert(album.key, key);
                self.dress_library();
            }
            Answer::Missing => self.online.found.mark_missing(album.key, now()),
            Answer::Busy | Answer::Offline | Answer::Stopped => return,
        }
        self.save_found();
    }

    fn covers_done(&mut self, got: usize, skipped: usize, offline: bool, quiet: bool) {
        self.online.job = None;
        let status = match (offline, got) {
            (true, _) => "Sem resposta do MusicBrainz. Confira a internet e o firewall.".to_owned(),
            (_, 0) if skipped > 0 => "O MusicBrainz está ocupado agora. Tente daqui a alguns minutos.".to_owned(),
            (_, n) if skipped > 0 => format!("{}. O site está ocupado: tente o resto daqui a pouco", count_of(n, "capa nova", "capas novas")),
            (_, 0) => "Nenhuma capa nova encontrada".to_owned(),
            (_, n) => count_of(n, "capa nova", "capas novas"),
        };
        self.api().set_covers_busy(false);
        self.api().set_covers_status((&status).into());
        self.show_online();
        if !quiet {
            self.notify(&status);
        }
        if got > 0 {
            let (path, tracks) = (self.paths.catalog.clone(), self.catalog.borrow().library.tracks().to_vec());
            std::thread::spawn(move || store::save(&path, &tracks));
        }
    }

    /// Leva as capas baixadas para as músicas que ainda não têm nenhuma.
    fn dress_library(&mut self) {
        let changed = {
            let covers = &self.covers;
            self.catalog.borrow_mut().library.dress(&self.online.found, |key| covers.look(key))
        };
        if !changed {
            return;
        }
        self.refresh_playlists();
        self.refresh_view();
        self.list.refresh_covers();
        self.queue_list.refresh_covers();
        // A música na tela pode ter acabado de ganhar a sua.
        let now = self.current.as_ref().and_then(|t| self.catalog.borrow().get(t.id).cloned());
        if let Some(track) = now.filter(|t| self.current.as_ref().is_some_and(|c| c.cover != t.cover)) {
            self.wear_cover(&track);
            self.current = Some(track);
            self.publish_media();
            self.tell_taskbar();
        }
    }

    fn save_found(&self) {
        // Se falhar, só procura de novo da próxima vez.
        let _ = store::save(&self.paths.online, &self.online.found);
    }
}

pub(super) fn connect(app: &App<'_>) {
    app.on_toggle_online_lyrics(|| with(|s| s.set_online_lyrics(!s.settings.online_lyrics)));
    app.on_drop_lyrics(|| with(State::drop_lyrics));
    app.on_toggle_online_covers(|| {
        with(|s| {
            s.settings.online_covers = !s.settings.online_covers;
            s.save_later();
            s.show_online();
            if s.settings.online_covers {
                s.download_covers(true);
            }
        });
    });
    app.on_download_covers(|| {
        with(|s| match &s.online.job {
            Some(job) => job.store(true, Ordering::Relaxed),
            None => s.download_covers(false),
        });
    });
    app.on_download_cover_here(|| with(State::download_cover_here));
    app.on_open_online(|| with(|s| s.open_view(View::Online)));
}
