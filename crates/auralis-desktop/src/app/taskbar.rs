//! O que o mod do Windhawk precisa saber do Prelude. O resto ele lê do painel
//! de mídia do Windows. Sem o Windhawk instalado, nada disto roda.

use super::{with, State};
use crate::media_keys::native_window;
use crate::native;
use crate::ui::App;

const MOD: &str = include_str!("../../../../windhawk/prelude-taskbar.wh.cpp");

pub(super) fn connect(app: &App<'_>) {
    app.on_toggle_taskbar(|| {
        with(|s| {
            s.settings.taskbar = !s.settings.taskbar;
            s.show_taskbar_option();
            s.tell_taskbar();
            s.save_later();
        });
    });
    app.on_open_windhawk_site(|| native::open_site("https://windhawk.net"));
    app.on_copy_mod(|| {
        with(|s| {
            let copied = native_window(&s.ui).is_some_and(|w| native::copy_text(w, MOD));
            s.notify(if copied { "Mod copiado. Agora abra o Windhawk" } else { "Não deu para copiar. Tente de novo" });
        });
    });
}

impl State {
    pub(super) fn show_taskbar_option(&self) {
        self.api().set_windhawk(native::windhawk_installed());
        self.api().set_taskbar(self.settings.taskbar);
    }

    pub(super) fn tell_taskbar(&self) {
        let Some(track) = &self.current else { return };
        if !native::windhawk_installed() {
            return;
        }
        let tones = track.tones().map(|c| format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2)).join(",");
        let text = format!("mostrar={} tons={tones}\n", u8::from(self.settings.taskbar));
        // Se falhar, o mod só fica com as cores da música anterior.
        let _ = std::fs::write(&self.paths.taskbar, text);
    }
}
