use crate::ffi::{Player, State, Vlc};
use crate::live_eq::{Glide, STEP_MS};
use auralis_core::Equalizer;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Com que frequência a posição é consultada enquanto toca.
const TICK: Duration = Duration::from_millis(150);

#[derive(Clone, Debug)]
pub enum Command {
    /// `id` volta em todos os eventos, para a interface ignorar avisos
    /// atrasados da faixa anterior.
    Load { id: u64, uri: String, start_ms: u64, play: bool },
    Play,
    Pause,
    Stop,
    Seek(u64),
    Volume(u8),
    Rate(f32),
    Equalizer(Equalizer),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Playing { id: u64 },
    Paused { id: u64 },
    Position { id: u64, ms: u64, length_ms: u64 },
    Ended { id: u64 },
    Failed { id: u64, reason: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct EqPreset {
    pub name: String,
    pub preamp: f32,
    pub bands: Vec<f32>,
}

/// Dados fixos da libVLC encontrada.
#[derive(Clone, Debug)]
pub struct Info {
    pub version: String,
    pub frequencies: Vec<f32>,
    pub presets: Vec<EqPreset>,
}

/// Controle remoto do motor. Ao sair de escopo, para o som e espera a thread
/// terminar: nada da libVLC continua vivo depois dele.
pub struct Engine {
    tx: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
    pub info: Info,
}

impl Engine {
    /// `on_event` é chamado na thread do motor. Use um motor por processo: a
    /// libVLC não é confiável com várias instâncias abrindo e fechando juntas.
    pub fn start(on_event: impl Fn(Event) + Send + 'static) -> Result<Self, String> {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let thread = std::thread::Builder::new()
            .name("auralis-audio".into())
            .spawn(move || {
                let opened = Vlc::open().and_then(|vlc| {
                    let player = Player::new(&vlc).ok_or("a libVLC não criou o reprodutor")?;
                    Ok((vlc, player))
                });
                match opened {
                    Ok((vlc, player)) => {
                        let info = Info {
                            version: vlc.version.clone(),
                            frequencies: vlc.band_frequencies(),
                            presets: vlc
                                .presets()
                                .into_iter()
                                .map(|(name, preamp, bands)| EqPreset { name, preamp, bands })
                                .collect(),
                        };
                        if ready_tx.send(Ok(info)).is_ok() {
                            Worker::new(vlc, player, on_event).run(&rx);
                        }
                    }
                    Err(e) => drop(ready_tx.send(Err(e))),
                }
            })
            .map_err(|e| e.to_string())?;
        let info = ready_rx.recv().map_err(|_| "o motor de áudio parou ao iniciar".to_owned())??;
        Ok(Self { tx: Some(tx), thread: Some(thread), info })
    }

    pub fn send(&self, command: Command) {
        if let Some(tx) = &self.tx {
            // Só falha se a thread já terminou; não há o que tocar nesse caso.
            let _ = tx.send(command);
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tx = None; // fecha o canal: é o sinal para a thread sair
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker<F> {
    vlc: std::rc::Rc<Vlc>,
    player: Player,
    on_event: F,
    id: u64,
    /// Há uma faixa carregada que ainda não terminou.
    active: bool,
    want_play: bool,
    /// A faixa atual chegou a tocar.
    played: bool,
    reported: Option<State>,
    volume: u8,
    rate: f32,
    eq: Glide,
    /// Depois de um salto a libVLC ainda informa a posição velha por um instante.
    seek: Option<(u64, Instant)>,
    last_poll: Instant,
}

/// Volume geral e faixas que o filtro deve ter. Na libVLC, 12 dB é o som original.
pub fn sound(eq: &Equalizer) -> Vec<f32> {
    let (preamp, bands) = if eq.enabled { (eq.preamp, eq.bands) } else { (12.0, Default::default()) };
    std::iter::once(preamp).chain(bands).collect()
}

impl<F: Fn(Event)> Worker<F> {
    fn new(vlc: std::rc::Rc<Vlc>, player: Player, on_event: F) -> Self {
        Self {
            vlc,
            player,
            on_event,
            id: 0,
            active: false,
            want_play: false,
            played: false,
            reported: None,
            volume: 100,
            rate: 1.0,
            eq: Glide::at(sound(&Equalizer::default())),
            seek: None,
            last_poll: Instant::now(),
        }
    }

    fn run(mut self, rx: &Receiver<Command>) {
        // O filtro fica sempre ligado: "desligado" é o som original (0 dB em tudo). Assim
        // ligar, desligar e trocar de ajuste nunca refaz os filtros no meio da música.
        self.player.set_equalizer(self.eq.now()[0], &self.eq.now()[1..]);
        loop {
            // Parado ou pausado a thread dorme de verdade: zero uso de CPU.
            let settled = self.reported == Some(State::Paused) && !self.want_play;
            let gliding = self.eq.moving();
            let command = if gliding || (self.active && !settled) {
                match rx.recv_timeout(if gliding { Duration::from_millis(STEP_MS) } else { TICK }) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => return,
                }
            };
            // Vários comandos juntos (arrastar o volume): aplica todos de uma vez.
            let mut next = command;
            while let Some(c) = next {
                self.apply(c);
                next = rx.try_recv().ok();
            }
            if self.eq.moving() {
                self.glide();
            }
            if !gliding || self.last_poll.elapsed() >= TICK {
                self.last_poll = Instant::now();
                self.poll();
            }
        }
    }

    fn glide(&mut self) {
        let sounding = self.active && self.want_play;
        while self.eq.moving() {
            self.eq.advance();
            if sounding {
                break; // um passo por vez, para o ouvido não notar
            }
        }
        let (preamp, bands) = (self.eq.now()[0], &self.eq.now()[1..]);
        // Sem o caminho suave, aplica do jeito comum, uma vez só, no fim.
        if !self.player.tune(preamp, bands) && !self.eq.moving() {
            self.player.set_equalizer(preamp, bands);
        }
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Load { id, uri, start_ms, play } => {
                self.id = id;
                self.reported = None;
                self.seek = None;
                self.active = false;
                self.want_play = play;
                match self.player.open(&uri, start_ms) {
                    Err(reason) => (self.on_event)(Event::Failed { id, reason }),
                    // Sem tocar, a mídia fica só preparada.
                    Ok(()) if play => self.start(),
                    Ok(()) => {
                        self.player.stop();
                    }
                }
            }
            Command::Play => {
                self.want_play = true;
                if self.active {
                    self.player.set_pause(false);
                } else if self.id != 0 {
                    self.start();
                }
            }
            Command::Pause => {
                self.want_play = false;
                if self.active {
                    self.player.set_pause(true);
                }
            }
            Command::Stop => {
                self.want_play = false;
                self.active = false;
                self.reported = None;
                self.player.stop();
            }
            Command::Seek(ms) => {
                if self.active {
                    self.player.set_time(ms);
                    self.seek = Some((ms, Instant::now()));
                }
            }
            Command::Volume(v) => {
                self.volume = v.min(100);
                self.player.set_volume(self.volume);
            }
            Command::Rate(r) => {
                self.rate = r.clamp(0.25, 4.0);
                self.player.set_rate(self.rate);
            }
            Command::Equalizer(eq) => self.eq.go(sound(&eq)),
        }
    }

    fn start(&mut self) {
        self.reported = None;
        self.played = false;
        if self.player.play() {
            self.active = true;
        } else {
            self.fail();
        }
    }

    fn fail(&mut self) {
        self.active = false;
        let reason = self.vlc.last_error().unwrap_or_else(|| "arquivo ausente ou formato não suportado".into());
        (self.on_event)(Event::Failed { id: self.id, reason });
    }

    fn poll(&mut self) {
        if !self.active {
            return;
        }
        let state = self.player.state();
        let changed = self.reported != Some(state);
        match state {
            State::Playing => {
                self.played = true;
                if changed {
                    // A saída de áudio só existe depois de começar a tocar.
                    self.player.set_volume(self.volume);
                    self.player.set_rate(self.rate);
                    // Pausa pedida enquanto o arquivo ainda abria.
                    if !self.want_play {
                        self.player.set_pause(true);
                        return;
                    }
                    (self.on_event)(Event::Playing { id: self.id });
                }
                self.position();
            }
            State::Paused => {
                if changed {
                    (self.on_event)(Event::Paused { id: self.id });
                    self.position();
                } else if self.seek.is_some() {
                    self.position();
                }
            }
            // A libVLC passa pelo erro rápido demais para ser visto aqui e cai em
            // "terminou". Fim sem nunca ter tido duração é falha ao abrir.
            State::Ended if !self.played && self.player.length() == 0 => self.fail(),
            State::Ended => {
                self.active = false;
                (self.on_event)(Event::Ended { id: self.id });
            }
            State::Error => self.fail(),
            State::Idle | State::Opening | State::Stopped => {}
        }
        self.reported = Some(state);
    }

    fn position(&mut self) {
        let mut ms = self.player.time();
        if let Some((target, at)) = self.seek {
            if ms.abs_diff(target) < 1500 || at.elapsed() > Duration::from_secs(1) {
                self.seek = None;
            } else {
                ms = target;
            }
        }
        (self.on_event)(Event::Position { id: self.id, ms, length_ms: self.player.length() });
    }
}
