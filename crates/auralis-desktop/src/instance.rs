//! Um Prelude só. A segunda abertura entrega os arquivos à primeira e termina.
//!
//! As duas conversam por um canal que só existe neste computador e neste usuário:
//! um "named pipe" no Windows, um "socket" de arquivo no Linux. O nome depende da
//! pasta de dados, então um perfil separado (AURALIS_DATA) continua separado.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Uma lista de arquivos nunca chega perto disto.
const MAX: u64 = 4 << 20;
const SEPARATOR: &str = "\0";

pub enum Role {
    /// É o único aberto. Guarda o canal por onde os outros vão falar.
    First(Listener),
    /// Já havia um aberto, e ele recebeu o recado.
    Delivered,
}

fn id(data: &Path) -> String {
    format!("prelude-player-{:016x}", auralis_core::hash_bytes(data.to_string_lossy().as_bytes()))
}

pub fn claim(data: &Path, files: &[PathBuf]) -> Role {
    let id = id(data);
    // O primeiro pode estar justamente fechando ou abrindo: insiste um pouco.
    for _ in 0..40 {
        if let Some(listener) = Listener::open(&id) {
            return Role::First(listener);
        }
        if deliver(&id, files).is_ok() {
            return Role::Delivered;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Ele travou. Melhor abrir outro do que não abrir nada.
    Role::First(Listener::deaf())
}

fn pack(files: &[PathBuf]) -> String {
    let full = files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone()));
    full.map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>().join(SEPARATOR)
}

fn unpack(text: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(text).split(SEPARATOR).filter(|s| !s.is_empty()).map(PathBuf::from).collect()
}

fn receive(from: impl Read) -> Vec<PathBuf> {
    let mut text = Vec::new();
    let _ = from.take(MAX).read_to_end(&mut text);
    unpack(&text)
}

#[cfg(unix)]
mod channel {
    use super::*;
    use std::os::unix::net::{UnixListener, UnixStream};

    pub struct Listener(Option<UnixListener>);

    fn place(id: &str) -> PathBuf {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        dir.join(format!("{id}.sock"))
    }

    impl Listener {
        pub fn open(id: &str) -> Option<Self> {
            let path = place(id);
            // Sobra de uma queda: ninguém atende. Só então o arquivo pode ser trocado.
            if path.exists() && UnixStream::connect(&path).is_err() {
                let _ = std::fs::remove_file(&path);
            }
            UnixListener::bind(path).ok().map(|l| Self(Some(l)))
        }
        pub fn deaf() -> Self {
            Self(None)
        }
        pub fn listen(self, mut on: impl FnMut(Vec<PathBuf>)) {
            for client in self.0.iter().flat_map(|l| l.incoming()).flatten() {
                let _ = client.set_read_timeout(Some(Duration::from_secs(2)));
                on(receive(client));
            }
        }
    }

    pub fn deliver(id: &str, files: &[PathBuf]) -> std::io::Result<()> {
        UnixStream::connect(place(id))?.write_all(pack(files).as_bytes())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod channel {
    use super::*;
    use std::fs::File;
    use std::mem::ManuallyDrop;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    pub struct Listener(Option<OwnedHandle>);

    fn place(id: &str) -> String {
        format!(r"\\.\pipe\{id}")
    }

    impl Listener {
        /// Só o primeiro consegue criar o canal: é assim que se sabe quem é ele.
        pub fn open(id: &str) -> Option<Self> {
            // SAFETY: o nome vive durante a chamada; o identificador é conferido e passa a ter dono.
            unsafe {
                let pipe = CreateNamedPipeW(
                    &HSTRING::from(place(id)),
                    PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    0,
                    64 << 10,
                    0,
                    None,
                );
                (!pipe.is_invalid()).then(|| Self(Some(OwnedHandle::from_raw_handle(pipe.0))))
            }
        }
        pub fn deaf() -> Self {
            Self(None)
        }
        pub fn listen(self, mut on: impl FnMut(Vec<PathBuf>)) {
            let Some(pipe) = self.0 else { return };
            let raw = HANDLE(pipe.as_raw_handle());
            loop {
                // SAFETY: `pipe` continua aberto durante todo o laço.
                let joined = unsafe { ConnectNamedPipe(raw, None) };
                // Quem abre pode chegar, falar e sair antes de ser atendido: o recado já
                // está no canal e vale do mesmo jeito.
                let early = [ERROR_PIPE_CONNECTED.to_hresult(), ERROR_NO_DATA.to_hresult()];
                if joined.is_err_and(|e| !early.contains(&e.code())) {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
                // SAFETY: empresta o identificador para ler; o `ManuallyDrop` não o fecha.
                let file = ManuallyDrop::new(unsafe { File::from_raw_handle(pipe.as_raw_handle()) });
                on(receive(&*file));
                // SAFETY: como acima.
                let _ = unsafe { DisconnectNamedPipe(raw) };
            }
        }
    }

    pub fn deliver(id: &str, files: &[PathBuf]) -> std::io::Result<()> {
        let mut to = std::fs::OpenOptions::new().write(true).open(place(id))?;
        // Quem acabou de ser aberto pode passar a vez de ir para a frente.
        // SAFETY: função sem ponteiros.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        to.write_all(pack(files).as_bytes())
    }
}

use channel::deliver;
pub use channel::Listener;

#[cfg(test)]
mod tests {
    use super::*;

    /// Quem fala e sai antes de ser atendido não pode calar o canal.
    #[test]
    fn a_hurried_message_is_not_lost() {
        let data = std::env::temp_dir().join(format!("prelude-pressa-{}", std::process::id()));
        let Role::First(first) = claim(&data, &[]) else { panic!("não havia outro") };
        let song = [std::env::temp_dir().join("a.mp3")];
        assert!(matches!(claim(&data, &song), Role::Delivered));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || first.listen(|files| drop(tx.send(files))));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), song);
        assert!(matches!(claim(&data, &song), Role::Delivered));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), song);
    }

    #[test]
    fn the_second_one_hands_over_its_files() {
        let data = std::env::temp_dir().join(format!("prelude-um-so-{}", std::process::id()));
        let Role::First(first) = claim(&data, &[]) else { panic!("não havia outro") };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || first.listen(|files| drop(tx.send(files))));
        let song = std::env::temp_dir().join("canção 1.mp3");
        for files in [vec![], vec![song.clone()], vec![song.clone(), song]] {
            assert!(matches!(claim(&data, &files), Role::Delivered));
            assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), files);
        }
        // Selecionar várias músicas no Explorador abre várias cópias de uma vez.
        let many: Vec<_> = (0..12)
            .map(|i| {
                let data = data.clone();
                std::thread::spawn(move || matches!(claim(&data, &[std::env::temp_dir().join(format!("{i}.mp3"))]), Role::Delivered))
            })
            .collect();
        assert!(many.into_iter().all(|t| t.join().unwrap()));
        let mut got: Vec<_> = (0..12).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        got.sort();
        got.dedup();
        assert_eq!(got.len(), 12);
        // outra pasta de dados é outro Prelude
        assert!(matches!(claim(&data.join("outro"), &[]), Role::First(_)));
    }
}
