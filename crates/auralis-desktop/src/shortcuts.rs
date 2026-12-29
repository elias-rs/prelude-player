//! Atalhos do teclado. Esta lista é a única: alimenta o tratamento das teclas,
//! a tela de Ajustes e as dicas dos botões.

use slint::platform::Key;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Toggle,
    Next,
    Prev,
    Skip(i32),
    Restart,
    Shuffle,
    Repeat,
    Favorite,
    Volume(i32),
    Mute,
    Rate(i32),
    Playing,
    Search,
    Lyrics,
    Queue,
    Eq,
    NewPlaylist,
    Mini,
    Fullscreen,
    Help,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    Play,
    Sound,
    Screens,
}

pub struct Shortcut {
    /// Nome gravado nos ajustes: não mudar.
    pub id: &'static str,
    pub action: Action,
    pub group: Group,
    pub name: &'static str,
    pub keys: &'static str,
}

const fn item(group: Group, id: &'static str, action: Action, name: &'static str, keys: &'static str) -> Shortcut {
    Shortcut { id, action, group, name, keys }
}

pub const ALL: [Shortcut; 26] = [
    item(Group::Play, "tocar", Action::Toggle, "Tocar ou pausar", "Espaço"),
    item(Group::Play, "prox", Action::Next, "Próxima música", "Ctrl+→"),
    item(Group::Play, "ant", Action::Prev, "Música anterior", "Ctrl+←"),
    item(Group::Play, "mais5", Action::Skip(5), "Avançar 5 segundos", "→"),
    item(Group::Play, "menos5", Action::Skip(-5), "Voltar 5 segundos", "←"),
    item(Group::Play, "mais30", Action::Skip(30), "Avançar 30 segundos", "Shift+→"),
    item(Group::Play, "menos30", Action::Skip(-30), "Voltar 30 segundos", "Shift+←"),
    item(Group::Play, "inicio", Action::Restart, "Recomeçar a música", "Home"),
    item(Group::Play, "mistura", Action::Shuffle, "Aleatório", "S"),
    item(Group::Play, "repete", Action::Repeat, "Repetir", "R"),
    item(Group::Play, "fav", Action::Favorite, "Favoritar", "F"),
    item(Group::Sound, "volmais", Action::Volume(5), "Aumentar o volume", "Ctrl+↑"),
    item(Group::Sound, "volmenos", Action::Volume(-5), "Diminuir o volume", "Ctrl+↓"),
    item(Group::Sound, "mudo", Action::Mute, "Silenciar", "M"),
    item(Group::Sound, "velmais", Action::Rate(1), "Mais rápido", "Ctrl+."),
    item(Group::Sound, "velmenos", Action::Rate(-1), "Mais devagar", "Ctrl+,"),
    item(Group::Screens, "tocando", Action::Playing, "Tocando agora", "Ctrl+T"),
    item(Group::Screens, "busca", Action::Search, "Buscar", "Ctrl+F"),
    item(Group::Screens, "letra", Action::Lyrics, "Letra", "L"),
    item(Group::Screens, "fila", Action::Queue, "Fila", "Q"),
    item(Group::Screens, "eq", Action::Eq, "Equalizador", "E"),
    item(Group::Screens, "novapl", Action::NewPlaylist, "Nova playlist", "Ctrl+N"),
    item(Group::Screens, "mini", Action::Mini, "Modo mini", "Ctrl+M"),
    item(Group::Screens, "cheia", Action::Fullscreen, "Tela cheia", "F11"),
    item(Group::Screens, "ajuda", Action::Help, "Ver os atalhos", "F1"),
    item(Group::Screens, "fechar", Action::Close, "Fechar ou voltar", "Esc"),
];

/// Só o que a pessoa mudou: ação → tecla ("" = sem atalho).
pub type Changes = BTreeMap<String, String>;

/// Teclas em uso agora.
#[derive(Default)]
pub struct Keymap {
    by_keys: HashMap<String, Action>,
}

impl Keymap {
    pub fn new(changes: &Changes) -> Self {
        let by_keys = ALL.iter().map(|s| (keys_of(s, changes), s.action)).filter(|(k, _)| !k.is_empty());
        Self { by_keys: by_keys.map(|(k, a)| (k.to_owned(), a)).collect() }
    }

    /// A ação desta tecla. Com o cursor em um campo de texto só valem Esc, as
    /// teclas F e as combinações com Ctrl que não editam texto.
    pub fn action(&self, press: &Press, typing: bool) -> Option<Action> {
        if typing && !press.safe_while_typing() {
            return None;
        }
        self.by_keys.get(&press.name()).copied()
    }
}

pub fn keys_of<'a>(shortcut: &Shortcut, changes: &'a Changes) -> &'a str {
    changes.get(shortcut.id).map_or(shortcut.keys, String::as_str)
}

pub fn find(id: &str) -> Option<&'static Shortcut> {
    ALL.iter().find(|s| s.id == id)
}

/// Troca a tecla de uma ação. Devolve o nome da ação que ficou sem atalho, se
/// a combinação já tinha dono.
pub fn assign(changes: &mut Changes, id: &str, keys: &str) -> Option<&'static str> {
    let shortcut = find(id)?;
    let owner = ALL.iter().find(|s| s.id != id && keys_of(s, changes) == keys);
    if let Some(owner) = owner {
        changes.insert(owner.id.to_owned(), String::new());
    }
    if shortcut.keys == keys {
        changes.remove(id);
    } else {
        changes.insert(id.to_owned(), keys.to_owned());
    }
    owner.map(|s| s.name)
}

