//! Grava o som num arquivo enquanto o equalizador muda e procura estalos.
//! Sem a libVLC, ou sem o módulo que grava, é pulado.

use auralis_core::{eq, Equalizer};
use auralis_vlc::{Command, Engine, Event};
use std::sync::mpsc::channel;
use std::time::Duration;

const RATE: u32 = 44_100;

fn tone(path: &std::path::Path, seconds: u32) {
    let len = RATE * 2 * seconds;
    let mut f = b"RIFF".to_vec();
    f.extend((36 + len).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    f.extend(RATE.to_le_bytes());
    f.extend((RATE * 2).to_le_bytes());
    f.extend(b"\x02\0\x10\0data");
    f.extend(len.to_le_bytes());
    for i in 0..RATE * seconds {
        let v = (f64::from(i) * 220.0 * std::f64::consts::TAU / f64::from(RATE)).sin() * 3000.0;
        f.extend((v as i16).to_le_bytes());
    }
    std::fs::write(path, f).unwrap();
}

#[test]
fn changing_the_equalizer_does_not_click() {
    let base = std::env::temp_dir().join(format!("prelude-eq-{}", std::process::id()));
    let (song, out) = (base.with_extension("wav"), base.with_extension("saida.wav"));
    tone(&song, 6);
    std::env::set_var("AURALIS_VLC_ARGS", format!("--aout=afile|--audiofile-file={}", out.display()));
    let (tx, rx) = channel();
    let Ok(engine) = Engine::start(move |e| drop(tx.send(e))) else { return eprintln!("PULADO: sem a libVLC") };
    engine.send(Command::Load { id: 1, uri: song.to_string_lossy().into(), start_ms: 0, play: true });
    let mut turn = 0;
    let started = std::time::Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_secs(10)).expect("a música não terminou") {
            Event::Ended { .. } => break,
            Event::Position { ms, .. } if ms > 700 * (turn + 1) && turn < 6 => {
                let ready = &eq::READY[(turn as usize + 1) % 5];
                engine.send(Command::Equalizer(Equalizer {
                    enabled: turn % 3 != 2,
                    preamp: ready.preamp,
                    bands: ready.bands,
                    preset: ready.name.into(),
                }));
                turn += 1;
            }
            _ => {}
        }
    }
    eprintln!("{turn} trocas em {:?}", started.elapsed());
    drop(engine);
    let bytes = std::fs::read(&out).unwrap_or_default();
    let _ = (std::fs::remove_file(&song), std::fs::remove_file(&out));
    if bytes.len() < 1000 {
        return eprintln!("PULADO: esta libVLC não grava arquivos");
    }
    let float = bytes[20] == 3;
    let channels = usize::from(u16::from_le_bytes([bytes[22], bytes[23]]));
    let size = usize::from(u16::from_le_bytes([bytes[34], bytes[35]])) / 8;
    let at = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
    let wave: Vec<f32> = bytes[at..]
        .chunks_exact(size * channels)
        .map(|c| if float { f32::from_le_bytes([c[0], c[1], c[2], c[3]]) } else { f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0 })
        .collect();
    // Num tom puro a curva é suave: um estalo aparece como uma quina muito maior que ela.
    let bend = |w: &[f32]| (w[0] - 2.0 * w[1] + w[2]).abs();
    let peak = wave.iter().fold(0f32, |m, v| m.max(v.abs()));
    let worst = wave.windows(3).skip(2000).map(bend).fold(0f32, f32::max);
    let quiet = wave.windows(400).skip(5).step_by(400).filter(|w| w.iter().all(|v| v.abs() < peak * 0.02)).count();
    eprintln!("{} amostras, {quiet} buracos, pico {peak}, quina {:.1}%", wave.len(), 100.0 * worst / peak);
    assert_eq!(turn, 6);
    assert!(wave.len() >= (RATE * 6 - RATE / 5) as usize, "perdeu som: {}", wave.len());
    assert_eq!(quiet, 0, "silêncio no meio da música");
    assert!(worst < peak * 0.05, "estalo de {:.1}%", 100.0 * worst / peak);
}
