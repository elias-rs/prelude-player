//! Letras sincronizadas (formato LRC) ou texto simples.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at_ms: u64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<Line>,
}

impl Lyrics {
    pub fn parse(src: &str) -> Self {
        let mut offset = 0i64;
        let mut timed = Vec::new();
        let mut plain = Vec::new();

        for raw in src.trim_start_matches('\u{feff}').lines() {
            let mut rest = raw.trim();
            let mut stamps = Vec::new();
            let mut metadata = false;
            // Uma linha pode ter vários tempos: [00:10.00][01:20.00]refrão
            while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                if let Some(ms) = parse_stamp(tag) {
                    stamps.push(ms);
                } else if let Some((key, value)) = tag.split_once(':') {
                    if key.eq_ignore_ascii_case("offset") {
                        offset = value.trim().parse().unwrap_or(0);
                    }
                    metadata = true;
                } else {
                    break; // [Refrão] é texto, não marcação
                }
                rest = after.trim_start();
            }
            if stamps.is_empty() {
                if !metadata {
                    plain.push(Line { at_ms: 0, text: rest.to_owned() });
                }
            } else {
                let text = strip_word_stamps(rest);
                timed.extend(stamps.into_iter().map(|at| (at, text.clone())));
            }
        }

        if timed.is_empty() {
            while plain.last().is_some_and(|l| l.text.is_empty()) {
                plain.pop();
            }
            return Self { synced: false, lines: plain };
        }
        // Pelo padrão LRC, offset positivo adianta a letra.
        let mut lines: Vec<Line> = timed
            .into_iter()
            .map(|(at, text)| Line { at_ms: (at as i64).saturating_sub(offset).max(0) as u64, text })
            .collect();
        lines.sort_by_key(|l| l.at_ms);
        Self { synced: true, lines }
    }

    /// Linha cantada neste instante.
    pub fn line_at(&self, ms: u64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        self.lines.partition_point(|l| l.at_ms <= ms).checked_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` ou `mm:ss.xxx`.
/// Letra da faixa: arquivo `.lrc` ao lado da música ou letra dentro das tags.
#[cfg(feature = "tags")]
pub fn find_lyrics(path: &std::path::Path) -> Lyrics {
    use lofty::{file::TaggedFileExt, tag::ItemKey};
    if let Ok(bytes) = std::fs::read(path.with_extension("lrc")) {
        let lyrics = Lyrics::parse(&String::from_utf8_lossy(&bytes));
        if !lyrics.is_empty() {
            return lyrics;
        }
    }
    lofty::read_from_path(path)
        .ok()
        .and_then(|f| {
            f.tags()
                .iter()
                .find_map(|t| {
                    t.get_string(ItemKey::Lyrics).or_else(|| t.get_string(ItemKey::UnsyncLyrics)).map(Lyrics::parse)
                })
        })
        .unwrap_or_default()
}

fn parse_stamp(tag: &str) -> Option<u64> {
    let (min, rest) = tag.split_once(':')?;
    let (sec, frac) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let digits = |s: &str| !s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(min) || !digits(sec) || !(frac.is_empty() || digits(frac)) {
        return None;
    }
    let frac_ms = frac
        .bytes()
        .take(3)
        .zip([100, 10, 1])
        .map(|(b, k)| u64::from(b - b'0') * k)
        .sum::<u64>();
    Some(min.parse::<u64>().ok()? * 60_000 + sec.parse::<u64>().ok()? * 1000 + frac_ms)
}

/// LRC "enhanced" marca palavra a palavra: `<00:12.00>Olá <00:12.40>mundo`.
fn strip_word_stamps(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('<') {
        let Some(len) = rest[open..].find('>') else { break };
        let end = open + len;
        if parse_stamp(&rest[open + 1..end]).is_some() {
            out.push_str(&rest[..open]);
        } else {
            out.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc() {
        let l = Lyrics::parse("\u{feff}[ti:Teste]\n[offset:+500]\n[00:02.50][00:10]Refrão\n[00:01.000]<00:01.00>Olá <00:01.40>mundo\n");
        assert!(l.synced);
        let got: Vec<_> = l.lines.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(got, [(500, "Olá mundo"), (2000, "Refrão"), (9500, "Refrão")]);
        assert_eq!(l.line_at(0), None);
        assert_eq!(l.line_at(2000), Some(1));
        assert_eq!(l.line_at(u64::MAX), Some(2));
    }

    #[test]
    fn plain_text_is_kept() {
        let l = Lyrics::parse("[Verso 1]\nlinha\n\n");
        assert!(!l.synced);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.line_at(1000), None);
    }

    #[test]
    fn broken_input_never_panics() {
        for s in ["[", "[]", "[a:b", "<", "[99999:00]x", "[00:00.é]x", "[00:1é]x", "[00:01]<é", ""] {
            let _ = Lyrics::parse(s);
        }
    }
}
