//! Fila de reprodução com aleatório e os 3 estados de repetição do design.

use crate::model::TrackId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    Off,
    #[default]
    All,
    One,
}

impl Repeat {
    /// Todas → apenas 1 → desativada → todas.
    pub fn cycle(self) -> Self {
        match self {
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
            Repeat::Off => Repeat::All,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    /// Ordem original, para restaurar ao desligar o aleatório.
    source: Vec<TrackId>,
    /// Ordem em que realmente toca.
    order: Vec<TrackId>,
    pos: usize,
    shuffle: bool,
    pub repeat: Repeat,
    seed: u64,
    /// Última remoção, para o "Desfazer". Não vai para o disco.
    #[serde(skip)]
    removed: Option<Removed>,
}

#[derive(Clone, Debug)]
struct Removed {
    id: TrackId,
    at: usize,
    source_at: Option<usize>,
}

impl Queue {
    pub fn items(&self) -> &[TrackId] {
        &self.order
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn current(&self) -> Option<TrackId> {
        self.order.get(self.pos).copied()
    }

    /// Troca a fila inteira e começa em `start`.
    pub fn replace(&mut self, tracks: Vec<TrackId>, start: usize) -> Option<TrackId> {
        self.removed = None;
        self.pos = start.min(tracks.len().saturating_sub(1));
        self.order.clone_from(&tracks);
        self.source = tracks;
        if self.shuffle {
            self.shuffle_rest();
        }
        self.current()
    }

    pub fn jump(&mut self, index: usize) -> Option<TrackId> {
        if index < self.order.len() {
            self.pos = index;
        }
        self.current()
    }

    pub fn play_next(&mut self, id: TrackId) {
        let at = (self.pos + 1).min(self.order.len());
        self.order.insert(at, id);
        self.source.push(id);
    }

    pub fn push(&mut self, id: TrackId) {
        self.order.push(id);
        self.source.push(id);
    }

    /// Remove um item. A faixa atual não pode ser removida: ela está tocando.
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.order.len() || index == self.pos {
            return false;
        }
        let id = self.order.remove(index);
        let source_at = self.source.iter().position(|t| *t == id);
        if let Some(i) = source_at {
            self.source.remove(i);
        }
        self.removed = Some(Removed { id, at: index, source_at });
        if index < self.pos {
            self.pos -= 1;
        }
        true
    }

    /// Põe de volta o último item removido. A música que toca não muda.
    pub fn undo_remove(&mut self) -> bool {
        let Some(Removed { id, at, source_at }) = self.removed.take() else { return false };
        let at = at.min(self.order.len());
        let was_empty = self.order.is_empty();
        self.order.insert(at, id);
        self.source.insert(source_at.unwrap_or(usize::MAX).min(self.source.len()), id);
        if at <= self.pos && !was_empty {
            self.pos += 1;
        }
        true
    }

    #[allow(clippy::should_implement_trait)] // "próxima" é o nome certo aqui
    /// Botão "próxima": sempre anda, mesmo em "repetir 1".
    pub fn next(&mut self) -> Option<TrackId> {
        if self.order.is_empty() {
            return None;
        }
        if self.pos + 1 < self.order.len() {
            self.pos += 1;
        } else if self.repeat == Repeat::Off {
            return None;
        } else {
            self.pos = 0;
        }
        self.current()
    }

    /// Botão "anterior".
    pub fn prev(&mut self) -> Option<TrackId> {
        if self.order.is_empty() {
            return None;
        }
        self.pos = match self.pos {
            0 if self.repeat == Repeat::Off => 0,
            0 => self.order.len() - 1,
            p => p - 1,
        };
        self.current()
    }

    /// A faixa terminou sozinha. `None` = a fila acabou.
    pub fn finished(&mut self) -> Option<TrackId> {
        if self.repeat == Repeat::One {
            self.current()
        } else {
            self.next()
        }
    }

    pub fn set_shuffle(&mut self, on: bool, seed: u64) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        self.removed = None; // a posição antiga não vale mais
        self.seed = seed;
        let current = self.current();
        if on {
            self.shuffle_rest();
        } else {
            self.order.clone_from(&self.source);
            self.pos = current
                .and_then(|c| self.order.iter().position(|t| *t == c))
                .unwrap_or(0);
        }
    }

    /// Tira da fila as faixas que sumiram da biblioteca.
    pub fn retain(&mut self, keep: impl Fn(TrackId) -> bool) {
        self.removed = None;
        let before = self.order[..self.pos.min(self.order.len())]
            .iter()
            .filter(|t| keep(**t))
            .count();
        self.order.retain(|t| keep(*t));
        self.source.retain(|t| keep(*t));
        self.pos = before.min(self.order.len().saturating_sub(1));
    }

    /// A atual vai para o começo e as outras são embaralhadas (Fisher–Yates).
    fn shuffle_rest(&mut self) {
        if self.order.len() < 2 {
            return;
        }
        self.order.swap(0, self.pos);
        self.pos = 0;
        for i in (2..self.order.len()).rev() {
            let j = 1 + (self.random() % i as u64) as usize;
            self.order.swap(i, j);
        }
    }

    /// SplitMix64: suficiente para embaralhar músicas, sem dependência extra.
    fn random(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(n: u64, start: usize) -> Queue {
        let mut q = Queue::default();
        q.replace((0..n).collect(), start);
        q
    }

    #[test]
    fn empty_queue_is_harmless() {
        let mut q = Queue::default();
        assert_eq!((q.next(), q.prev(), q.finished(), q.current()), (None, None, None, None));
        q.set_shuffle(true, 1);
        assert_eq!(q.replace(vec![], 9), None);
        assert!(!q.remove(0));
    }

    #[test]
    fn repeat_modes() {
        let mut q = queue(3, 2);
        assert_eq!(q.finished(), Some(0)); // todas: volta ao início
        q.jump(2);
        q.repeat = Repeat::One;
        assert_eq!(q.finished(), Some(2)); // 1: repete
        assert_eq!(q.next(), Some(0)); // mas o botão anda
        q.jump(2);
        q.repeat = Repeat::Off;
        assert_eq!(q.finished(), None);
        assert_eq!(q.current(), Some(2)); // continua mostrando a última
    }

    #[test]
    fn shuffle_keeps_current_and_restores_order() {
        let mut q = queue(50, 7);
        q.set_shuffle(true, 42);
        assert_eq!(q.current(), Some(7));
        assert_ne!(q.items(), (0..50).collect::<Vec<_>>());
        let mut sorted = q.items().to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..50).collect::<Vec<_>>()); // ninguém some nem repete
        let playing = q.next().unwrap();
        q.set_shuffle(false, 0);
        assert_eq!(q.items(), (0..50).collect::<Vec<_>>());
        assert_eq!(q.current(), Some(playing));
    }

