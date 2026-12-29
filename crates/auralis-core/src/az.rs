//! Índice da lateral alfabética: cada letra leva a uma posição da lista.
//! Calculado quando a lista muda, não a cada movimento do dedo.

pub const LETTERS: [char; 27] = [
    '#', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V',
    'W', 'X', 'Y', 'Z',
];

/// Posição de cada letra de [`LETTERS`]. Letra sem música aponta para a próxima
/// que tem; depois da última, para a última. `None` se a lista está vazia.
pub fn index(letters: impl IntoIterator<Item = char>) -> Option<[usize; 27]> {
    let mut first = [None; 27];
    for (at, letter) in letters.into_iter().enumerate() {
        if let Some(slot) = LETTERS.iter().position(|l| *l == letter) {
            first[slot].get_or_insert(at);
        }
    }
    let mut next = first.iter().rev().find_map(|p| *p)?;
    let mut out = [0; 27];
    for slot in (0..27).rev() {
        next = first[slot].unwrap_or(next);
        out[slot] = next;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_letters_go_to_the_next_one() {
        let at = index("##AACM".chars()).unwrap();
        assert_eq!((at[0], at[1], at[2], at[3], at[4]), (0, 2, 4, 4, 5)); // # A B→C C D→M
        assert_eq!((at[13], at[26]), (5, 5)); // M; Z não tem próxima, fica na última
        assert_eq!(index("".chars()), None);
        assert_eq!(index("é".chars()), None);
    }
}
