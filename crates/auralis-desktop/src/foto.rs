//! Só na versão de testes: quando surge `foto.txt` na pasta de dados, grava no
//! caminho escrito nele a imagem da janela e apaga o pedido. Uma linha como
//! `teclas: Ctrl+→` aperta essa combinação na própria janela.

use slint::{ComponentHandle, Timer, TimerMode};
use slint::platform::{Key, WindowEvent};
use std::path::PathBuf;
use std::time::Duration;

pub fn watch(ui: &crate::ui::AppWindow) -> Timer {
    let ui = ui.as_weak();
    let ask = PathBuf::from(std::env::var_os("AURALIS_DATA").unwrap_or_default()).join("foto.txt");
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(60), move || {
        let (Ok(to), Some(ui)) = (std::fs::read_to_string(&ask), ui.upgrade()) else { return };
        if let Some(keys) = to.trim().strip_prefix("teclas:") {
            let _ = std::fs::remove_file(&ask);
            for combo in keys.split_whitespace() {
                press(&ui, combo);
            }
            return;
        }
        match ui.window().take_snapshot() {
            Ok(px) => {
                let saved = image::save_buffer(to.trim(), px.as_bytes(), px.width(), px.height(), image::ColorType::Rgba8);
                if let Err(e) = saved {
                    eprintln!("foto: {e}");
                }
            }
            Err(e) => eprintln!("foto: {e}"),
        }
        let _ = std::fs::remove_file(&ask);
    });
    timer
}

fn press(ui: &crate::ui::AppWindow, combo: &str) {
    let texts: Vec<slint::SharedString> = combo
        .split('+')
        .map(|k| match k {
            "Ctrl" => Key::Control.into(),
            "Shift" => Key::Shift.into(),
            "Alt" => Key::Alt.into(),
            "→" => Key::RightArrow.into(),
            "←" => Key::LeftArrow.into(),
            "↑" => Key::UpArrow.into(),
            "↓" => Key::DownArrow.into(),
            "Home" => Key::Home.into(),
            "Esc" => Key::Escape.into(),
            "Tab" => Key::Tab.into(),
            "Enter" => Key::Return.into(),
            "Espaço" => " ".into(),
            "F1" => Key::F1.into(),
            other => other.into(),
        })
        .collect();
    for text in &texts {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    }
    for text in texts.iter().rev() {
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
    }
}
