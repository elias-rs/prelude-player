//! Liga a interface, a biblioteca e o motor de áudio.
//!
//! Tudo aqui roda na thread da interface. As outras duas threads (áudio e
//! varredura de pastas) só mandam mensagens para cá.

mod editor;
mod keys;
mod night;
mod online;
mod taskbar;

use crate::instance;
use crate::media_keys::{native_window, MediaKeys};
use crate::motion::{self, Motion};
use crate::native;
use crate::models::{color, count_of, count_text, hero, length_text, Catalog, Current, GroupEntry, GroupModel, Thumbs, TrackModel};
use crate::settings::{Paths, Settings};
use crate::shortcuts::Changes;
use crate::ui::{App, AppWindow, MenuAct, RepeatMode, Tab, Theme, View};
use auralis_core::scan::{self, CoverCache, Progress};
use auralis_core::wave::{self, Layer};
use auralis_core::{eq, fundo, palette};
use auralis_core::{format_time, store, Accent, Equalizer, Library, Lyrics, Order, Repeat, Track, TrackId};
use auralis_vlc::{Command, Engine, EqPreset, Event};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use souvlaki::{MediaControlEvent, SeekDirection};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Números dos visuais que o Rust precisa conhecer.
const FLUENT: i32 = 4;
const CLASSIC: i32 = 5;

/// Largura e altura do modo mini na primeira vez.
const MINI: (f32, f32) = (360.0, 124.0);

const FRAME: Duration = Duration::from_millis(33);
/// "Anterior" volta ao começo da música se ela já passou deste ponto.
const RESTART_AFTER_MS: u64 = 4000;

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Acessa o estado. Chamadas aninhadas (um aviso que chega durante outro
/// pedido) são adiadas para a próxima volta do laço em vez de entrar em pânico.
fn with(f: impl FnOnce(&mut State) + 'static) {
    STATE.with(|s| match s.try_borrow_mut() {
        Ok(mut state) => {
            if let Some(state) = state.as_mut() {
                f(state);
            }
        }
        Err(_) => Timer::single_shot(Duration::ZERO, move || with(f)),
    });
}

/// Mensagem vinda de outra thread.
fn post(f: impl FnOnce(&mut State) + Send + 'static) {
    // Só falha quando a interface já fechou.
    let _ = slint::invoke_from_event_loop(move || with(f));
}

enum Undo {
    Queue,
    Playlists,
    Keys(Changes),
}

struct Scan {
    progress: Arc<Progress>,
    thread: std::thread::JoinHandle<()>,
}

struct State {
    ui: AppWindow,
    paths: Paths,
    covers: CoverCache,
    settings: Settings,
    catalog: Rc<RefCell<Catalog>>,
    thumbs: Rc<Thumbs>,
    list: Rc<TrackModel>,
    queue_list: Rc<TrackModel>,
    groups: Rc<GroupModel>,
    playlists: Rc<GroupModel>,
    /// Conteúdo de cada linha de `groups`.
    group_tracks: Vec<Vec<TrackId>>,
    /// Capas mostradas no alto do álbum ou playlist aberta.
    hero: Vec<String>,
    edit_list: Rc<TrackModel>,
    pick_list: Rc<TrackModel>,
    editing: editor::Editing,
    /// O que o "Desfazer" do aviso desfaz.
    undo: Undo,
    /// Playlist aberta na tela de detalhe.
    open_playlist: Option<u64>,
    /// O que a janela "Adicionar à playlist" vai guardar: uma música ou uma pasta inteira.
    add_targets: Vec<TrackId>,
    /// Música do menu "⋮" aberto.
    menu_target: Option<TrackId>,

    engine: Result<Engine, String>,
    media: MediaKeys,
    panel: Option<native::MediaPanel>,
    night: night::Night,
    load_id: u64,
    current: Option<Track>,
    /// O motor já recebeu a faixa atual.
    loaded: bool,
    playing: bool,
    position: (u64, Instant),
    length_ms: u64,
    failures: usize,
    lyrics: Lyrics,
    online: online::Online,
    /// Arquivos que chegaram de fora e ainda vão tocar juntos.
    incoming: (Vec<PathBuf>, Timer),

    scan: Option<Scan>,
    wave: WaveAnim,
    backdrop: Backdrop,
    motion: (Motion, Instant),
    /// Ajustes prontos: primeiro os do Prelude, depois os da libVLC.
    presets: Vec<EqPreset>,
    clock: Timer,
    theme: Timer,
    toast: Timer,
    save: Timer,
    normal_size: Option<slint::PhysicalSize>,
}

/// O fundo vivo atrás da capa. As cores deslizam de uma música para a outra.
struct Backdrop {
    /// Só anda com a música tocando.
    seconds: f32,
    colors: [[f32; 3]; 2],
    from: [[f32; 3]; 2],
    to: [[f32; 3]; 2],
    changed: Instant,
    /// Este quadro reaproveita o desenho anterior.
    skip: bool,
}

impl Backdrop {
    const SLIDE: Duration = Duration::from_millis(700);

    fn new() -> Self {
        let brand = rgb(auralis_core::palette::BRAND);
        Self { seconds: 6.0, colors: brand, from: brand, to: brand, changed: Instant::now(), skip: false }
    }

    fn wear(&mut self, accent: Accent) {
        let to = rgb(accent);
        if to != self.to {
            (self.from, self.to, self.changed) = (self.colors, to, Instant::now());
        }
    }

    /// Avança a troca de cores; `true` quando ela já terminou.
    fn slide(&mut self, still: bool) -> bool {
        let t = if still { 1.0 } else { (self.changed.elapsed().as_secs_f32() / Self::SLIDE.as_secs_f32()).min(1.0) };
        let k = t * t * (3.0 - 2.0 * t);
        for i in 0..2 {
            for c in 0..3 {
                self.colors[i][c] = self.from[i][c] + (self.to[i][c] - self.from[i][c]) * k;
            }
        }
        t >= 1.0
    }

    fn paint(&self, dark: bool) -> Image {
        let mut px = SharedPixelBuffer::<Rgba8Pixel>::new(fundo::WIDTH as u32, fundo::HEIGHT as u32);
        let [c1, c2] = self.colors.map(|c| c.map(|v| v as u8));
        fundo::paint(px.make_mut_bytes(), self.seconds, c1, c2, dark);
        Image::from_rgba8(px)
    }
}

fn rgb(accent: Accent) -> [[f32; 3]; 2] {
    [accent.main, accent.second].map(|c| [c.0, c.1, c.2].map(f32::from))
}

struct WaveAnim {
    phase: f32,
    amp: f32,
    grab: f32,
    last: Instant,
    buffer: String,
}

pub fn run(paths: Paths, files: Vec<PathBuf>, others: instance::Listener) -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    // Liga a janela ao ícone e ao nome do arquivo .desktop. Só depois de criar a janela
    // e antes de mostrá-la; se falhar, o app abre do mesmo jeito.
    #[cfg(target_os = "linux")]
    let _ = slint::set_xdg_app_id("prelude-player");
    let online = online::Online::new(store::load(&paths.online));
    let settings: Settings = store::load(&paths.settings);
    let covers = CoverCache::new(paths.covers.clone()).with_photos(paths.photos.clone());
    let library = Library::new(store::load(&paths.catalog), store::load(&paths.user));
    let catalog = Rc::new(RefCell::new(Catalog { library, loose: HashMap::new() }));
    let thumbs = Rc::new(Thumbs::new(covers.clone()));
    let engine = Engine::start(|event| post(move |s| s.on_engine(event)));

    let mut state = State {
        list: TrackModel::new(catalog.clone(), thumbs.clone()),
        queue_list: TrackModel::new(catalog.clone(), thumbs.clone()),
        edit_list: TrackModel::new(catalog.clone(), thumbs.clone()),
        pick_list: TrackModel::new(catalog.clone(), thumbs.clone()),
        groups: GroupModel::new(thumbs.clone()),
        playlists: GroupModel::new(thumbs.clone()),
        media: MediaKeys::none(),
        panel: None,
        night: night::Night::default(),
        ui: ui.clone_strong(),
        paths,
        covers,
        settings,
        catalog,
        thumbs,
        group_tracks: Vec::new(),
        hero: Vec::new(),
        editing: editor::Editing::default(),
        undo: Undo::Queue,
        open_playlist: None,
        add_targets: Vec::new(),
        menu_target: None,
        engine,
        load_id: 0,
        current: None,
        loaded: false,
        playing: false,
        position: (0, Instant::now()),
        length_ms: 0,
        failures: 0,
        lyrics: Lyrics::default(),
        online,
        incoming: (Vec::new(), Timer::default()),
        scan: None,
        wave: WaveAnim { phase: 8.0, amp: 0.08, grab: 0.0, last: Instant::now(), buffer: String::new() },
        backdrop: Backdrop::new(),
        motion: (motion::read(), Instant::now()),
        presets: Vec::new(),
        clock: Timer::default(),
        theme: Timer::default(),
        toast: Timer::default(),
        save: Timer::default(),
        normal_size: None,
    };
    state.start();
    STATE.set(Some(state));
    connect(&ui);
    ui.show()?;
    ui.invoke_focus_keys();

    // A janela do sistema só existe depois que o laço começa.
    Timer::single_shot(Duration::from_millis(200), move || {
        with(move |s| {
            s.dress();
            s.listen_to_windows();
            s.media = MediaKeys::new(&s.ui, |e| post(move |s| s.on_media_key(e)));
            if !s.media.available() {
                let engine = s.api().get_engine();
                s.api().set_engine(format!("{engine}\nTeclas de mídia indisponíveis neste sistema").into());
            }
            if files.is_empty() {
                s.publish_media();
            } else {
                s.files_arrived(files);
            }
            s.rescan();
        });
        // Uma segunda abertura entrega aqui os arquivos dela.
        std::thread::spawn(|| {
            others.listen(|files| {
                post(|s| {
                    s.come_forward();
                    s.files_arrived(files);
                });
            });
        });
    });

    #[cfg(feature = "foto")]
    let _camera = crate::foto::watch(&ui);
    let result = slint::run_event_loop();
    if let Some(state) = STATE.take() {
        state.shutdown();
    }
    result
}

