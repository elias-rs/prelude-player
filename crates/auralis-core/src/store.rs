//! Gravação em disco que não corrompe o arquivo se o PC desligar no meio.

use serde::{de::DeserializeOwned, Serialize};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;

/// Escreve num arquivo temporário e só então troca pelo definitivo.
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut out = BufWriter::new(File::create(&tmp)?);
    serde_json::to_writer(&mut out, value)?;
    out.flush()?;
    out.get_ref().sync_all()?;
    drop(out);
    fs::rename(&tmp, path)
}

/// Lê o arquivo. Se não existir, devolve o padrão; se estiver ilegível, guarda
/// uma cópia `.corrompido` antes de recomeçar (playlists não somem em silêncio).
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(file) = File::open(path) else {
        return T::default();
    };
    match serde_json::from_reader(BufReader::new(file)) {
        Ok(value) => value,
        Err(_) => {
            let _ = fs::copy(path, path.with_extension("corrompido"));
            T::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_corruption() {
        let dir = std::env::temp_dir().join(format!("auralis-store-{}", std::process::id()));
        let file = dir.join("a.json");
        assert_eq!(load::<Vec<u32>>(&file), Vec::<u32>::new());
        save(&file, &vec![1u32, 2]).unwrap();
        save(&file, &vec![1u32, 2, 3]).unwrap(); // sobrescreve
        assert_eq!(load::<Vec<u32>>(&file), [1, 2, 3]);
        fs::write(&file, "[1,2").unwrap();
        assert!(load::<Vec<u32>>(&file).is_empty());
        assert!(dir.join("a.corrompido").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
