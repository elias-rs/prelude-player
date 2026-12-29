//! Ligação com a libVLC 3, carregada em tempo de execução.
//!
//! Regras que mantêm este módulo correto:
//! 1. Todo ponteiro da libVLC pertence a um tipo Rust que o libera no `Drop`.
//! 2. `Rc<Vlc>` garante que a instância (e a DLL) vivem mais que os objetos dela.
//! 3. Os tipos não são `Send`: ficam presos à thread que os criou.
//! 4. Nenhum callback em C é registrado; o estado é consultado pela nossa thread.

use crate::live_eq::LiveEq;
use libloading::Library;
use std::ffi::{c_char, c_float, c_int, c_uint, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr::{null_mut, NonNull};
use std::rc::Rc;

macro_rules! api {
    ($($field:ident = $sym:literal : fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Api { $($field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }
        impl Api {
            /// # Safety
            /// `lib` precisa ser a libVLC 3, com as assinaturas de `vlc/libvlc.h`.
            unsafe fn load(lib: &Library) -> Result<Self, libloading::Error> {
                Ok(Self { $($field: {
                    // SAFETY: garantido por quem chama. O ponteiro copiado só é
                    // usado enquanto a `Library` está viva (ver `Vlc`).
                    let symbol = unsafe {
                        lib.get::<unsafe extern "C" fn($($arg),*) $(-> $ret)?>(concat!($sym, "\0").as_bytes())
                    }?;
                    *symbol
                },)* })
            }
        }
    };
}

type Ptr = *mut c_void;

api! {
    new = "libvlc_new": fn(c_int, *const *const c_char) -> Ptr;
    release = "libvlc_release": fn(Ptr);
    set_user_agent = "libvlc_set_user_agent": fn(Ptr, *const c_char, *const c_char);
    version = "libvlc_get_version": fn() -> *const c_char;
    errmsg = "libvlc_errmsg": fn() -> *const c_char;
    media_new_path = "libvlc_media_new_path": fn(Ptr, *const c_char) -> Ptr;
    media_new_location = "libvlc_media_new_location": fn(Ptr, *const c_char) -> Ptr;
    media_add_option = "libvlc_media_add_option": fn(Ptr, *const c_char);
    media_release = "libvlc_media_release": fn(Ptr);
    player_new = "libvlc_media_player_new": fn(Ptr) -> Ptr;
    player_release = "libvlc_media_player_release": fn(Ptr);
    player_set_media = "libvlc_media_player_set_media": fn(Ptr, Ptr);
    player_play = "libvlc_media_player_play": fn(Ptr) -> c_int;
    player_set_pause = "libvlc_media_player_set_pause": fn(Ptr, c_int);
    player_stop = "libvlc_media_player_stop": fn(Ptr);
    player_get_time = "libvlc_media_player_get_time": fn(Ptr) -> i64;
    player_set_time = "libvlc_media_player_set_time": fn(Ptr, i64);
    player_get_length = "libvlc_media_player_get_length": fn(Ptr) -> i64;
    player_get_state = "libvlc_media_player_get_state": fn(Ptr) -> c_int;
    player_set_rate = "libvlc_media_player_set_rate": fn(Ptr, c_float) -> c_int;
    player_set_equalizer = "libvlc_media_player_set_equalizer": fn(Ptr, Ptr) -> c_int;
    set_volume = "libvlc_audio_set_volume": fn(Ptr, c_int) -> c_int;
    eq_new = "libvlc_audio_equalizer_new": fn() -> Ptr;
    eq_from_preset = "libvlc_audio_equalizer_new_from_preset": fn(c_uint) -> Ptr;
    eq_release = "libvlc_audio_equalizer_release": fn(Ptr);
    eq_preset_count = "libvlc_audio_equalizer_get_preset_count": fn() -> c_uint;
    eq_preset_name = "libvlc_audio_equalizer_get_preset_name": fn(c_uint) -> *const c_char;
    eq_band_count = "libvlc_audio_equalizer_get_band_count": fn() -> c_uint;
    eq_band_freq = "libvlc_audio_equalizer_get_band_frequency": fn(c_uint) -> c_float;
    eq_get_preamp = "libvlc_audio_equalizer_get_preamp": fn(Ptr) -> c_float;
    eq_set_preamp = "libvlc_audio_equalizer_set_preamp": fn(Ptr, c_float) -> c_int;
    eq_get_amp = "libvlc_audio_equalizer_get_amp_at_index": fn(Ptr, c_uint) -> c_float;
    eq_set_amp = "libvlc_audio_equalizer_set_amp_at_index": fn(Ptr, c_float, c_uint) -> c_int;
}

/// Copia uma string emprestada pela libVLC.
fn text(p: *const c_char) -> Option<String> {
    // SAFETY: quando não é nulo, a libVLC devolve texto C terminado em zero.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

/// Instância da libVLC.
pub struct Vlc {
    raw: NonNull<c_void>,
    api: Api,
    pub version: String,
    live: Option<LiveEq>,
    // Último campo: a DLL só é descarregada depois do `Drop` acima dela.
    _lib: Library,
}

impl Vlc {
    pub fn open() -> Result<Rc<Self>, String> {
        let mut reason = String::from("biblioteca não encontrada");
        for path in candidates() {
            match Self::open_at(&path) {
                Ok(vlc) => return Ok(Rc::new(vlc)),
                Err(e) => {
                    if path.exists() {
                        reason = e;
                    }
                }
            }
        }
        Err(format!("Não foi possível abrir a libVLC 3: {reason}"))
    }

    fn open_at(path: &Path) -> Result<Self, String> {
        let lib = load_library(path).map_err(|e| e.to_string())?;
        // SAFETY: a versão 3.x é conferida logo abaixo, antes de qualquer função
        // que dependa dela; só `libvlc_get_version` é chamada até lá.
        let api = unsafe { Api::load(&lib) }.map_err(|e| e.to_string())?;
        // SAFETY: função sem argumentos que devolve texto estático.
        let version = text(unsafe { (api.version)() }).unwrap_or_default();
        if !version.starts_with("3.") {
            return Err(format!("versão {version} não suportada (é preciso a 3.x)"));
        }

        let args = ["--no-video", "--quiet", "--no-metadata-network-access", "--no-lua"]
            .map(|a| CString::new(a).expect("argumento fixo sem byte zero"))
            .to_vec();
        // Só nos testes: gravar o som num arquivo em vez de tocar.
        #[cfg(debug_assertions)]
        let args = {
            let more = std::env::var("AURALIS_VLC_ARGS").unwrap_or_default();
            args.into_iter().chain(more.split('|').filter(|a| !a.is_empty()).filter_map(|a| CString::new(a).ok())).collect::<Vec<_>>()
        };
        let argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
        // SAFETY: `argv` aponta para textos C que vivem até o fim da chamada.
        let raw = unsafe { (api.new)(argv.len() as c_int, argv.as_ptr()) };
        let raw = NonNull::new(raw).ok_or("a libVLC não iniciou (faltam os plugins?)")?;
        // É o nome que aparece no volume do sistema; sem isso, seria o do VLC.
        // SAFETY: `raw` acabou de ser criado; a libVLC copia os textos.
        unsafe { (api.set_user_agent)(raw.as_ptr(), c"Prelude Player".as_ptr(), c"PreludePlayer".as_ptr()) };
        // SAFETY: a libvlccore que esta libVLC, da versão 3, já carregou.
        let live = load_core(path).and_then(|core| unsafe { LiveEq::new(core) });
        Ok(Self { raw, api, version, live, _lib: lib })
    }

    pub fn last_error(&self) -> Option<String> {
        // SAFETY: devolve nulo ou texto válido até o próximo erro desta thread; é copiado já.
        text(unsafe { (self.api.errmsg)() })
    }

    pub fn band_frequencies(&self) -> Vec<f32> {
        // SAFETY: funções puras; o índice está dentro do limite informado.
        unsafe { (0..(self.api.eq_band_count)()).map(|i| (self.api.eq_band_freq)(i)).collect() }
    }

    /// (nome, preamp, bandas) de cada ajuste de fábrica do VLC.
    pub fn presets(self: &Rc<Self>) -> Vec<(String, f32, Vec<f32>)> {
        // SAFETY: função pura.
        let count = unsafe { (self.api.eq_preset_count)() };
        let bands = self.band_frequencies().len() as c_uint;
        (0..count)
            .filter_map(|i| {
                // SAFETY: `i < count`; texto estático da libVLC.
                let name = text(unsafe { (self.api.eq_preset_name)(i) })?;
                // SAFETY: `i < count`; o `Eq` assume a posse do ponteiro.
                let eq = Eq::own(self, unsafe { (self.api.eq_from_preset)(i) })?;
                // SAFETY: `eq.raw` está vivo e as bandas estão dentro do limite.
                let (preamp, amps) = unsafe {
                    let raw = eq.raw.as_ptr();
                    ((self.api.eq_get_preamp)(raw), (0..bands).map(|b| (self.api.eq_get_amp)(raw, b)).collect())
                };
                Some((name, preamp, amps))
            })
            .collect()
    }
}

impl Drop for Vlc {
    fn drop(&mut self) {
        // SAFETY: `raw` veio de `libvlc_new` e é liberado uma única vez. Os
        // objetos derivados guardam um `Rc<Vlc>`, então já foram liberados.
        unsafe { (self.api.release)(self.raw.as_ptr()) }
    }
}

struct Media {
    vlc: Rc<Vlc>,
    raw: NonNull<c_void>,
}

impl Drop for Media {
    fn drop(&mut self) {
        // SAFETY: temos exatamente uma referência, devolvida aqui.
        unsafe { (self.vlc.api.media_release)(self.raw.as_ptr()) }
    }
}

struct Eq {
    vlc: Rc<Vlc>,
    raw: NonNull<c_void>,
}

impl Eq {
    fn own(vlc: &Rc<Vlc>, raw: Ptr) -> Option<Self> {
        NonNull::new(raw).map(|raw| Self { vlc: vlc.clone(), raw })
    }
}

impl Drop for Eq {
    fn drop(&mut self) {
        // SAFETY: somos donos do ponteiro.
        unsafe { (self.vlc.api.eq_release)(self.raw.as_ptr()) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Opening,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error,
}

pub struct Player {
    vlc: Rc<Vlc>,
    raw: NonNull<c_void>,
}

impl Player {
    pub fn new(vlc: &Rc<Vlc>) -> Option<Self> {
        // SAFETY: a instância está viva.
        let raw = unsafe { (vlc.api.player_new)(vlc.raw.as_ptr()) };
        NonNull::new(raw).map(|raw| Self { vlc: vlc.clone(), raw })
    }

    /// Prepara a mídia. `uri` é um caminho local ou um endereço `http://…`.
    pub fn open(&self, uri: &str, start_ms: u64) -> Result<(), String> {
        let c_uri = CString::new(uri).map_err(|_| "nome de arquivo inválido")?;
        let api = &self.vlc.api;
        let create = if uri.contains("://") { api.media_new_location } else { api.media_new_path };
        // SAFETY: instância viva e texto C válido durante a chamada.
        let raw = unsafe { create(self.vlc.raw.as_ptr(), c_uri.as_ptr()) };
        let raw = NonNull::new(raw)
            .ok_or_else(|| self.vlc.last_error().unwrap_or_else(|| "não foi possível abrir o arquivo".into()))?;
        let media = Media { vlc: self.vlc.clone(), raw };
        if start_ms > 0 {
            let option = CString::new(format!(":start-time={:.3}", start_ms as f64 / 1000.0))
                .expect("número formatado não tem byte zero");
            // SAFETY: mídia viva; a libVLC copia o texto.
            unsafe { (api.media_add_option)(media.raw.as_ptr(), option.as_ptr()) }
        }
        // SAFETY: ambos vivos; o player cria a própria referência à mídia.
        unsafe { (api.player_set_media)(self.raw.as_ptr(), media.raw.as_ptr()) }
        Ok(())
    }

    // SAFETY (todas as chamadas abaixo): `self.raw` é um player vivo desta
    // instância e os demais argumentos são passados por valor.
    pub fn play(&self) -> bool {
        unsafe { (self.vlc.api.player_play)(self.raw.as_ptr()) == 0 }
    }
    pub fn set_pause(&self, pause: bool) {
        unsafe { (self.vlc.api.player_set_pause)(self.raw.as_ptr(), pause.into()) }
    }
    pub fn stop(&self) {
        unsafe { (self.vlc.api.player_stop)(self.raw.as_ptr()) }
    }
    pub fn time(&self) -> u64 {
        unsafe { (self.vlc.api.player_get_time)(self.raw.as_ptr()) }.max(0) as u64
    }
    pub fn set_time(&self, ms: u64) {
        let ms = i64::try_from(ms).unwrap_or(i64::MAX);
        unsafe { (self.vlc.api.player_set_time)(self.raw.as_ptr(), ms) }
    }
    pub fn length(&self) -> u64 {
        unsafe { (self.vlc.api.player_get_length)(self.raw.as_ptr()) }.max(0) as u64
    }
    pub fn set_rate(&self, rate: f32) {
        unsafe { (self.vlc.api.player_set_rate)(self.raw.as_ptr(), rate) };
    }
    pub fn set_volume(&self, percent: u8) {
        unsafe { (self.vlc.api.set_volume)(self.raw.as_ptr(), c_int::from(percent)) };
    }

    pub fn state(&self) -> State {
        // Lido como inteiro: um valor desconhecido num enum Rust seria inválido.
        match unsafe { (self.vlc.api.player_get_state)(self.raw.as_ptr()) } {
            1 | 2 => State::Opening,
            3 => State::Playing,
            4 => State::Paused,
            5 => State::Stopped,
            6 => State::Ended,
            7 => State::Error,
            _ => State::Idle,
        }
    }

    /// Muda os valores do equalizador sem refazer os filtros. `false` se nada estiver tocando
    /// com ele, ou se esta libVLC não oferecer esse caminho.
    pub fn tune(&self, preamp: f32, bands: &[f32]) -> bool {
        // SAFETY: player vivo; quem chama já definiu um equalizador ao criá-lo.
        self.vlc.live.as_ref().is_some_and(|live| unsafe { live.apply(self.raw.as_ptr(), preamp, bands) })
    }

    /// Liga o equalizador. Com música tocando, refaz os filtros: um breve engasgo.
    pub fn set_equalizer(&self, preamp: f32, bands: &[f32]) {
        let api = &self.vlc.api;
        // SAFETY: cria um equalizador do qual passamos a ser donos.
        let eq = Eq::own(&self.vlc, unsafe { (api.eq_new)() }).inspect(|eq| {
            // SAFETY: `eq` vivo; índices fora do limite são recusados pela libVLC.
            unsafe {
                (api.eq_set_preamp)(eq.raw.as_ptr(), preamp);
                for (i, amp) in bands.iter().enumerate() {
                    (api.eq_set_amp)(eq.raw.as_ptr(), *amp, i as c_uint);
                }
            }
        });
        let raw = eq.as_ref().map_or(null_mut(), |e| e.raw.as_ptr());
        // SAFETY: a libVLC copia os valores, então `eq` pode ser liberado em seguida.
        unsafe { (api.player_set_equalizer)(self.raw.as_ptr(), raw) };
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: player vivo, liberado uma única vez, depois de parado.
        unsafe {
            (self.vlc.api.player_stop)(self.raw.as_ptr());
            (self.vlc.api.player_release)(self.raw.as_ptr());
        }
    }
}

/// Primeiro a libVLC distribuída junto do Auralis, depois a do sistema.
fn candidates() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("AURALIS_VLC_DIR") {
        dirs.push(dir.into());
    }
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        dirs.push(dir.join("vlc"));
    }
    #[cfg(windows)]
    {
        for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(dir) = std::env::var_os(var) {
                dirs.push(Path::new(&dir).join("VideoLAN").join("VLC"));
            }
        }
        dirs.into_iter().map(|d| d.join("libvlc.dll")).collect()
    }
    #[cfg(not(windows))]
    {
        let mut files: Vec<PathBuf> = dirs.into_iter().map(|d| d.join("libvlc.so.5")).collect();
        files.push("libvlc.so.5".into()); // procurado pelo carregador do sistema
        files
    }
}

/// A libvlccore já está na memória; isto só pega uma referência a ela.
fn load_core(vlc: &Path) -> Option<Library> {
    let name = if cfg!(windows) { "libvlccore.dll" } else { "libvlccore.so.9" };
    load_library(&vlc.with_file_name(name)).or_else(|_| load_library(Path::new(name))).ok()
}

fn load_library(path: &Path) -> Result<Library, libloading::Error> {
    #[cfg(windows)]
    {
        use libloading::os::windows::{Library as WinLibrary, LOAD_WITH_ALTERED_SEARCH_PATH};
        // Faz o Windows achar a libvlccore.dll ao lado da libvlc.dll.
        // SAFETY: caminho absoluto de uma libVLC instalada ou distribuída por nós.
        unsafe { WinLibrary::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH) }.map(Into::into)
    }
    #[cfg(not(windows))]
    {
        // SAFETY: inicializadores da libVLC do sistema ou distribuída por nós.
        unsafe { Library::new(path) }
    }
}
