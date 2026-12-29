//! Temporizador para dormir. As contas ficam em `auralis_core::sleep`.

use super::{with, State};
use crate::ui::App;
use auralis_core::sleep::{Sleep, Tick};
use slint::{Timer, TimerMode};
use std::time::{Duration, Instant};

pub(super) struct Night {
    sleep: Sleep,
    since: Instant,
    clock: Timer,
    /// Multiplica o volume da pessoa; 1 = sem mudança.
    pub gain: f32,
}

impl Default for Night {
    fn default() -> Self {
        Self { sleep: Sleep::default(), since: Instant::now(), clock: Timer::default(), gain: 1.0 }
    }
}

impl Night {
    fn now(&self) -> u64 {
        // Na versão de teste o relógio corre 40 vezes mais rápido, para ver o fim
        let speed = if cfg!(feature = "foto") { 40 } else { 1 };
        self.since.elapsed().as_millis() as u64 * speed
    }
}

pub(super) fn connect(app: &App<'_>) {
    app.on_set_sleep(|minutes| with(move |s| s.set_sleep(minutes.max(0) as u32)));
}

impl State {
    fn set_sleep(&mut self, minutes: u32) {
        let now = self.night.now();
        self.night.sleep.set(minutes, now);
        self.night.clock.start(TimerMode::Repeated, Duration::from_millis(500), || with(State::sleep_tick));
        self.sleep_tick();
    }

    fn sleep_tick(&mut self) {
        let now = self.night.now();
        let tick = self.night.sleep.tick(now);
        if tick == Tick::Stop && self.playing {
            self.toggle(); // pausa antes de devolver o volume
        }
        let gain = if let Tick::Gain(g) = tick { g } else { 1.0 };
        if gain != self.night.gain {
            self.night.gain = gain;
            self.apply_volume();
        }
        if !matches!(tick, Tick::Gain(_)) {
            self.night.clock.stop();
        }
        let left = self.night.sleep.left_ms(now).unwrap_or(0).div_ceil(60_000);
        self.api().set_sleep_minutes(self.night.sleep.minutes() as i32);
        self.api().set_sleep_left(left as i32);
    }
}
