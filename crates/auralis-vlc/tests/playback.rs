//! Testes com a libVLC de verdade. Tocam silêncio, então não fazem barulho.
//! Se a libVLC não estiver instalada, são pulados com aviso.

use auralis_core::Equalizer;
use auralis_vlc::{Command, Engine, Event};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

fn silence(name: &str, seconds: u32) -> PathBuf {
    let rate = 44_100u32;
    let len = rate * 2 * seconds;
    let mut f = b"RIFF".to_vec();
    f.extend((36 + len).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    f.extend(rate.to_le_bytes());
    f.extend((rate * 2).to_le_bytes());
    f.extend(b"\x02\0\x10\0data");
    f.extend(len.to_le_bytes());
    f.resize(f.len() + len as usize, 0);
    // acento no nome: o caminho precisa chegar em UTF-8 à libVLC
    let path = std::env::temp_dir().join(format!("auralis-canção-{}-{name}.wav", std::process::id()));
    std::fs::write(&path, f).unwrap();
    path
}

/// Um motor por vez, como no aplicativo: várias instâncias da libVLC abrindo e
/// fechando juntas no mesmo processo podem corromper a memória dela.
fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn engine() -> Option<(Engine, Receiver<Event>)> {
    let (tx, rx) = channel();
    match Engine::start(move |e| drop(tx.send(e))) {
        Ok(e) => Some((e, rx)),
        Err(e) => {
            eprintln!("PULADO: {e}");
            None
        }
    }
}

fn wait(rx: &Receiver<Event>, what: &str, ok: impl Fn(&Event) -> bool) -> Event {
    let limit = Instant::now() + Duration::from_secs(10);
    while let Ok(e) = rx.recv_timeout(limit.saturating_duration_since(Instant::now())) {
        if ok(&e) {
            return e;
        }
    }
    panic!("não aconteceu: {what}");
}

#[test]
fn plays_seeks_pauses_and_ends() {
    let _turn = alone();
    let Some((engine, rx)) = engine() else { return };
    assert_eq!(engine.info.frequencies.len(), 10);
    assert!(engine.info.presets.iter().any(|p| p.name == "Rock"), "{:?}", engine.info.presets);
    let file = silence("a", 6);

    engine.send(Command::Volume(40));
    engine.send(Command::Equalizer(Equalizer { enabled: true, preamp: 6.0, ..Default::default() }));
    engine.send(Command::Load { id: 7, uri: file.to_string_lossy().into(), start_ms: 0, play: true });
    wait(&rx, "tocar", |e| *e == Event::Playing { id: 7 });
    wait(&rx, "duração", |e| matches!(e, Event::Position { length_ms: 5900..=6100, .. }));
    engine.send(Command::Pause);
    wait(&rx, "pausar", |e| *e == Event::Paused { id: 7 });
    engine.send(Command::Seek(5000));
    engine.send(Command::Play);
    wait(&rx, "posição após salto", |e| matches!(e, Event::Position { ms: 4500.., .. }));
    wait(&rx, "terminar", |e| *e == Event::Ended { id: 7 });

    // pode tocar outra vez depois de terminar, começando do meio
    engine.send(Command::Load { id: 8, uri: file.to_string_lossy().into(), start_ms: 3000, play: true });
    wait(&rx, "retomar do meio", |e| matches!(e, Event::Position { id: 8, ms: 2900.., .. }));
    drop(engine);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn missing_file_reports_failure() {
    let _turn = alone();
    let Some((engine, rx)) = engine() else { return };
    let uri = std::env::temp_dir().join("auralis-nao-existe.mp3").to_string_lossy().into_owned();
    engine.send(Command::Load { id: 1, uri, start_ms: 0, play: true });
    wait(&rx, "avisar da falha", |e| matches!(e, Event::Failed { id: 1, .. }));
}

/// Troca de faixa e encerramento repetidos: pega uso após liberação e travas.
#[test]
fn survives_rapid_changes_and_restarts() {
    let _turn = alone();
    let file = silence("c", 3);
    for round in 0..4 {
        let Some((engine, rx)) = engine() else { return };
        for id in 1..=15 {
            engine.send(Command::Load { id, uri: file.to_string_lossy().into(), start_ms: 0, play: true });
            if id % 3 == 0 {
                engine.send(Command::Seek(1000));
                engine.send(Command::Pause);
                engine.send(Command::Play);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        if round % 2 == 0 {
            wait(&rx, "última faixa tocar", |e| *e == Event::Playing { id: 15 });
        }
        drop(engine); // às vezes no meio da abertura do arquivo
    }
    std::fs::remove_file(file).unwrap();
}
