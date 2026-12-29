//! Compara nomes de músicas, álbuns e artistas que cada lugar escreve de um jeito.
//!
//! "(Remastered 2009)" é a mesma gravação; "(Ao Vivo)" não é. O primeiro sai do
//! nome, o segundo vira uma marca que precisa combinar.

use crate::text::fold;

#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    /// Sem enfeites e sem as marcas.
    pub base: String,
    /// Sem enfeites, ainda com as marcas: "Layla (Acoustic)".
    pub shown: String,
    marks: Vec<String>,
}

/// O que torna a gravação outra: palavras procuradas → marca.
const MARKS: &[(&str, &[&str])] = &[
    ("ao vivo", &["live", "ao vivo", "en vivo", "en directo"]),
    ("acustico", &["acoustic", "acustico", "acustica", "unplugged"]),
    ("karaoke", &["karaoke", "playback", "backing track"]),
    ("instrumental", &["instrumental"]),
    ("a cappella", &["a cappella", "acappella", "acapella"]),
    ("demo", &["demo"]),
    ("cover", &["cover"]),
    ("acelerada", &["sped up", "speed up", "nightcore"]),
    ("lenta", &["slowed"]),
    ("curta", &["radio edit", "edit"]),
];
/// Cada remix é uma gravação: a marca leva o nome inteiro.
const REMIX: &[&str] = &["remix", "rmx", "mix", "mashup"];
/// O que não muda a gravação.
const NOISE: &[&str] = &[
    "remaster", "remastered", "remasterizado", "remasterizada", "deluxe", "edition", "edicao", "bonus", "expanded", "explicit",
    "anniversary", "aniversario", "single version", "album version", "original version", "versao original", "feat", "ft", "part",
    "participacao", "official", "oficial", "lyric", "lyrics", "visualizer", "disc", "disco", "cd",
];

/// Palavras separadas por um espaço, com um em cada ponta.
fn words(s: &str) -> String {
    let mut out = String::from(" ");
    for w in fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        out += w;
        out.push(' ');
    }
    out
}

fn has(words: &str, any: &[&str]) -> bool {
    any.iter().any(|w| words.contains(&format!(" {w} ")))
}

enum Extra {
    Marks(Vec<String>),
    Noise,
}

fn extra(inside: &str) -> Option<Extra> {
    let words = words(inside);
    let mut marks: Vec<String> = MARKS.iter().filter(|(_, any)| has(&words, any)).map(|(m, _)| (*m).to_owned()).collect();
    if has(&words, REMIX) {
        marks.push(letters(inside));
    }
    if !marks.is_empty() {
        return Some(Extra::Marks(marks));
    }
    has(&words, NOISE).then_some(Extra::Noise)
}

impl Name {
    pub fn new(name: &str) -> Self {
        let mut base = name.trim();
        let (mut marks, mut tail) = (Vec::new(), Vec::new());
        loop {
            // o último "(…)", "[…]" ou " - …"
            let bracket = base.rfind(['(', '[']).filter(|_| base.ends_with([')', ']']));
            let dash = || base.rfind(" - ").filter(|i| !base[*i..].contains([')', ']']));
            let Some(at) = bracket.or_else(dash).filter(|i| *i > 0) else { break };
            match extra(&base[at..]) {
                Some(Extra::Marks(m)) => {
                    marks.extend(m);
                    tail.push(base[at..].trim());
                }
                Some(Extra::Noise) => {}
                None => break,
            }
            base = base[..at].trim_end();
        }
        // "Nome feat. Fulano", sem parênteses (os bytes não mudam em ASCII minúsculo)
        let low = base.to_ascii_lowercase();
        if let Some(at) = [" feat. ", " feat ", " ft. "].iter().filter_map(|m| low.find(m)).filter(|i| *i > 0).min() {
            base = base[..at].trim_end();
        }
        marks.sort();
        marks.dedup();
        let shown = tail.iter().rev().fold(base.to_owned(), |all, t| all + " " + t);
        Self { base: base.to_owned(), shown, marks }
    }

    /// Nomes de arquivos costumam começar com o número da faixa: "03 - Aquarela".
    pub fn song(title: &str) -> Self {
        Self::new(without_number(title))
    }

    pub fn is_empty(&self) -> bool {
        letters(&self.base).is_empty()
    }

    /// Mesmo nome e mesma gravação.
    pub fn same(&self, other: &Self) -> bool {
        self.same_base(other) && self.marks == other.marks
    }

    /// Como `same`, para músicas: a marca pode estar escrita só no nome do disco.
    pub fn same_song(&self, disc: &Self, other: &Self, other_disc: &Self) -> bool {
        let within = |a: &Self, b: &Self, disc: &Self| a.marks.iter().all(|m| b.marks.contains(m) || disc.marks.contains(m));
        self.same_base(other) && within(self, other, other_disc) && within(other, self, disc)
    }

    fn same_base(&self, other: &Self) -> bool {
        letters(&self.base) == letters(&other.base)
    }
}

/// "03 - Aquarela" → "Aquarela".
pub fn without_number(title: &str) -> &str {
    let title = title.trim();
    let digits = title.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=3).contains(&digits) {
        return title;
    }
    let rest = &title[digits..];
    let after = rest.trim_start().trim_start_matches(['-', '.', ')', '_', '–']);
    // "7 rings" é o nome; "07 Rings", "7. Rings" e "7 - Rings" têm número de faixa.
    let marked = after.len() < rest.trim_start().len() || title.starts_with('0');
    let name = after.trim_start();
    let apart = after.starts_with(char::is_whitespace) || rest.starts_with(char::is_whitespace);
    if marked && apart && !letters(name).is_empty() { name } else { title }
}

