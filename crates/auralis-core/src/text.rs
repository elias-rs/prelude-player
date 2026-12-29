//! Texto para busca e ordenação: "Maré Alta" deve ser achada por "mare".

pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            // acento "solto" (Unicode decomposto, comum em arquivos vindos do macOS)
            '\u{300}'..='\u{36f}' => continue,
            other => other,
        };
        out.push(plain);
    }
    out
}

/// Chave para ordenar, coerente com [`index_letter`]: `#` primeiro, depois A–Z,
/// sem contar acentos nem aspas e parênteses do começo.
pub fn sort_key(s: &str) -> (bool, String) {
    let folded = fold(s);
    let start = folded.find(char::is_alphanumeric).unwrap_or(0);
    (index_letter(s) != '#', natural(&folded[start..]))
}

/// Faz "2" vir antes de "10": põe antes de cada número a quantidade de algarismos dele.
fn natural(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut rest = s;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let digits = rest[..end].trim_start_matches('0');
        // O zero na frente deixa o número antes das letras, como sempre foi.
        out.push_str(&format!("0{:03}{digits}", digits.len().min(999)));
        rest = &rest[end..];
    }
    out + rest
}

/// Número no começo do nome do arquivo ("03 - Título", "1-03 Título", "[7] Título"),
/// como `(disco, faixa)`. Título que só começa com número ("99 Luftballons",
/// "7 Rings") também conta: numa pasta, é essa a ordem que a pessoa vê.
pub fn leading_number(name: &str) -> Option<(u32, u32)> {
    let number = |s: &str| -> Option<(u32, usize)> {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        // Quatro algarismos ou mais costumam ser um ano ou um código.
        (1..=3).contains(&end).then(|| s[..end].parse().ok().map(|n| (n, end))).flatten()
    };
    let name = name.trim_start_matches(|c: char| !c.is_alphanumeric());
    let (first, end) = number(name)?;
    let rest = &name[end..];
    let second = rest.strip_prefix(['-', '.']).and_then(number);
    match second {
        // "1-03 Título": disco 1, faixa 3. "01-02-2020" é uma data.
        Some((track, len)) if first < 100 && !rest[1 + len..].starts_with(['-', '.', '/']) => Some((first, track)),
        Some(_) => None,
        // "2nd", "3x4": o número é parte da palavra.
        None if rest.starts_with(char::is_alphanumeric) => None,
        None => Some((0, first)),
    }
}

/// Letra do trilho A–Z; números e símbolos ficam em `#`.
pub fn index_letter(s: &str) -> char {
    match fold(s).chars().find(|c| c.is_alphanumeric()) {
        Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
        _ => '#',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents() {
        assert_eq!(fold("Maré ALTA"), "mare alta");
        assert_eq!(fold("Botânica"), "botanica");
        assert_eq!(fold("e\u{301}"), "e");
    }

    #[test]
    fn sorting_matches_the_letters() {
        let mut names = ["Zebra", "(Intro)", "Água", "99", "Ж", "Hoje", "…"];
        names.sort_by_key(|n| sort_key(n));
        let letters: String = names.iter().map(|n| index_letter(n)).collect();
        assert_eq!(letters, "###AHIZ");
    }

    #[test]
    fn numbers_sort_by_value() {
        let mut names = ["Faixa 10", "Faixa 2", "100", "Faixa 02b", "9", "Faixa", "Parte 1 de 12", "Parte 1 de 3"];
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(names, ["9", "100", "Faixa", "Faixa 2", "Faixa 02b", "Faixa 10", "Parte 1 de 3", "Parte 1 de 12"]);
    }

    #[test]
    fn reads_the_number_of_the_file() {
        for (name, want) in [
            ("03 - Título", Some((0, 3))),
            ("3. Título", Some((0, 3))),
            ("[07] Título", Some((0, 7))),
            ("12", Some((0, 12))),
            ("1-03 Título", Some((1, 3))),
            ("2.11 Título", Some((2, 11))),
            ("03_Título", Some((0, 3))),
            ("2nd Song", None),
            ("1999", None),
            ("01-02-2020 ensaio", None),
            ("Título 3", None),
            ("", None),
        ] {
            assert_eq!(leading_number(name), want, "{name}");
        }
    }

    #[test]
    fn index_letters() {
        assert_eq!(index_letter("Água"), 'A');
        assert_eq!(index_letter("(intro) x"), 'I');
        assert_eq!(index_letter("99 Luft"), '#');
        assert_eq!(index_letter(""), '#');
    }
}