impl State {
    fn api(&self) -> App<'_> {
        self.ui.global::<App>()
    }

    fn start(&mut self) {
        if let Ok(engine) = &self.engine {
            self.presets = all_presets(&engine.info.presets);
        }
        // Antes os nomes salvos eram os da libVLC, em inglês.
        if let Some(name) = eq::translate(&self.settings.equalizer.preset) {
            self.settings.equalizer.preset = name.to_owned();
        }
        let app = self.api();
        app.set_version(env!("CARGO_PKG_VERSION").into());
        app.set_tracks(ModelRc::from(self.list.clone()));
        app.set_queue(ModelRc::from(self.queue_list.clone()));
        app.set_edit_tracks(ModelRc::from(self.edit_list.clone()));
        app.set_pick_tracks(ModelRc::from(self.pick_list.clone()));
        app.set_groups(ModelRc::from(self.groups.clone()));
        app.set_playlists(ModelRc::from(self.playlists.clone()));
        app.set_sidebar_open(self.settings.sidebar_open);
        app.set_order_name(order_name(self.settings.order).into());
        app.set_shuffle(self.settings.queue.shuffle());
        app.set_repeat(repeat_mode(self.settings.queue.repeat));
        app.set_windows(cfg!(windows));
        app.set_global_keys(self.settings.global_keys);
        self.apply_keys();
        self.apply_look();
        self.apply_theme();
        let app = self.api();

        match &self.engine {
            Ok(engine) => {
                let info = &engine.info;
                app.set_engine(format!("Codecs da libVLC {}", info.version).into());
                app.set_eq_labels(strings(info.frequencies.iter().map(|f| frequency(*f))));
                let names = |list: &[EqPreset]| list.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
                let (ours, vlc) = self.presets.split_at(eq::READY.len());
                app.set_eq_ready(strings(names(ours).into_iter()));
                app.set_eq_presets(strings(std::iter::once("Mais ajustes".to_owned()).chain(names(vlc))));
            }
            Err(e) => {
                app.set_engine(e.into());
                app.set_view(View::Settings);
            }
        }
        self.apply_volume();
        self.set_rate(self.settings.rate);
        self.apply_equalizer();

        {
            let catalog = self.catalog.borrow();
            self.settings.queue.retain(|id| catalog.get(id).is_some());
        }
        self.refresh_library();
        self.refresh_queue();
        if let Some(id) = self.settings.queue.current() {
            let at = self.settings.position_ms;
            self.show_track(id);
            self.position = (at, Instant::now());
        } else if self.engine.is_ok() {
            self.api().set_view(View::Library);
        }
        self.animate();
    }

    // ---------- reprodução ----------

    fn send(&self, command: Command) {
        if let Ok(engine) = &self.engine {
            engine.send(command);
        }
    }

    fn position_ms(&self) -> u64 {
        let (ms, at) = self.position;
        if !self.playing {
            return ms;
        }
        // O motor informa ~7 vezes por segundo; entre um aviso e outro, estima.
        let moved = at.elapsed().min(Duration::from_millis(400)).as_millis() as f32 * self.settings.rate;
        (ms + moved as u64).min(self.length_ms.max(ms))
    }

    /// Cores das ondas e do contorno da gota.
    fn wear_tones(&self, track: &Track) {
        let app = self.api();
        let [a, b, c, d] = track.tones().map(color);
        app.set_tone1(a);
        app.set_tone2(b);
        app.set_tone3(c);
        app.set_tone4(d);
        app.set_rim_light(color(palette::rim(track.accent.main, false)));
        app.set_rim_dark(color(palette::rim(track.accent.main, true)));
        let theme = self.ui.global::<Theme>();
        theme.set_legible_light(color(palette::legible(track.accent.main, false)));
        theme.set_legible_dark(color(palette::legible(track.accent.main, true)));
    }

    /// Capa e cores da faixa.
    fn wear_cover(&mut self, track: &Track) {
        let app = self.api();
        let load = |path: PathBuf| Image::load_from_path(&path).ok();
        let cover = track.cover.as_deref().and_then(|k| load(self.covers.full(k)));
        app.set_has_cover(cover.is_some());
        app.set_cover(cover.unwrap_or_default());
        app.set_ambient(track.cover.as_deref().and_then(|k| load(self.covers.ambient(k))).unwrap_or_default());
        self.ui.set_accent(color(track.accent.main));
        self.ui.set_accent2(color(track.accent.second));
        self.backdrop.wear(track.accent);
        self.wear_tones(track);
    }

    /// Mostra a faixa na interface, sem tocar.
    fn show_track(&mut self, id: TrackId) -> bool {
        let Some(track) = self.catalog.borrow().get(id).cloned() else { return false };
        let app = self.api();
        app.set_has_track(true);
        app.set_title((&track.title).into());
        app.set_artist((&track.artist).into());
        app.set_album((&track.album).into());
        app.set_favorite(self.catalog.borrow().library.is_favorite(id));
        app.set_total(format_time(track.duration_ms).into());

        self.wear_cover(&track);

        self.list.set_current(Current::Track(id));
        self.queue_list.set_current(Current::Row(self.settings.queue.position()));
        self.api().set_queue_position(self.settings.queue.position() as i32);
        self.length_ms = track.duration_ms;
        self.position = (0, Instant::now());
        self.loaded = false;
        self.set_lyrics(Lyrics::default());

        self.look_for_lyrics(&track);
        self.current = Some(track);
        self.publish_media();
        self.tell_taskbar();
        self.save_later();
        true
    }

    fn play_track(&mut self, id: Option<TrackId>) {
        match id {
            Some(id) if self.show_track(id) => self.load(0),
            _ => self.set_playing(false),
        }
    }

    fn load(&mut self, start_ms: u64) {
        let Some(track) = &self.current else { return };
        if let Err(e) = &self.engine {
            let e = e.clone();
            self.notify(&e);
            return;
        }
        self.load_id += 1;
        self.send(Command::Load { id: self.load_id, uri: track.uri.clone(), start_ms, play: true });
        self.loaded = true;
        self.position = (start_ms, Instant::now());
        self.set_playing(true);
    }

    fn play_list(&mut self, ids: Vec<TrackId>, start: usize) {
        self.failures = 0;
        let id = self.settings.queue.replace(ids, start);
        self.refresh_queue();
        self.play_track(id);
    }

    fn toggle(&mut self) {
        self.failures = 0;
        if self.current.is_none() {
            let all = self.catalog.borrow().library.all_ids();
            if !all.is_empty() {
                self.play_list(all, 0);
            } else {
                self.notify("Adicione uma pasta de músicas primeiro");
            }
        } else if self.playing {
            self.position = (self.position_ms(), Instant::now());
            self.send(Command::Pause);
            self.set_playing(false);
        } else if self.loaded {
            self.position.1 = Instant::now();
            self.send(Command::Play);
            self.set_playing(true);
        } else {
            self.load(self.position.0);
        }
    }

    /// Aleatório, repetir e velocidade no painel de mídia do Windows.
    fn show_panel(&self) {
        if let Some(panel) = &self.panel {
            panel.show(self.settings.queue.shuffle(), self.settings.queue.repeat, self.settings.rate);
        }
    }

    fn set_shuffle(&mut self, on: bool) {
        self.settings.queue.set_shuffle(on, seed());
        self.api().set_shuffle(on);
        self.show_panel();
    }

    fn next(&mut self) {
        self.failures = 0;
        if let Some(id) = self.settings.queue.next() {
            self.play_track(Some(id));
        } else if self.current.is_some() {
            self.notify("Esta é a última música da fila");
        }
    }

    fn prev(&mut self) {
        self.failures = 0;
        if self.position_ms() > RESTART_AFTER_MS {
            self.seek(0);
        } else if let Some(id) = self.settings.queue.prev() {
            self.play_track(Some(id));
        }
    }

    fn seek(&mut self, ms: u64) {
        let ms = ms.min(self.length_ms.saturating_sub(300));
        self.position = (ms, Instant::now());
        if self.loaded {
            self.send(Command::Seek(ms));
        }
        self.media.state(self.playing, ms);
        self.animate();
        self.save_later();
    }

    fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
        self.api().set_playing(playing);
        if let Some(window) = native_window(&self.ui) {
            native::thumb_playing(window, playing);
        }
        self.media.state(playing, self.position_ms());
        self.animate();
        self.save_later();
    }

    fn on_engine(&mut self, event: Event) {
        let id = match &event {
            Event::Playing { id } | Event::Paused { id } | Event::Ended { id } => *id,
            Event::Position { id, .. } | Event::Failed { id, .. } => *id,
        };
        if id != self.load_id {
            return; // aviso atrasado da faixa anterior
        }
        match event {
            Event::Playing { .. } => {
                self.failures = 0;
                self.position.1 = Instant::now();
            }
            Event::Paused { .. } => {}
            Event::Position { ms, length_ms, .. } => {
                self.position = (ms, Instant::now());
                if length_ms > 0 && length_ms.abs_diff(self.length_ms) > 500 {
                    self.length_ms = length_ms;
                    self.api().set_total(format_time(length_ms).into());
                }
            }
            Event::Ended { .. } => match self.settings.queue.finished() {
                Some(id) => self.play_track(Some(id)),
                None => {
                    self.loaded = false;
                    self.position = (0, Instant::now());
                    self.set_playing(false);
                }
            },
            Event::Failed { .. } => {
                let title = self.current.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                self.notify(&format!("Não deu para tocar “{title}”. O arquivo sumiu ou está danificado"));
                self.loaded = false;
                self.failures += 1;
                // Pula a faixa ruim, mas desiste se várias falharem seguidas
                // (por exemplo, um HD externo desconectado).
                let next = (self.failures < 4.min(self.settings.queue.items().len()))
                    .then(|| self.settings.queue.next())
                    .flatten();
                self.play_track(next);
            }
        }
    }

    fn on_media_key(&mut self, event: MediaControlEvent) {
        match event {
            MediaControlEvent::Play if !self.playing => self.toggle(),
            MediaControlEvent::Pause | MediaControlEvent::Stop if self.playing => self.toggle(),
            MediaControlEvent::Toggle => self.toggle(),
            MediaControlEvent::Next => self.next(),
            MediaControlEvent::Previous => self.prev(),
            MediaControlEvent::SetPosition(p) => self.seek(p.0.as_millis() as u64),
            MediaControlEvent::Seek(SeekDirection::Forward) => self.skip(10),
            MediaControlEvent::Seek(SeekDirection::Backward) => self.skip(-10),
            MediaControlEvent::Raise => self.ui.window().set_minimized(false),
            MediaControlEvent::Quit => drop(slint::quit_event_loop()),
            _ => {}
        }
    }

    fn skip(&mut self, seconds: i32) {
        if self.current.is_some() {
            self.seek(self.position_ms().saturating_add_signed(i64::from(seconds) * 1000));
        }
    }

    fn publish_media(&mut self) {
        if let Some(track) = &self.current {
            let cover = track.cover.as_deref().map(|k| self.covers.full(k));
            if let (None, Some(panel)) = (&cover, &self.panel) {
                panel.forget_cover();
            }
            self.media.track(track, cover.as_deref());
            self.media.state(self.playing, self.position_ms());
        }
    }

    /// O Windows abre um Prelude por arquivo selecionado: espera um instante e toca todos juntos.
    fn files_arrived(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        self.incoming.0.extend(files);
        self.incoming.1.start(TimerMode::SingleShot, Duration::from_millis(400), || {
            with(|s| {
                let files = std::mem::take(&mut s.incoming.0);
                s.open_files(files);
            });
        });
    }

    fn come_forward(&self) {
        self.ui.window().set_minimized(false);
        if let Some(window) = native_window(&self.ui) {
            native::come_forward(window);
        }
    }

    /// Uma pasta inteira pode vir aqui: a leitura não pode congelar a janela.
    fn open_files(&mut self, files: Vec<PathBuf>) {
        let covers = self.covers.clone();
        std::thread::spawn(move || {
            let found = scan::scan(&files, &[], &covers, &Progress::default()).unwrap_or_default();
            post(move |s| s.play_files(found));
        });
    }

    fn play_files(&mut self, found: Vec<Track>) {
        if found.is_empty() {
            self.notify("Nenhum arquivo de áudio reconhecido");
            return;
        }
        let ids = found.iter().map(|t| t.id).collect();
        self.catalog.borrow_mut().loose.extend(found.into_iter().map(|t| (t.id, t)));
        self.play_list(ids, 0);
        self.api().set_view(View::Player);
        self.animate();
    }

    // ---------- animação ----------

    /// Liga o relógio da onda. Ele se desliga sozinho quando nada se mexe.
    fn animate(&mut self) {
        self.wave.last = Instant::now();
        if !self.clock.running() {
            self.clock.start(TimerMode::Repeated, FRAME, || with(State::frame));
        }
        self.frame();
    }

    fn frame(&mut self) {
        let ms = self.position_ms();
        let app = self.api();
        let mut progress = if self.length_ms > 0 { (ms as f32 / self.length_ms as f32).min(1.0) } else { 0.0 };
        app.set_progress(progress);
        // Enquanto a gota é arrastada, ela e o tempo seguem o dedo; a música não pula.
        let held = app.get_scrub() >= 0.0;
        if held {
            progress = app.get_scrub();
        }
        let shown = if held { (f64::from(progress) * self.length_ms as f64) as u64 } else { ms };
        app.set_elapsed(format_time(shown).into());
        app.set_lyrics_line(self.lyrics.line_at(ms).map_or(-1, |i| i as i32));

        let (w, h) = (app.get_wave_w(), app.get_wave_h());
        let target = if self.playing { 1.0 } else { 0.08 };
        let wave = &mut self.wave;
        let dt = wave.last.elapsed().as_secs_f32().min(0.1);
        wave.last = Instant::now();
        wave.amp += (target - wave.amp) * (1.0 - (-5.0 * dt).exp());
        if self.motion.1.elapsed() > Duration::from_secs(2) {
            self.motion = (motion::read(), Instant::now());
        }
        let motion = self.motion.0;
        self.ui.global::<Theme>().set_calm(motion.reduced);
        let app = self.ui.global::<App>();
        if self.playing && !motion.reduced {
            // segundos tocando; recomeça no início da música, quando ainda não há ondas
            wave.phase = if progress < 0.002 && wave.phase > 60.0 { 0.0 } else { wave.phase + dt };
        }
        let grab_to = if held { 1.0 } else { 0.0 };
        wave.grab += (grab_to - wave.grab) * (1.0 - (-18.0 * dt).exp());
        let still = motion.reduced || motion.saver;
        if self.playing && !still {
            self.backdrop.seconds += dt;
        }
        let colored = self.backdrop.slide(still);
        // Fora da tela Tocando, na janela pequena e no modo mini ele não aparece.
        // Move-se tão devagar que basta refazê-lo quadro sim, quadro não.
        self.backdrop.skip = !self.backdrop.skip && self.playing;
        if !self.backdrop.skip && app.get_scene() && !self.ui.window().is_minimized() {
            app.set_backdrop(self.backdrop.paint(self.settings.dark));
        }
        app.set_beat(self.wave.phase);
        let wave = &self.wave;
        let settled = colored && !self.playing && !held && wave.grab < 0.01 && (wave.amp - target).abs() < 0.01;

        if !self.ui.window().is_minimized() {
            let app = self.ui.global::<App>();
            let wave = &mut self.wave;
            let bare = app.get_wave_bare();
            let mut draw = |layer| {
                wave::path_into(&mut wave.buffer, w, h, progress, wave.phase, wave.amp, wave.grab, layer, bare);
                SharedString::from(wave.buffer.as_str())
            };
            app.set_wave_fourth(draw(Layer::Fourth));
            app.set_wave_third(draw(Layer::Third));
            app.set_wave_second(draw(Layer::Second));
            app.set_wave_first(draw(Layer::First));
            app.set_wave_rim(draw(Layer::Rim));
            app.set_wave_core(draw(Layer::Core));
            app.set_head_x(if bare { progress * w } else { wave::head_x(w, h, progress) });
            // O brilho respira devagar e cresce enquanto a gota é segurada.
            app.set_glow(h * (0.72 + 0.05 * (wave.phase * 1.6).sin() * wave.amp + 0.16 * wave.grab));
        }
        if settled {
            self.clock.stop();
        }
    }

    fn set_lyrics(&mut self, lyrics: Lyrics) {
        let app = self.api();
        app.set_lyrics_line(-1);
        app.set_lyrics_synced(lyrics.synced);
        app.set_lyrics(strings(lyrics.lines.iter().map(|l| l.text.clone())));
        self.lyrics = lyrics;
        if !self.clock.running() {
            self.frame();
        }
    }

    fn notify(&mut self, message: &str) {
        self.notify_with(message, "");
    }

    /// `action`: texto do botão do aviso, vazio para não ter botão.
    fn notify_with(&mut self, message: &str, action: &str) {
        self.api().set_toast(message.into());
        self.api().set_toast_action(action.into());
        self.toast.start(TimerMode::SingleShot, Duration::from_secs(4), || with(State::hide_toast));
    }

    fn hide_toast(&mut self) {
        self.api().set_toast(SharedString::new());
        self.api().set_toast_action(SharedString::new());
    }

    // ---------- biblioteca ----------

    fn refresh_library(&mut self) {
        {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            let app = self.api();
            app.set_library_empty(lib.tracks().is_empty());
            let artists: std::collections::HashSet<&str> = lib.tracks().iter().map(|t| t.artist.as_str()).collect();
            app.set_summary(format!("{} · {}", count_text(lib.tracks().len()), count_of(artists.len(), "artista", "artistas")).into());
            app.set_searches(strings(lib.user.searches.iter().cloned()));
            app.set_folders(strings(self.settings.folders.iter().map(|p| p.display().to_string())));
        }
        self.refresh_playlists();
        self.refresh_view();
    }

    fn refresh_playlists(&mut self) {
        let rows = {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            lib.user
                .playlists
                .iter()
                .map(|p| {
                    let tracks = lib.playlist_tracks(p.id);
                    GroupEntry {
                        included: !self.add_targets.is_empty() && self.add_targets.iter().all(|t| p.tracks.contains(t)),
                        ..entry(lib, &p.name, count_text(tracks.len()), &tracks, lib.playlist_covers(p.id))
                    }
                })
                .collect()
        };
        self.playlists.set(rows, false);
    }

    /// Recalcula a lista da tela aberta.
    fn refresh_view(&mut self) {
        let app = self.api();
        match app.get_view() {
            View::Search => {
                let catalog = self.catalog.borrow();
                let mut hits = catalog.library.search(&app.get_query());
                if self.settings.visual() == CLASSIC {
                    hits = catalog.library.sorted(hits, Order::Album);
                }
                drop(catalog);
                self.show_list(hits);
            }
            View::Detail => {
                let ids = match self.open_playlist {
                    Some(id) => self.catalog.borrow().library.playlist_tracks(id),
                    None => {
                        let catalog = self.catalog.borrow();
                        self.list.ids().into_iter().filter(|id| catalog.get(*id).is_some()).collect()
                    }
                };
                self.show_detail(ids);
            }
            View::Edit => {}
            _ => self.refresh_tab(app.get_tab()),
        }
    }

    /// No visual Clássico a lista vem em blocos, um por álbum.
    fn list_order(&self) -> Order {
        if self.settings.visual() == CLASSIC { Order::Album } else { self.settings.order }
    }

    fn refresh_tab(&mut self, tab: Tab) {
        self.api().set_tab(tab);
        let catalog = self.catalog.clone();
        let catalog = catalog.borrow();
        let lib = &catalog.library;
        let groups: Vec<(GroupEntry, Vec<TrackId>)> = match tab {
            Tab::Tracks => return self.show_list(lib.sorted(lib.all_ids(), self.list_order())),
            Tab::Favorites => return self.show_list(lib.sorted(lib.favorites(), self.list_order())),
            Tab::Albums => {
                lib.albums().into_iter().map(|g| (first_cover(lib, &g.name, lib.artist_of(&g.tracks), &g.tracks), g.tracks)).collect()
            }
            Tab::Artists => {
                lib.artists().into_iter().map(|g| (first_cover(lib, &g.name, lib.artist_info(&g.tracks), &g.tracks), g.tracks)).collect()
            }
            Tab::Folders => {
                lib.folders().into_iter().map(|g| (first_cover(lib, &g.name, lib.folder_path(&g.tracks), &g.tracks), g.tracks)).collect()
            }
            Tab::Playlists => lib
                .user
                .playlists
                .iter()
                .map(|p| {
                    let ids = lib.playlist_tracks(p.id);
                    (entry(lib, &p.name, count_text(ids.len()), &ids, lib.playlist_covers(p.id)), ids)
                })
                .collect(),
        };
        drop(catalog);
        let (rows, tracks) = groups.into_iter().unzip();
        self.groups.set(rows, tab != Tab::Folders);
        self.group_tracks = tracks;
    }

    fn show_list(&self, ids: Vec<TrackId>) {
        self.api().set_track_count(ids.len() as i32);
        self.list.set(ids);
    }

    fn open_view(&mut self, view: View) {
        self.open_playlist = None;
        self.api().set_menu_open(false);
        self.api().set_keys_open(false);
        self.api().set_recording("".into());
        self.api().set_view(view);
        self.refresh_view();
        self.animate(); // o fundo vivo pode ter ficado parado
        if view != View::Search {
            self.ui.invoke_focus_keys();
        }
        match view {
            View::Settings => self.show_taskbar_option(),
            View::Online => self.show_online(),
            _ => {}
        }
    }

    fn open_group(&mut self, row: usize) {
        let tab = self.api().get_tab();
        if tab == Tab::Playlists {
            return self.open_playlist(row);
        }
        let Some(ids) = self.group_tracks.get(row).cloned() else { return };
        let name = self.groups.row_data(row).map(|g| g.name).unwrap_or_default();
        self.open_playlist = None;
        self.open_detail(name, match tab { Tab::Albums => "Álbum", Tab::Artists => "Artista", _ => "Pasta" }, ids);
    }

    fn open_playlist(&mut self, row: usize) {
        let id = self.catalog.borrow().library.user.playlists.get(row).map(|p| p.id);
        if let Some(id) = id {
            self.open_playlist_id(id);
        }
    }

    fn open_playlist_id(&mut self, id: u64) {
        self.open_playlist = Some(id);
        let ids = self.catalog.borrow().library.playlist_tracks(id);
        self.open_detail(SharedString::new(), "Playlist", ids);
    }

    fn open_detail(&mut self, name: SharedString, kind: &str, ids: Vec<TrackId>) {
        let app = self.api();
        app.set_detail_name(name);
        app.set_detail_kind(kind.into());
        app.set_detail_is_playlist(self.open_playlist.is_some());
        self.show_detail(ids);
        self.api().set_view(View::Detail);
        self.ui.invoke_focus_keys();
    }

    /// Nome, detalhes e capa do álbum, pasta ou playlist aberta.
    fn show_detail(&mut self, ids: Vec<TrackId>) {
        let app = self.api();
        let keys = {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            let playlist = self.open_playlist.and_then(|id| lib.playlist(id));
            if let Some(p) = playlist {
                app.set_detail_name((&p.name).into());
            }
            let info = match app.get_detail_kind().as_str() {
                "Pasta" => lib.folder_path(&ids),
                "Artista" => lib.artist_info(&ids),
                _ if ids.is_empty() => String::new(),
                "Playlist" => lib.artist_of(&ids),
                _ => match lib.year_of(&ids) {
                    Some(year) => format!("{} · {year}", lib.artist_of(&ids)),
                    None => lib.artist_of(&ids),
                },
            };
            app.set_detail_info(info.into());
            app.set_detail_count(if ids.is_empty() {
                "Nenhuma música ainda".into()
            } else {
                format!("{} · {}", count_text(ids.len()), length_text(lib.duration_ms(&ids))).into()
            });
            match playlist {
                Some(p) => lib.playlist_covers(p.id),
                None => lib.covers(&ids).into_iter().take(1).collect(),
            }
        };
        if keys != self.hero {
            let art = hero(&self.covers, &keys);
            app.set_hero_has(art.is_some());
            let (front, back) = art.unwrap_or_default();
            app.set_hero(front);
            app.set_hero_back(back);
            self.hero = keys;
        }
        self.show_list(ids);
    }

    fn refresh_queue(&mut self) {
        self.queue_list.set(self.settings.queue.items().to_vec());
        self.queue_list.set_current(Current::Row(self.settings.queue.position()));
        self.api().set_queue_count(self.settings.queue.items().len() as i32);
        self.api().set_queue_position(self.settings.queue.position() as i32);
        self.save_later();
    }

    fn toggle_favorite(&mut self, id: TrackId) {
        let on = self.catalog.borrow_mut().library.toggle_favorite(id);
        if self.current.as_ref().is_some_and(|t| t.id == id) {
            self.api().set_favorite(on);
        }
        self.list.refresh(Current::Track(id));
        self.refresh_view(); // na aba Favoritas a linha some
        self.save_later();
    }

    /// Nome, artista, álbum e de volta: vale para Músicas e Favoritas.
    fn next_order(&mut self) {
        self.settings.order = match self.settings.order {
            Order::Title => Order::Artist,
            Order::Artist => Order::Album,
            Order::Album => Order::Title,
        };
        self.api().set_order_name(order_name(self.settings.order).into());
        self.refresh_view();
        self.save_later();
    }

    fn open_menu(&mut self, row: usize) {
        let (Some(id), Some(track)) = (self.list.id(row), self.list.row_data(row)) else { return };
        self.menu_target = Some(id);
        let app = self.api();
        app.set_menu_track(track);
        app.set_menu_open(true);
    }

    fn menu_act(&mut self, act: MenuAct) {
        self.api().set_menu_open(false);
        let Some(id) = self.menu_target.take() else { return };
        match act {
            MenuAct::Next if self.current.is_none() => self.play_list(vec![id], 0),
            MenuAct::Next => {
                self.settings.queue.play_next(id);
                self.refresh_queue();
                self.notify("Toca a seguir");
            }
            MenuAct::Add => self.open_add_menu(id),
            MenuAct::Favorite => self.toggle_favorite(id),
            MenuAct::Album => {
                let album = self.catalog.borrow().library.albums().into_iter().find(|g| g.tracks.contains(&id));
                match album {
                    Some(album) => {
                        self.open_playlist = None;
                        self.open_detail(album.name.into(), "Álbum", album.tracks);
                    }
                    None => self.notify("Esta música não está na biblioteca"),
                }
            }
            MenuAct::Remove => {
                let Some(list) = self.open_playlist else { return };
                self.catalog.borrow_mut().library.toggle_in_playlist(list, id);
                self.refresh_playlists();
                self.refresh_view();
                self.undo = Undo::Playlists;
                self.notify_with("Tirada desta playlist", "Desfazer");
                self.save_later();
            }
        }
    }

    fn open_add_menu(&mut self, id: TrackId) {
        let title = self.catalog.borrow().get(id).map(|t| format!("{} · {}", t.title, t.artist));
        let Some(title) = title else { return };
        self.show_add_menu(vec![id], title);
    }

    /// Guarda o álbum, a pasta ou o artista aberto inteiro.
    fn add_detail(&mut self) {
        let ids = self.list.ids();
        if !ids.is_empty() {
            let title = format!("{} · {}", self.api().get_detail_name(), count_text(ids.len()));
            self.show_add_menu(ids, title);
        }
    }

    fn show_add_menu(&mut self, ids: Vec<TrackId>, title: String) {
        self.add_targets = ids;
        self.refresh_playlists();
        let app = self.api();
        app.set_add_title(title.into());
        app.set_add_open(true);
    }

    fn toggle_in_playlist(&mut self, row: usize) {
        if self.add_targets.is_empty() {
            return;
        }
        let message = {
            let mut catalog = self.catalog.borrow_mut();
            let Some((id, name)) = catalog.library.user.playlists.get(row).map(|p| (p.id, p.name.clone())) else {
                return;
            };
            match self.add_targets[..] {
                [one] if catalog.library.toggle_in_playlist(id, one) => format!("Adicionada a {name}"),
                [_] => format!("Removida de {name}"),
                // Tirar uma pasta inteira com um toque seria fácil demais: aqui só entra.
                _ => match catalog.library.add_to_playlist(id, &self.add_targets) {
                    0 => {
                        drop(catalog);
                        return self.notify(&format!("Todas já estão em {name}"));
                    }
                    n => format!("{} em {name}", count_of(n, "música guardada", "músicas guardadas")),
                },
            }
        };
        self.undo = Undo::Playlists;
        self.notify_with(&message, "Desfazer");
        self.refresh_playlists();
        self.refresh_view();
        self.save_later();
    }

    fn create_playlist(&mut self, name: &str) {
        let created = self.catalog.borrow_mut().library.create_playlist(name);
        if created.is_some() {
            let row = self.catalog.borrow().library.user.playlists.len() - 1;
            self.toggle_in_playlist(row);
        }
    }

    fn playlists_restored(&mut self) {
        // A playlist aberta pode ter acabado de deixar de existir.
        let gone = self.open_playlist.is_some_and(|id| self.catalog.borrow().library.playlist(id).is_none());
        self.refresh_playlists();
        if gone {
            self.open_view(View::Library);
        } else {
            self.refresh_view();
        }
        self.save_later();
    }

    fn delete_playlist(&mut self) {
        if let Some(id) = self.open_playlist.take() {
            self.catalog.borrow_mut().library.delete_playlist(id);
            self.refresh_playlists();
            self.open_view(View::Library);
            self.undo = Undo::Playlists;
            self.notify_with("Playlist apagada", "Desfazer");
            self.save_later();
        }
    }

    fn rescan(&mut self) {
        let old = self.scan.take();
        if let Some(old) = &old {
            old.progress.cancel.store(true, Ordering::Relaxed);
        }
        let progress = Arc::new(Progress::default());
        let shared = progress.clone();
        let (folders, covers) = (self.settings.folders.clone(), self.covers.clone());
        let known = self.catalog.borrow().library.tracks().to_vec();
        let catalog_path = self.paths.catalog.clone();
        let found = self.online.found.clone();
        let thread = std::thread::spawn(move || {
            let Some(mut tracks) = scan::scan(&folders, &known, &covers, &shared) else { return };
            found.dress(&mut tracks, |key| covers.look(key));
            let _ = store::save(&catalog_path, &tracks);
            post(move |s| {
                // Uma varredura mais nova pode ter começado enquanto esta terminava.
                if s.scan.as_ref().is_some_and(|c| Arc::ptr_eq(&c.progress, &shared)) {
                    s.scan_finished(tracks);
                }
            });
        });
        self.scan = Some(Scan { progress, thread });
        self.api().set_scanning(true);
        if old.is_none() {
            self.scan_progress(); // senão, o relógio da varredura anterior continua
        }
    }

    fn scan_progress(&mut self) {
        let Some(scan) = &self.scan else { return };
        let (done, total) = (scan.progress.done.load(Ordering::Relaxed), scan.progress.total.load(Ordering::Relaxed));
        let text = if total == 0 { "Procurando…".to_owned() } else { format!("{done} de {total}") };
        self.api().set_scan_status(text.into());
        Timer::single_shot(Duration::from_millis(200), || with(State::scan_progress));
    }

    fn scan_finished(&mut self, tracks: Vec<Track>) {
        self.scan = None;
        self.api().set_scanning(false);
        if self.catalog.borrow().library.tracks().len() == tracks.len() && {
            let catalog = self.catalog.borrow();
            tracks.iter().all(|t| catalog.library.get(t.id) == Some(t))
        } {
            // nada mudou: não mexe na tela
            return self.covers_after_scan();
        }
        self.catalog.borrow_mut().library.set_tracks(tracks);
        self.thumbs.clear();
        {
            let catalog = self.catalog.borrow();
            // A faixa tocando continua na fila mesmo se o arquivo saiu da pasta.
            let playing = self.current.as_ref().map(|t| t.id);
            self.settings.queue.retain(|id| Some(id) == playing || catalog.get(id).is_some());
        }
        // Biblioteca salva antes dos 4 tons: a música na tela já pode usá-los.
        let current = self.current.as_ref().and_then(|t| self.catalog.borrow().get(t.id).cloned());
        if let Some(track) = current {
            self.wear_tones(&track);
        }
        self.refresh_library();
        self.list.refresh_all();
        self.refresh_queue();
        self.covers_after_scan();
    }

    fn covers_after_scan(&mut self) {
        self.show_online();
        if self.settings.online_covers {
            self.download_covers(true);
        }
    }

    fn add_folder(&mut self, folder: PathBuf) {
        if !self.settings.folders.contains(&folder) {
            self.settings.folders.push(folder);
            self.refresh_library();
            self.save_later();
        }
        self.rescan();
    }

    // ---------- som ----------

    fn apply_volume(&self) {
        let app = self.api();
        app.set_volume(self.settings.volume);
        app.set_muted(self.settings.muted);
        let volume = if self.settings.muted { 0.0 } else { self.settings.volume };
        self.send(Command::Volume((volume * self.night.gain * 100.0).round() as u8));
    }

    fn set_volume(&mut self, volume: f32) {
        self.settings.volume = volume.clamp(0.0, 1.0);
        self.settings.muted = false;
        self.apply_volume();
        self.save_later();
    }

    fn toggle_mute(&mut self) {
        self.settings.muted = !self.settings.muted;
        self.apply_volume();
        self.save_later();
    }

    fn toggle_shuffle(&mut self) {
        self.set_shuffle(!self.settings.queue.shuffle());
        self.refresh_queue();
    }

    fn set_repeat(&mut self, repeat: Repeat) {
        self.settings.queue.repeat = repeat;
        self.api().set_repeat(repeat_mode(repeat));
        self.show_panel();
        self.save_later();
    }

    fn favorite_current(&mut self) {
        if let Some(id) = self.current.as_ref().map(|t| t.id) {
            self.toggle_favorite(id);
        }
    }

    fn toggle_fullscreen(&mut self) {
        let on = !self.ui.window().is_fullscreen();
        self.ui.window().set_fullscreen(on);
        self.api().set_fullscreen(on);
    }

    fn set_rate(&mut self, rate: f32) {
        self.position = (self.position_ms(), Instant::now());
        self.settings.rate = rate.clamp(0.25, 4.0);
        self.api().set_rate(self.settings.rate);
        self.send(Command::Rate(self.settings.rate));
        self.show_panel();
        self.save_later();
    }

    fn apply_equalizer(&mut self) {
        let eq = &self.settings.equalizer;
        let app = self.api();
        app.set_eq_on(eq.enabled);
        app.set_eq_preamp(eq.preamp);
        app.set_eq_preset((&eq.preset).into());
        let row = self.presets.iter().skip(eq::READY.len()).position(|p| p.name == eq.preset);
        app.set_eq_preset_index(row.map_or(0, |i| i as i32 + 1));
        let bands = app.get_eq_bands();
        if bands.row_count() == eq.bands.len() {
            // Atualiza no lugar: recriar a lista soltaria o controle em arrasto.
            for (i, v) in eq.bands.iter().enumerate() {
                bands.set_row_data(i, *v);
            }
        } else {
            app.set_eq_bands(ModelRc::new(VecModel::from(eq.bands.to_vec())));
        }
        self.send(Command::Equalizer(eq.clone()));
        self.save_later();
    }

    fn edit_equalizer(&mut self, edit: impl FnOnce(&mut Equalizer)) {
        let eq = &mut self.settings.equalizer;
        eq.enabled = true; // mexer num controle é querer ouvir o resultado
        eq.preset.clear();
        edit(eq);
        self.apply_equalizer();
    }

    fn use_preset(&mut self, name: &str) {
        // "Mais ajustes", o título da lista, não é um ajuste: nada muda.
        let Some(preset) = self.presets.iter().find(|p| p.name == name).cloned() else { return };
        self.edit_equalizer(|eq| {
            eq.preamp = preset.preamp;
            for (to, from) in eq.bands.iter_mut().zip(preset.bands) {
                *to = from;
            }
            eq.preset = preset.name;
        });
    }

    // ---------- visual e tema ----------

    fn apply_look(&self) {
        let look = self.settings.visual();
        self.ui.set_look(look);
        if self.thumbs.set_radius(match look { FLUENT => 0.12, CLASSIC => 0.05, _ => 0.24 }) {
            self.queue_list.refresh_all();
        }
        self.list.group_by_album(look == CLASSIC);
    }

    /// Por um instante, sem transições: a janela toda muda de uma vez.
    fn jump(&self) {
        self.ui.global::<Theme>().set_jump(true);
        Timer::single_shot(Duration::from_millis(150), || with(|s| s.ui.global::<Theme>().set_jump(false)));
    }

    fn set_look(&mut self, look: i32) {
        if self.settings.visual() == look {
            return;
        }
        self.settings.visual = Some(look);
        self.jump();
        self.apply_look();
        self.refresh_view(); // o Clássico agrupa por álbum
        self.dress();
        self.animate();
        self.save_later();
    }

    /// Lê o tema escolhido; no automático, acompanha o do sistema.
    fn apply_theme(&mut self) {
        let mode = self.settings.theme();
        self.api().set_theme_mode(mode);
        let dark = match mode {
            0 => native::dark_theme().unwrap_or(self.settings.dark),
            m => m == 2,
        };
        if mode == 0 && !self.theme.running() {
            self.theme.start(TimerMode::Repeated, Duration::from_secs(3), || with(State::apply_theme));
        } else if mode != 0 {
            self.theme.stop();
        }
        if dark != self.settings.dark || self.ui.get_dark() != dark {
            self.settings.dark = dark;
            self.jump();
            self.ui.set_dark(dark);
            self.dress();
            self.animate();
        }
    }

    /// Barra de título clara ou escura, no Windows.
    fn dress(&self) {
        if let Some(window) = native_window(&self.ui) {
            native::dress(window, self.settings.dark);
        }
    }

    // ---------- janela ----------

    fn set_mini(&mut self, mini: bool) {
        if self.api().get_mini() {
            self.remember_mini();
        }
        let window = self.ui.window();
        if mini {
            window.set_fullscreen(false);
            self.api().set_fullscreen(false);
            window.set_maximized(false);
            self.normal_size = Some(window.size());
        }
        self.api().set_mini(mini);
        let window = self.ui.window();
        if mini {
            let (w, h) = self.settings.mini_size.unwrap_or(MINI);
            window.set_size(slint::LogicalSize::new(w, h));
        } else if let Some(size) = self.normal_size.take() {
            window.set_size(size);
        }
        self.ui.invoke_focus_keys();
    }

    /// O tamanho que a pessoa deu ao modo mini.
    fn remember_mini(&mut self) {
        let window = self.ui.window();
        let size = window.size().to_logical(window.scale_factor());
        if size.width > 100.0 && size.height > 50.0 {
            self.settings.mini_size = Some((size.width, size.height)); // minimizada, ela mede quase nada
        }
    }

    // ---------- gravação ----------

    /// Junta várias mudanças seguidas numa gravação só.
    fn save_later(&self) {
        self.save.start(TimerMode::SingleShot, Duration::from_millis(1500), || with(|s| s.save_now()));
    }

    fn save_now(&mut self) {
        self.settings.position_ms = self.position_ms();
        if self.api().get_mini() {
            self.remember_mini();
        }
        self.settings.sidebar_open = self.api().get_sidebar_open();
        let saved = store::save(&self.paths.settings, &self.settings)
            .and_then(|()| store::save(&self.paths.user, &self.catalog.borrow().library.user));
        if let Err(e) = saved {
            self.notify(&format!("Não foi possível salvar: {e}"));
        }
    }

    fn shutdown(mut self) {
        self.online.stop();
        self.save_now();
        if let Some(scan) = self.scan.take() {
            scan.progress.cancel.store(true, Ordering::Relaxed);
            let _ = scan.thread.join();
        }
        // `Engine` para o som e espera a própria thread ao ser descartado.
    }
}

