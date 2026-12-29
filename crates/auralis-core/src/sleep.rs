//! Temporizador para dormir: baixa o volume no fim, pausa e devolve o volume.

/// Nos últimos 20 segundos o som vai sumindo.
pub const FADE_MS: u64 = 20_000;

/// Opções oferecidas, em minutos.
pub const MINUTES: [u32; 3] = [15, 30, 60];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tick {
    /// Desligado.
    Off,
    /// Contando; multiplica o volume da pessoa por este valor (1 = volume dela).
    Gain(f32),
    /// Acabou agora: pausar e devolver o volume. Acontece uma vez só.
    Stop,
}

/// O tempo vem de fora (um relógio que nunca volta), para poder testar.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sleep {
    end: Option<u64>,
    minutes: u32,
}

impl Sleep {
    /// `minutes` 0 desliga. Escolher de novo recomeça a contagem.
    pub fn set(&mut self, minutes: u32, now_ms: u64) {
        self.minutes = minutes;
        self.end = (minutes > 0).then(|| now_ms + u64::from(minutes) * 60_000);
    }

    /// A opção escolhida; 0 = desligado.
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    pub fn left_ms(&self, now_ms: u64) -> Option<u64> {
        self.end.map(|end| end.saturating_sub(now_ms))
    }

    pub fn tick(&mut self, now_ms: u64) -> Tick {
        match self.left_ms(now_ms) {
            None => Tick::Off,
            Some(0) => {
                self.set(0, now_ms);
                Tick::Stop
            }
            Some(left) => Tick::Gain((left as f32 / FADE_MS as f32).min(1.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_stops_once_and_gives_the_volume_back() {
        let mut sleep = Sleep::default();
        assert_eq!(sleep.tick(5), Tick::Off);
        sleep.set(15, 1_000);
        let end = 1_000 + 15 * 60_000;
        assert_eq!((sleep.minutes(), sleep.left_ms(1_000)), (15, Some(15 * 60_000)));
        assert_eq!(sleep.tick(end - FADE_MS), Tick::Gain(1.0));
        assert_eq!(sleep.tick(end - FADE_MS / 2), Tick::Gain(0.5));
        assert!(matches!(sleep.tick(end - 100), Tick::Gain(g) if g < 0.01));
        // o PC dormiu e o relógio pulou: para do mesmo jeito
        assert_eq!(sleep.tick(end + 9_999), Tick::Stop);
        assert_eq!((sleep.tick(end + 10_000), sleep.minutes()), (Tick::Off, 0));
    }

    #[test]
    fn choosing_again_restarts_and_zero_turns_off() {
        let mut sleep = Sleep::default();
        sleep.set(30, 0);
        sleep.set(60, 10_000);
        assert_eq!(sleep.left_ms(10_000), Some(3_600_000));
        sleep.set(0, 20_000);
        assert_eq!(sleep.tick(99_999_999), Tick::Off);
    }
}