const JOINTS: &[&str] = &[";", ",", "/", "&", " feat. ", " feat ", " ft. ", " e ", " y ", " and ", " x ", " with ", " com ", " vs. ", " vs "];

fn without_the(name: &str) -> &str {
    name.get(..4).filter(|t| t.eq_ignore_ascii_case("the ")).map_or(name, |_| &name[4..])
}

/// Cada pessoa ou banda de "Queen & David Bowie", na ordem.
fn people(artist: &str) -> Vec<&str> {
    let low = artist.to_ascii_lowercase();
    let mut cuts: Vec<(usize, usize)> = JOINTS.iter().flat_map(|j| low.match_indices(j).map(|(i, j)| (i, j.len()))).collect();
    cuts.sort_unstable();
    let (mut from, mut all) = (0, Vec::new());
    for (at, len) in cuts {
        if at >= from {
            all.push(&artist[from..at]);
            from = at + len;
        }
    }
    all.push(&artist[from..]);
    all.into_iter().map(str::trim).filter(|p| !letters(p).is_empty()).collect()
}

/// O primeiro nome, sem "The": serve para uma busca mais aberta.
pub fn main_artist(artist: &str) -> &str {
    without_the(people(artist).first().copied().unwrap_or(artist.trim()))
}

/// Têm alguém em comum: "Queen & David Bowie" e "Queen", "The Beatles" e "Beatles".
pub fn same_artist(a: &str, b: &str) -> bool {
    let all = |s: &str| {
        let mut all = vec![artist_key(s)];
        all.extend(people(s).into_iter().map(artist_key));
        all.retain(|k| !k.is_empty());
        all
    };
    let b = all(b);
    all(a).iter().any(|k| b.contains(k))
}

pub fn artist_key(artist: &str) -> String {
    letters(without_the(artist.trim()))
}

/// Só letras e números, para comparar nomes escritos com pontuação diferente.
pub fn letters(s: &str) -> String {
    fold(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_goes_and_other_recordings_stay() {
        for (name, base, shown) in [
            ("Yesterday - Remastered 2009", "Yesterday", "Yesterday"),
            ("Canção (feat. Ana) [Remix]", "Canção", "Canção [Remix]"),
            ("Layla (Acoustic) [Live]", "Layla", "Layla (Acoustic) [Live]"),
            ("Shape of You [Official Video]", "Shape of You", "Shape of You"),
            ("Don't You (Forget About Me)", "Don't You (Forget About Me)", "Don't You (Forget About Me)"),
            ("Alive", "Alive", "Alive"),
            ("(Live)", "(Live)", "(Live)"),
            ("Love Story (Taylor's Version)", "Love Story (Taylor's Version)", "Love Story (Taylor's Version)"),
            ("Umbrella feat. JAY-Z (Ao Vivo)", "Umbrella", "Umbrella (Ao Vivo)"),
        ] {
            let n = Name::new(name);
            assert_eq!((n.base.as_str(), n.shown.as_str()), (base, shown), "{name}");
        }
        let same = |a, b| Name::new(a).same(&Name::new(b));
        assert!(same("Maré (Ao Vivo)", "mare - Live at Wembley") && same("AM (Explicit)", "AM"));
        assert!(!same("Maré (Ao Vivo)", "Maré") && !same("Maré (Acústico)", "Maré (Ao Vivo)"));
        assert!(!same("Maré (Ana Remix)", "Maré (Bia Remix)") && same("Maré (Ana Remix)", "Maré [ana remix]"));
    }

    #[test]
    fn the_disc_can_say_it_is_live() {
        let n = Name::new;
        let (plain, live) = (n("Maré"), n("Maré (Ao Vivo)"));
        assert!(live.same_song(&n("x"), &plain, &n("Turnê (Live)")));
        assert!(plain.same_song(&n("Turnê (Ao Vivo)"), &live, &n("")));
        assert!(!live.same_song(&n("x"), &plain, &n("Estúdio")));
        assert!(!plain.same_song(&n("x"), &live, &n("")));
    }

    #[test]
    fn track_numbers_are_not_part_of_the_name() {
        for (title, base) in [
            ("03 - Aquarela", "Aquarela"), ("06. Tempo", "Tempo"), ("13 - Tua Vontade", "Tua Vontade"), ("01 Hotel", "Hotel"),
            ("7 rings", "7 rings"), ("99", "99"), ("1979", "1979"), ("24.7", "24.7"), ("5 - ", "5 -"), ("7 Rings - Remix", "7 Rings"), ("1999 - Maré", "1999 - Maré"),
        ] {
            assert_eq!(Name::song(title).base, base);
        }
    }

    #[test]
    fn artists_in_common() {
        assert!(same_artist("Queen & David Bowie", "Queen") && same_artist("Beatles", "The Beatles"));
        assert!(same_artist("Chitãozinho e Xororó", "Chitaozinho & Xororo") && same_artist("Simon & Garfunkel", "Simon and Garfunkel"));
        assert!(!same_artist("Queen", "Queensrÿche") && !same_artist("", "") && !same_artist("ABBA", "Queen"));
        assert_eq!((main_artist("The Kid LAROI, Justin Bieber"), main_artist("Tom Jobim; Vinicius")), ("Kid LAROI", "Tom Jobim"));
        assert_eq!(main_artist("É"), "É");
    }
}