/// Número de linha vindo da interface; negativo vira uma linha que não existe.
fn row(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

fn connect(ui: &AppWindow) {
    let app = ui.global::<App>();

    app.on_toggle(|| with(State::toggle));
    app.on_next(|| with(State::next));
    app.on_prev(|| with(State::prev));
    app.on_seek(|p| with(move |s| s.seek((f64::from(p) * s.length_ms as f64) as u64)));
    app.on_scrub_to(|x, w, h| {
        with(move |s| {
            s.api().set_scrub(wave::progress_at(x, w, h));
            s.animate();
        })
    });
    app.on_scrub_end(|commit| {
        with(move |s| {
            let p = s.api().get_scrub();
            s.api().set_scrub(-1.0);
            if commit && p >= 0.0 {
                s.seek((f64::from(p) * s.length_ms as f64) as u64);
            } else {
                s.animate();
            }
        })
    });
    app.on_skip(|sec| with(move |s| s.skip(sec)));
    app.on_toggle_shuffle(|| with(State::toggle_shuffle));
    app.on_cycle_repeat(|| with(|s| s.set_repeat(s.settings.queue.repeat.cycle())));
    app.on_set_volume(|v| with(move |s| s.set_volume(v)));
    app.on_toggle_mute(|| with(State::toggle_mute));
    app.on_set_rate(|r| with(move |s| s.set_rate(r)));
    app.on_favorite_current(|| with(State::favorite_current));

    app.on_open_view(|v| with(move |s| s.open_view(v)));
    app.on_open_tab(|t| with(move |s| s.refresh_tab(t)));
    app.on_open_group(move |i| with(move |s| s.open_group(row(i))));
    app.on_open_playlist(move |i| with(move |s| s.open_playlist(row(i))));
    app.on_play_row(move |i| {
        with(move |s| {
            if s.api().get_view() == View::Search {
                s.remember_search();
            }
            s.play_list(s.list.ids(), row(i));
        });
    });
    app.on_play_all(|shuffle| {
        with(move |s| {
            let ids = s.list.ids();
            let start = if shuffle { seed() as usize % ids.len().max(1) } else { 0 };
            s.set_shuffle(shuffle);
            s.play_list(ids, start);
        });
    });
    app.on_next_order(|| with(State::next_order));
    app.on_open_menu(move |i| with(move |s| s.open_menu(row(i))));
    app.on_favorite_row(move |i| {
        with(move |s| {
            if let Some(id) = s.list.id(row(i)) {
                s.toggle_favorite(id);
            }
        });
    });
    app.on_open_row_album(move |i| {
        with(move |s| {
            s.menu_target = s.list.id(row(i));
            s.menu_act(MenuAct::Album);
        });
    });
    app.on_menu_act(|act| with(move |s| s.menu_act(act)));
    app.on_open_default_apps(native::default_apps);
    app.on_add_detail(|| with(State::add_detail));
    app.on_add_current(|| {
        with(|s| {
            if let Some(id) = s.current.as_ref().map(|t| t.id) {
                s.open_add_menu(id);
            }
        });
    });
    app.on_search(|q| {
        with(move |s| {
            // No Clássico o campo de busca fica sempre à vista: digitar abre os
            // resultados e apagar volta à lista, sem tirar o cursor do campo.
            if s.settings.visual() == CLASSIC {
                s.open_playlist = None;
                s.api().set_view(if q.is_empty() { View::Library } else { View::Search });
            }
            s.api().set_query(q);
            s.refresh_view();
        });
    });
    app.on_remember_search(|| with(State::remember_search));
    app.on_use_search(move |i| {
        with(move |s| {
            let query = s.catalog.borrow().library.user.searches.get(row(i)).cloned();
            if let Some(q) = query {
                s.api().set_query(q.into());
                s.refresh_view();
            }
        });
    });
    app.on_remove_search(move |i| {
        with(move |s| {
            s.edit_searches(|list| {
                if row(i) < list.len() {
                    list.remove(row(i));
                }
            });
        });
    });
    app.on_clear_searches(|| with(|s| s.edit_searches(Vec::clear)));
    app.on_queue_jump(move |i| {
        with(move |s| {
            s.failures = 0;
            let id = s.settings.queue.jump(row(i));
            s.play_track(id);
        });
    });
    app.on_queue_remove(move |i| {
        with(move |s| {
            if s.settings.queue.remove(row(i)) {
                s.refresh_queue();
                s.undo = Undo::Queue;
                s.notify_with("Tirada da fila", "Desfazer");
            }
        });
    });
    app.on_toast_clicked(|| {
        with(|s| {
            s.hide_toast();
            match std::mem::replace(&mut s.undo, Undo::Queue) {
                Undo::Keys(before) => {
                    s.settings.shortcuts = before;
                    s.apply_keys();
                    s.save_later();
                }
                Undo::Queue if s.settings.queue.undo_remove() => s.refresh_queue(),
                Undo::Playlists if s.catalog.borrow_mut().library.undo_playlists() => s.playlists_restored(),
                _ => {}
            }
        });
    });

    app.on_toggle_playlist(move |i| with(move |s| s.toggle_in_playlist(row(i))));
    app.on_create_playlist(|name| with(move |s| s.create_playlist(&name)));
    app.on_delete_playlist(|| with(State::delete_playlist));
    editor::connect(&app);
    keys::connect(&app);
    night::connect(&app);
    taskbar::connect(&app);
    online::connect(&app);

    app.on_add_folder(|| {
        // A janela de escolha é do sistema; a interface continua viva enquanto isso.
        let _ = slint::spawn_local(async {
            let picked = rfd::AsyncFileDialog::new().set_title("Escolha a pasta das músicas").pick_folder().await;
            if let Some(folder) = picked {
                with(move |s| s.add_folder(folder.path().to_owned()));
            }
        });
    });
    app.on_remove_folder(move |i| {
        with(move |s| {
            if row(i) < s.settings.folders.len() {
                s.settings.folders.remove(row(i));
                s.refresh_library();
                s.save_later();
                s.rescan();
            }
        });
    });
    app.on_rescan(|| with(State::rescan));
    app.on_set_look(|look| {
        with(move |s| {
            s.set_look(look);
        });
    });
    app.on_set_theme(|mode| {
        with(move |s| {
            s.settings.theme = Some(mode);
            s.apply_theme();
            s.save_later();
        });
    });

    app.on_toggle_eq(|| {
        with(|s| {
            s.settings.equalizer.enabled = !s.settings.equalizer.enabled;
            s.apply_equalizer();
        });
    });
    app.on_set_eq_band(move |i, v| {
        with(move |s| {
            s.edit_equalizer(|eq| {
                if let Some(band) = eq.bands.get_mut(row(i)) {
                    *band = v.clamp(-12.0, 12.0);
                }
            });
        });
    });
    app.on_set_eq_preamp(|v| with(move |s| s.edit_equalizer(|eq| eq.preamp = v.clamp(-12.0, 12.0))));
    app.on_use_eq(|name| with(move |s| s.use_preset(&name)));

    app.on_wake(|| with(State::animate));
    app.on_set_mini(|mini| with(move |s| s.set_mini(mini)));
    app.on_toggle_fullscreen(|| with(State::toggle_fullscreen));
    app.on_drag_window(|dx, dy| {
        with(move |s| {
            let window = s.ui.window();
            let scale = window.scale_factor();
            let at = window.position();
            window.set_position(slint::PhysicalPosition::new(
                at.x + (dx * scale) as i32,
                at.y + (dy * scale) as i32,
            ));
        });
    });
    app.on_close(|| drop(slint::quit_event_loop()));
}

impl State {
    fn remember_search(&mut self) {
        let query = self.api().get_query();
        self.catalog.borrow_mut().library.remember_search(&query);
        self.edit_searches(|_| {}); // publica e salva
    }

    fn edit_searches(&mut self, edit: impl FnOnce(&mut Vec<String>)) {
        let list = {
            let mut catalog = self.catalog.borrow_mut();
            edit(&mut catalog.library.user.searches);
            catalog.library.user.searches.clone()
        };
        self.api().set_searches(strings(list.into_iter()));
        self.save_later();
    }
}

/// Os ajustes do Prelude e, depois, os da libVLC com o nome em português.
fn all_presets(vlc: &[EqPreset]) -> Vec<EqPreset> {
    let ours = eq::READY.iter().map(|p| EqPreset { name: p.name.into(), preamp: p.preamp, bands: p.bands.to_vec() });
    let theirs = vlc.iter().filter_map(|p| Some(EqPreset { name: eq::translate(&p.name)?.to_owned(), ..p.clone() }));
    ours.chain(theirs).collect()
}

fn entry(lib: &Library, name: &str, info: String, ids: &[TrackId], covers: Vec<String>) -> GroupEntry {
    let accent = ids.first().and_then(|id| lib.get(*id)).map_or(palette::BRAND, |t| t.accent);
    GroupEntry { name: name.to_owned(), info, included: false, covers, accent }
}

/// Álbum e pasta mostram uma capa só, a primeira que houver.
fn first_cover(lib: &Library, name: &str, info: String, ids: &[TrackId]) -> GroupEntry {
    let cover = ids.iter().find_map(|id| lib.get(*id)?.cover.clone());
    entry(lib, name, info, ids, cover.into_iter().collect())
}

fn strings(items: impl Iterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(items.map(SharedString::from).collect::<VecModel<_>>())
}

/// Semente para embaralhar.
fn order_name(order: Order) -> &'static str {
    match order {
        Order::Title => "Nome",
        Order::Artist => "Artista",
        Order::Album => "Álbum",
    }
}

fn seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

fn repeat_mode(r: Repeat) -> RepeatMode {
    match r {
        Repeat::All => RepeatMode::All,
        Repeat::One => RepeatMode::One,
        Repeat::Off => RepeatMode::Off,
    }
}

/// 31.25 → "31", 1000 → "1k", 16000 → "16k"
fn frequency(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{:.0}k", hz / 1000.0)
    } else {
        format!("{hz:.0}")
    }
}
