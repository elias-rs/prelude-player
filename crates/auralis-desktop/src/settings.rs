use auralis_core::{Equalizer, Order, Queue};
use directories::{ProjectDirs, UserDirs};
use crate::shortcuts::Changes;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Preferências e o ponto em que o usuário parou.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folders: Vec<PathBuf>,
    /// Visual das versões até a 0.1: só serve para converter.
    pub look: i32,
    /// 0 Vidro · 1 Original · 2 Líquido · 3 Expressivo · 4 Fluent · 5 Clássico
    pub visual: Option<i32>,
    pub dark: bool,
    /// 0 automático · 1 claro · 2 escuro. Vazio em ajustes antigos: vale `dark`.
    pub theme: Option<i32>,
    pub volume: f32,
    pub muted: bool,
    pub rate: f32,
    pub sidebar_open: bool,
    /// Ordem de Músicas e Favoritas.
    pub order: Order,
    pub equalizer: Equalizer,
    pub queue: Queue,
    pub position_ms: u64,
    /// Atalhos trocados pela pessoa.
    pub shortcuts: Changes,
    /// Atalhos que valem com outro programa na frente (Windows).
    pub global_keys: bool,
    /// Mostrar a música na barra de tarefas, se o mod do Windhawk estiver instalado.
    pub taskbar: bool,
    /// Procurar na internet a letra que falta. Só com a pessoa ligando.
    pub online_lyrics: bool,
    /// Baixar sozinho a capa de álbuns novos.
    pub online_covers: bool,
    /// Tamanho do modo mini, em pontos.
    pub mini_size: Option<(f32, f32)>,
}

impl Default for Settings {
    fn default() -> Self {
        // Na primeira vez, a pasta Músicas do sistema.
        let music = UserDirs::new().and_then(|d| d.audio_dir().map(PathBuf::from));
        Self {
            folders: music.into_iter().filter(|p| p.is_dir()).collect(),
            look: 2,
            visual: None,
            dark: true,
            theme: None,
            volume: 0.8,
            muted: false,
            rate: 1.0,
            sidebar_open: true,
            order: Order::default(),
            equalizer: Equalizer::default(),
            queue: Queue::default(),
            position_ms: 0,
            shortcuts: Changes::new(),
            global_keys: false,
            taskbar: true,
            online_lyrics: false,
            online_covers: false,
            mini_size: None,
        }
    }
}

impl Settings {
    /// O visual que cabe neste sistema. Fluent e Clássico são só do Windows;
    /// em outro lugar valem como Vidro, sem perder a escolha salva.
    pub fn visual(&self) -> i32 {
        let chosen = self.visual.unwrap_or(match self.look {
            0 => 1,
            3 => 3,
            _ => 0, // os dois "Blur" viraram Vidro
        });
        if (0..if cfg!(windows) { 6 } else { 4 }).contains(&chosen) { chosen } else { 0 }
    }

    pub fn theme(&self) -> i32 {
        match self.theme {
            Some(t @ 0..=2) if t > 0 || cfg!(windows) => t,
            _ if self.dark => 2,
            _ => 1,
        }
    }
}

/// Onde o Prelude guarda seus arquivos.
#[derive(Clone)]
pub struct Paths {
    pub settings: PathBuf,
    pub user: PathBuf,
    /// Lido pelo mod do Windhawk: mostrar ou não e as cores da capa.
    pub taskbar: PathBuf,
    pub catalog: PathBuf,
    pub covers: PathBuf,
    /// Fotos escolhidas como capa de playlists. Ficam com os dados, não no cache.
    pub photos: PathBuf,
    /// O que já veio da internet, ou não existe por lá.
    pub online: PathBuf,
    /// Letras baixadas.
    pub lyrics: PathBuf,
}

impl Paths {
    pub fn find() -> Self {
        // AURALIS_DATA permite um perfil separado (testes, versão portátil).
        let (data, cache) = match (std::env::var_os("AURALIS_DATA"), ProjectDirs::from("", "", "Prelude Player")) {
            (Some(dir), _) => (PathBuf::from(&dir), PathBuf::from(dir)),
            (None, Some(new)) => match ProjectDirs::from("", "", "Auralis") {
                Some(old) => (moved(old.data_dir(), new.data_dir()), moved(old.cache_dir(), new.cache_dir())),
                None => (new.data_dir().to_owned(), new.cache_dir().to_owned()),
            },
            (None, None) => (PathBuf::from("prelude-dados"), PathBuf::from("prelude-dados")),
        };
        Self {
            settings: data.join("ajustes.json"),
            user: data.join("biblioteca.json"),
            taskbar: data.join("barra-de-tarefas.txt"),
            catalog: cache.join("catalogo.json"),
            covers: cache.join("capas"),
            photos: data.join("fotos"),
            online: data.join("online.json"),
            lyrics: data.join("letras"),
        }
    }
}