    #[test]
    fn undo_puts_the_track_back() {
        for (index, playing) in [(0, 2), (4, 2), (1, 2)] {
            let mut q = queue(5, playing);
            assert!(q.remove(index));
            assert!(q.undo_remove());
            assert_eq!(q.items(), [0, 1, 2, 3, 4]);
            assert_eq!(q.current(), Some(playing as u64));
            assert!(!q.undo_remove()); // só uma vez
        }
        let mut q = queue(5, 0);
        q.remove(3);
        q.next();
        q.next(); // a fila andou antes de desfazer
        assert!(q.undo_remove());
        assert_eq!((q.items(), q.current()), (&[0, 1, 2, 3, 4][..], Some(2)));
        q.remove(0);
        q.replace(vec![7, 8], 0);
        assert!(!q.undo_remove()); // fila nova: não há o que desfazer
    }

    #[test]
    fn edits_keep_current_track() {
        let mut q = queue(5, 2);
        assert!(!q.remove(2));
        assert!(q.remove(0));
        assert_eq!(q.current(), Some(2));
        q.play_next(99);
        assert_eq!(q.next(), Some(99));
        q.retain(|t| t != 1 && t != 3);
        assert_eq!(q.current(), Some(99));
        q.retain(|_| false);
        assert_eq!(q.current(), None);
    }
}