/// Uma tecla apertada, com os modificadores.
pub struct Press {
    key: String,
    ctrl: bool,
    shift: bool,
    alt: bool,
}

impl Press {
    /// `None` para teclas que não servem de atalho (só Shift, Tab, Enter…).
    pub fn new(text: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Self> {
        let c = text.chars().next()?;
        let named = [
            (Key::RightArrow, "→"),
            (Key::LeftArrow, "←"),
            (Key::UpArrow, "↑"),
            (Key::DownArrow, "↓"),
            (Key::Home, "Home"),
            (Key::End, "End"),
            (Key::PageUp, "PageUp"),
            (Key::PageDown, "PageDown"),
            (Key::Insert, "Insert"),
            (Key::Delete, "Delete"),
            (Key::Escape, "Esc"),
            (Key::Space, "Espaço"),
            (Key::F1, "F1"),
            (Key::F2, "F2"),
            (Key::F3, "F3"),
            (Key::F4, "F4"),
            (Key::F5, "F5"),
            (Key::F6, "F6"),
            (Key::F7, "F7"),
            (Key::F8, "F8"),
            (Key::F9, "F9"),
            (Key::F10, "F10"),
            (Key::F11, "F11"),
            (Key::F12, "F12"),
        ]
        .into_iter()
        .find(|(k, _)| char::from(*k) == c)
        .map(|(_, name)| name.to_owned());
        let key = match named {
            Some(name) => name,
            // Controles e a faixa onde o Slint guarda as teclas especiais.
            None if c.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&c) => return None,
            None => text.to_uppercase(),
        };
        Some(Self { key, ctrl, shift, alt })
    }

    pub fn name(&self) -> String {
        let mut out = String::new();
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                out.push_str(name);
            }
        }
        out + &self.key
    }

    fn safe_while_typing(&self) -> bool {
        let function = self.key.len() > 1 && self.key.starts_with('F') && self.key[1..].parse::<u8>().is_ok();
        let edits = matches!(
            self.key.as_str(),
            "A" | "C" | "V" | "X" | "Z" | "Y" | "→" | "←" | "↑" | "↓" | "Home" | "End" | "Insert" | "Delete" | "Espaço"
        );
        // Ctrl+Alt é o AltGr de muitos teclados: escreve @, €, ª…
        self.key == "Esc" || function || (self.ctrl && !self.alt && !edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str, ctrl: bool, shift: bool) -> Press {
        Press::new(text, ctrl, shift, false).unwrap()
    }
    fn key(k: Key) -> String {
        char::from(k).to_string()
    }

    #[test]
    fn every_action_starts_with_its_own_key() {
        let map = Keymap::new(&Changes::new());
        assert_eq!(map.by_keys.len(), ALL.len());
        assert_eq!(map.action(&press(" ", false, false), false), Some(Action::Toggle));
        assert_eq!(map.action(&press("s", false, false), false), Some(Action::Shuffle));
        assert_eq!(map.action(&press(&key(Key::RightArrow), true, false), false), Some(Action::Next));
        assert_eq!(map.action(&press(&key(Key::LeftArrow), false, true), false), Some(Action::Skip(-30)));
        // as setas sem Ctrl são das listas
        assert_eq!(map.action(&press(&key(Key::UpArrow), false, false), false), None);
        assert!(Press::new(&key(Key::Tab), false, false, false).is_none());
        assert!(Press::new(&key(Key::Shift), false, true, false).is_none());
    }

    #[test]
    fn nothing_fires_while_typing_except_what_never_edits() {
        let map = Keymap::new(&Changes::new());
        for text in [" ", "s", "f", "l", "m", "q", "e", "r"] {
            assert_eq!(map.action(&press(text, false, false), true), None, "{text}");
        }
        for k in [Key::LeftArrow, Key::RightArrow, Key::Home, Key::UpArrow] {
            assert_eq!(map.action(&press(&key(k), false, false), true), None);
            assert_eq!(map.action(&press(&key(k), true, false), true), None);
        }
        assert_eq!(map.action(&press("f", true, false), true), Some(Action::Search));
        assert_eq!(map.action(&press(&key(Key::Escape), false, false), true), Some(Action::Close));
        assert_eq!(map.action(&press(&key(Key::F1), false, false), true), Some(Action::Help));
        // Ctrl+V trocado para uma ação continua colando no campo
        let map = Keymap::new(&Changes::from([("mudo".to_owned(), "Ctrl+V".to_owned())]));
        assert_eq!(map.action(&press("v", true, false), true), None);
        assert_eq!(map.action(&press("v", true, false), false), Some(Action::Mute));
        let altgr = Press::new("q", true, false, true).unwrap();
        assert!(!altgr.safe_while_typing());
    }

    #[test]
    fn a_taken_key_changes_owner_and_says_who_lost_it() {
        let mut changes = Changes::new();
        assert_eq!(assign(&mut changes, "mudo", "S"), Some("Aleatório"));
        let map = Keymap::new(&changes);
        assert_eq!(map.action(&press("s", false, false), false), Some(Action::Mute));
        assert_eq!(map.action(&press("m", false, false), false), None);
        assert_eq!(assign(&mut changes, "mudo", "M"), None);
        assert_eq!(assign(&mut changes, "mistura", "S"), None);
        assert!(changes.is_empty(), "de volta ao padrão não sobra nada gravado");
    }
}
