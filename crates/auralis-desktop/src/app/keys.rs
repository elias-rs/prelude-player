//! Atalhos: a tecla apertada vira ação, e a tela para trocá-los.

use super::{post, with, State, Undo};
use crate::media_keys::native_window;
use crate::native::{self, Ask};
use crate::shortcuts::{self, Action, Changes, Group, Keymap, Press};
use crate::ui::{App, Face, KeyGroup, KeyRow, KeyTips, View};
use slint::{Global, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

thread_local! {
    /// Fora do `State` porque a resposta "era um atalho?" precisa sair na hora.
    static KEYS: RefCell<Keymap> = RefCell::default();
}

pub(super) fn connect(app: &App<'_>) {
    let weak = app.as_weak();
    app.on_key(move |text, ctrl, shift, alt, repeat| {
        let typing = weak.upgrade().is_some_and(|app| app.get_from_text());
        let Some(press) = Press::new(&text, ctrl, shift, alt) else { return false };
        let Some(action) = KEYS.with_borrow(|k| k.action(&press, typing)) else { return false };
        // Segurar a tecla só repete o que é aos poucos.
        if !repeat || matches!(action, Action::Skip(_) | Action::Volume(_)) {
            with(move |s| s.act(action));
        }
        true
    });
    app.on_record_key(|text, ctrl, shift, alt| {
        if let Some(press) = Press::new(&text, ctrl, shift, alt) {
            with(move |s| s.record(&press.name()));
        }
    });
    app.on_reset_keys(|| {
        with(|s| {
            let before = std::mem::take(&mut s.settings.shortcuts);
            s.keys_changed(before, "Atalhos restaurados");
        });
    });
    app.on_toggle_global_keys(|| {
        with(|s| {
            s.settings.global_keys = !s.settings.global_keys;
            s.api().set_global_keys(s.settings.global_keys);
            s.apply_global_keys();
            s.save_later();
        });
    });
}

impl State {
    fn act(&mut self, action: Action) {
        let app = self.api();
        match action {
            Action::Toggle => self.toggle(),
            Action::Next => self.next(),
            Action::Prev => self.prev(),
            Action::Skip(seconds) => self.skip(seconds),
            Action::Restart => self.seek(0),
            Action::Shuffle => self.toggle_shuffle(),
            Action::Repeat => self.set_repeat(self.settings.queue.repeat.cycle()),
            Action::Favorite => self.favorite_current(),
            Action::Volume(step) => self.set_volume(self.settings.volume + step as f32 / 100.0),
            Action::Mute => self.toggle_mute(),
            Action::Rate(step) => {
                self.set_rate((self.settings.rate + step as f32 * 0.25).clamp(0.5, 2.0));
                let rate = format!("Velocidade {}×", self.settings.rate).replace('.', ",");
                self.notify(&rate);
            }
            Action::Playing if app.get_view() == View::Player => self.open_view(View::Library),
            Action::Playing => self.open_view(View::Player),
            Action::Search => self.open_view(View::Search),
            Action::Lyrics => app.invoke_toggle_face(Face::Lyrics),
            Action::Queue => app.invoke_toggle_face(Face::Queue),
            Action::Eq => app.invoke_toggle_face(Face::Eq),
            Action::NewPlaylist => app.invoke_edit_new(),
            Action::Mini => self.set_mini(!app.get_mini()),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::Help => {
                let open = app.get_view() == View::Settings && app.get_keys_open();
                self.open_view(View::Settings);
                self.api().set_keys_open(!open);
            }
            Action::Close => self.ui.invoke_close_one(),
        }
    }

    fn record(&mut self, keys: &str) {
        let id = self.api().get_recording();
        self.api().set_recording("".into());
        if keys == "Esc" && id != "fechar" {
            return;
        }
        let before = self.settings.shortcuts.clone();
        let message = match shortcuts::assign(&mut self.settings.shortcuts, &id, keys) {
            Some(owner) => format!("{keys} era de “{owner}”, que ficou sem atalho"),
            None => "Atalho trocado".to_owned(),
        };
        if self.settings.shortcuts != before {
            self.keys_changed(before, &message);
        }
    }

    fn keys_changed(&mut self, before: Changes, message: &str) {
        self.apply_keys();
        self.save_later();
        self.undo = Undo::Keys(before);
        self.notify_with(message, "Desfazer");
    }

    /// Leva os atalhos para o teclado, as dicas e a tela de Ajustes.
    pub(super) fn apply_keys(&self) {
        let changes = &self.settings.shortcuts;
        KEYS.set(Keymap::new(changes));
        let tip = |id: &str| -> SharedString {
            match shortcuts::find(id).map(|s| shortcuts::keys_of(s, changes)) {
                Some(keys) if !keys.is_empty() => format!(" ({keys})").into(),
                _ => SharedString::new(),
            }
        };
        let app = self.api();
        app.set_tips(KeyTips {
            play: tip("tocar"),
            next: tip("prox"),
            prev: tip("ant"),
            shuffle: tip("mistura"),
            repeat: tip("repete"),
            favorite: tip("fav"),
            mute: tip("mudo"),
            lyrics: tip("letra"),
            queue: tip("fila"),
            eq: tip("eq"),
            mini: tip("mini"),
            fullscreen: tip("cheia"),
        });
        let groups = [(Group::Play, "Tocar"), (Group::Sound, "Som"), (Group::Screens, "Telas")];
        let groups = groups.map(|(group, name)| {
            let rows = shortcuts::ALL.iter().filter(|s| s.group == group).map(|s| {
                let keys = shortcuts::keys_of(s, changes);
                let caps = keys.split('+').filter(|k| !k.is_empty()).map(SharedString::from);
                KeyRow {
                    id: s.id.into(),
                    name: s.name.into(),
                    caps: ModelRc::new(caps.collect::<VecModel<_>>()),
                    spoken: if keys.is_empty() { "sem atalho" } else { keys }.into(),
                }
            });
            KeyGroup { name: name.into(), rows: ModelRc::new(rows.collect::<VecModel<_>>()) }
        });
        app.set_key_groups(ModelRc::new(VecModel::from_iter(groups)));
    }

    /// Botões da miniatura na barra de tarefas e atalhos globais (Windows).
    pub(super) fn listen_to_windows(&mut self) {
        if let Some(window) = native_window(&self.ui) {
            // Adiado: o aviso chega no meio do tratamento de mensagens da janela.
            native::listen(window, |ask| post(move |s| s.asked(ask)));
            native::thumb_playing(window, self.playing);
            self.panel = native::MediaPanel::new(window, |ask| post(move |s| s.asked(ask)));
            self.show_panel();
            if self.settings.global_keys {
                self.apply_global_keys();
            }
        }
    }

    fn asked(&mut self, ask: Ask) {
        self.act(match ask {
            Ask::Shuffle(on) => {
                self.set_shuffle(on);
                return self.refresh_queue();
            }
            Ask::Repeat(repeat) => return self.set_repeat(repeat),
            Ask::Toggle => Action::Toggle,
            Ask::Next => Action::Next,
            Ask::Prev => Action::Prev,
            Ask::Louder => Action::Volume(5),
            Ask::Quieter => Action::Volume(-5),
        });
    }

    fn apply_global_keys(&mut self) {
        let Some(window) = native_window(&self.ui) else { return };
        let taken = native::global_keys(window, self.settings.global_keys);
        if !taken.is_empty() {
            self.notify(&format!("Outro programa já usa {}", taken.join(", ")));
        }
    }
}