/// O app se chamava Auralis. Na primeira abertura com o nome novo, copia a pasta
/// antiga e devolve qual pasta usar. A antiga nunca é alterada aqui.
///
/// Se a cópia falhar (disco cheio, por exemplo), continua na antiga: melhor do
/// que abrir uma biblioteca vazia. A próxima abertura tenta de novo.
fn moved(old: &Path, new: &Path) -> PathBuf {
    let _ = fs::remove_dir(new); // só remove se estiver vazia
    if new.exists() || !old.is_dir() {
        return new.to_owned();
    }
    // Copia ao lado e só então dá o nome final: uma queda no meio não deixa
    // uma pasta pela metade parecendo pronta.
    let partial = new.with_extension("copiando");
    let _ = fs::remove_dir_all(&partial);
    match copy_dir(old, &partial).and_then(|()| fs::rename(&partial, new)) {
        Ok(()) => new.to_owned(),
        // Outra janela pode ter terminado a cópia primeiro.
        Err(_) if new.exists() => new.to_owned(),
        Err(_) => old.to_owned(),
    }
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use auralis_core::{store, Library, UserData};

    fn root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("prelude-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn old_library_moves_to_the_new_name() {
        let root = root("nome-novo");
        let (old, new) = (root.join("Auralis").join("data"), root.join("Prelude Player").join("data"));
        let mut library = Library::new(Vec::new(), UserData::default());
        let list = library.create_playlist("Noite").unwrap();
        library.toggle_in_playlist(list, 7);
        library.toggle_favorite(9);
        store::save(&old.join("biblioteca.json"), &library.user).unwrap();
        store::save(&old.join("ajustes.json"), &Settings { volume: 0.33, ..Settings::default() }).unwrap();
        fs::create_dir_all(old.join("capas")).unwrap();
        fs::write(old.join("capas").join("a.jpg"), b"capa").unwrap();
        let before = fs::read(old.join("biblioteca.json")).unwrap();

        assert_eq!(moved(&old, &new), new);
        let user: UserData = store::load(&new.join("biblioteca.json"));
        assert_eq!((user.playlists[0].name.as_str(), user.playlists[0].tracks.as_slice()), ("Noite", &[7][..]));
        assert!(Library::new(Vec::new(), user).is_favorite(9));
        assert_eq!(store::load::<Settings>(&new.join("ajustes.json")).volume, 0.33);
        assert_eq!(fs::read(new.join("capas").join("a.jpg")).unwrap(), b"capa");
        assert_eq!(fs::read(old.join("biblioteca.json")).unwrap(), before); // a antiga fica intacta

        // Da segunda vez em diante vale a nova: a antiga não passa por cima.
        fs::write(new.join("biblioteca.json"), b"{}").unwrap();
        assert_eq!(moved(&old, &new), new);
        assert_eq!(fs::read(new.join("biblioteca.json")).unwrap(), b"{}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn old_looks_become_the_new_ones() {
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap();
        assert_eq!([0, 1, 2, 3].map(|l| read(&format!("{{\"look\":{l}}}")).visual()), [1, 0, 0, 3]);
        assert_eq!(read("{}").visual(), 0);
        assert_eq!(read(r#"{"look":0,"visual":2}"#).visual(), 2);
        assert_eq!(read(r#"{"visual":5}"#).visual(), if cfg!(windows) { 5 } else { 0 });
        assert_eq!(read(r#"{"visual":99}"#).visual(), 0);
        assert_eq!((read(r#"{"dark":false}"#).theme(), read("{}").theme()), (1, 2));
        assert_eq!(read(r#"{"theme":0}"#).theme(), if cfg!(windows) { 0 } else { 2 });
    }

    #[test]
    fn first_install_and_failed_copy() {
        let root = root("sem-antiga");
        let new = root.join("Prelude Player").join("data");
        assert_eq!(moved(&root.join("nada"), &new), new);
        assert!(!new.exists());

        // Um arquivo no lugar da pasta impede a cópia: segue usando a antiga.
        let old = root.join("Auralis");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("biblioteca.json"), b"{}").unwrap();
        fs::write(root.join("Prelude Player"), b"").unwrap();
        assert_eq!(moved(&old, &new), old);
        assert!(old.join("biblioteca.json").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
