use crate::formats;
use crate::registry::{delete_tree, set_number, set_text};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};
use windows::core::{w, Interface, GUID, HSTRING};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink,
    KF_FLAG_DEFAULT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDCANCEL, IDNO, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_OKCANCEL,
    MB_RETRYCANCEL, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

const MARK: &[u8; 8] = b"PRELUDE1";
const NAME: &str = "Prelude Player";
const APP: &str = "prelude-player.exe";
const UNINSTALLER: &str = "Desinstalar.exe";
/// O mesmo que o app usa: assim a barra de tarefas junta a janela ao atalho.
const APP_ID: &str = "PreludePlayer.Prelude";
const REGISTRY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PreludePlayer";
const NO_WINDOW: u32 = 0x0800_0000;

struct Setup {
    silent: bool,
}

pub fn run() -> i32 {
    let has = |name: &str| env::args().skip(1).any(|a| a.eq_ignore_ascii_case(name));
    let setup = Setup { silent: has("/silencioso") };
    // SAFETY: chamada uma vez, nesta thread, antes de usar atalhos.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let done = match payload() {
        Ok(Some(package)) if !has("/desinstalar") => setup.install(package),
        Ok(_) => setup.uninstall(has("/copia")),
        Err(e) => Err(e),
    };
    match done {
        Ok(true) => 0,
        Ok(false) => 2, // a pessoa desistiu
        Err(e) => {
            setup.say(&format!("Não deu certo.\n\n{e}"), MB_OK | MB_ICONERROR);
            1
        }
    }
}

struct Package {
    file: fs::File,
    start: u64,
    size: u64,
}

/// O app guardado no fim deste arquivo, se houver.
fn payload() -> io::Result<Option<Package>> {
    let mut file = fs::File::open(env::current_exe()?)?;
    let total = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::End(-16))?;
    let mut tail = [0; 16];
    file.read_exact(&mut tail)?;
    let (size, mark) = tail.split_at(8);
    if mark != MARK {
        return Ok(None);
    }
    let size = u64::from_le_bytes(size.try_into().unwrap_or_default());
    let start = total.checked_sub(16).and_then(|t| t.checked_sub(size));
    let start = start.ok_or_else(|| problem("O instalador está incompleto. Baixe de novo."))?;
    Ok(Some(Package { file, start, size }))
}

fn problem(text: &str) -> io::Error {
    io::Error::other(text)
}

fn folder(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: o texto devolvido é copiado e liberado em seguida.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let path = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(PathBuf::from(path.map_err(io::Error::other)?))
    }
}

fn home() -> io::Result<PathBuf> {
    Ok(folder(&FOLDERID_LocalAppData)?.join("Programs").join(NAME))
}

fn shortcuts() -> io::Result<[PathBuf; 2]> {
    let link = format!("{NAME}.lnk");
    Ok([folder(&FOLDERID_Programs)?.join(&link), folder(&FOLDERID_Desktop)?.join(&link)])
}

/// Com o app aberto, o Windows não deixa escrever no executável dele.
/// (Pedir só para acrescentar não serve: isso ele deixa.)
fn in_use(app: &Path) -> bool {
    app.exists() && fs::OpenOptions::new().write(true).open(app).is_err()
}

impl Setup {
    fn say(&self, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        if self.silent {
            return MESSAGEBOX_RESULT(0);
        }
        // SAFETY: os textos vivem até a janela fechar.
        unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(NAME), style | MB_SETFOREGROUND) }
    }

    /// Espera a pessoa fechar o app; `false` se ela desistir.
    fn wait_closed(&self, app: &Path) -> io::Result<bool> {
        while in_use(app) {
            if self.silent {
                return Err(problem("O Prelude está aberto."));
            }
            let answer = self.say(
                "O Prelude Player está aberto.\n\nFeche o app e clique em Repetir.",
                MB_RETRYCANCEL | MB_ICONWARNING,
            );
            if answer == IDCANCEL {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn install(&self, package: Package) -> io::Result<bool> {
        let home = home()?;
        let app = home.join(APP);
        let text = if app.exists() {
            "Atualizar o Prelude Player?\n\nSuas músicas, playlists e ajustes continuam como estão."
        } else {
            "Instalar o Prelude Player?\n\nEle fica só para o seu usuário, com atalhos na área de trabalho e no menu \
             Iniciar. Não precisa de senha de administrador nem do VLC."
        };
        if self.say(text, MB_OKCANCEL | MB_ICONQUESTION) == IDCANCEL || !self.wait_closed(&app)? {
            return Ok(false);
        }

        // Monta tudo ao lado e só troca no fim: se algo falhar, a versão de antes continua lá.
        let fresh = home.with_extension("novo");
        let old = home.with_extension("antigo");
        for leftover in [&fresh, &old] {
            if leftover.exists() {
                fs::remove_dir_all(leftover)?;
            }
        }
        fs::create_dir_all(&fresh)?;
        if let Err(e) = unpack(package, &fresh) {
            let _ = fs::remove_dir_all(&fresh);
            return Err(e);
        }
        if home.exists() {
            fs::rename(&home, &old)?;
        }
        if let Err(e) = fs::rename(&fresh, &home) {
            let _ = fs::rename(&old, &home);
            return Err(e);
        }
        let _ = fs::remove_dir_all(&old);

        for link in shortcuts()? {
            shortcut(&app, &link)?;
        }
        register(&home)?;
        formats::register(&home, &app)?;
        let open = self.say("Pronto! O Prelude Player foi instalado.\n\nAbrir agora?", MB_YESNO | MB_ICONINFORMATION);
        if !self.silent && open != IDNO {
            Command::new(&app).current_dir(&home).spawn()?;
        }
        Ok(true)
    }

    fn uninstall(&self, copied: bool) -> io::Result<bool> {
        let home = home()?;
        let app = home.join(APP);
        if !copied {
            let text = "Remover o Prelude Player?\n\nSuas músicas não são apagadas. Playlists, favoritas e ajustes também \
                        ficam guardados, caso você instale de novo.";
            if self.say(text, MB_YESNO | MB_ICONQUESTION) == IDNO || !self.wait_closed(&app)? {
                return Ok(false);
            }
            // Um programa não apaga a si mesmo: quem termina é uma cópia na pasta temporária.
            let copy = env::temp_dir().join("prelude-desinstalar.exe");
            fs::copy(env::current_exe()?, &copy)?;
            let mut next = Command::new(copy);
            next.args(["/desinstalar", "/copia"]).current_dir(env::temp_dir());
            if self.silent {
                next.arg("/silencioso");
            }
            next.spawn()?;
            return Ok(true);
        }
        formats::unregister(&home);
        // Só apaga a pasta do próprio app, e só se for mesmo ela.
        if app.exists() {
            let mut tries = 0;
            while let Err(e) = fs::remove_dir_all(&home) {
                tries += 1;
                if tries == 20 {
                    return Err(e);
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        for link in shortcuts()? {
            let _ = fs::remove_file(link);
        }
        delete_tree(REGISTRY);
        self.say("O Prelude Player foi removido.", MB_OK | MB_ICONINFORMATION);
        Ok(true)
    }
}

/// Extrai com o `tar` que já vem no Windows 10 e 11.
fn unpack(mut package: Package, to: &Path) -> io::Result<()> {
    let temp = to.join("pacote.tar.gz");
    package.file.seek(SeekFrom::Start(package.start))?;
    let copied = io::copy(&mut (&mut package.file).take(package.size), &mut fs::File::create(&temp)?)?;
    if copied != package.size {
        return Err(problem("O instalador está incompleto. Baixe de novo."));
    }
    let system = env::var_os("SystemRoot").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from);
    let status = Command::new(system.join("System32").join("tar.exe"))
        .args(["-xf", "pacote.tar.gz"])
        .current_dir(to)
        .creation_flags(NO_WINDOW)
        .status()?;
    fs::remove_file(&temp)?;
    if !status.success() || !to.join(APP).exists() {
        return Err(problem("Não foi possível abrir os arquivos do app."));
    }
    // O desinstalador é este programa sem o pacote.
    package.file.seek(SeekFrom::Start(0))?;
    let mut uninstaller = fs::File::create(to.join(UNINSTALLER))?;
    io::copy(&mut package.file.take(package.start), &mut uninstaller)?;
    uninstaller.flush()
}

fn shortcut(app: &Path, link: &Path) -> io::Result<()> {
    let id: *const PROPERTYKEY = &PKEY_AppUserModel_ID;
    // SAFETY: interfaces COM criadas e usadas nesta thread, com textos vivos durante as chamadas.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(app))?;
        if let Some(folder) = app.parent() {
            shell.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        shell.SetDescription(w!("Suas músicas, no seu aparelho"))?;
        let store: IPropertyStore = shell.cast()?;
        store.SetValue(id, &PROPVARIANT::from(APP_ID))?;
        store.Commit()?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)?;
    }
    Ok(())
}

fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => size_of(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Aparece em Configurações › Aplicativos instalados.
fn register(home: &Path) -> io::Result<()> {
    let text = |name, value: &str| set_text(REGISTRY, name, value);
    let uninstaller = home.join(UNINSTALLER);
    text("DisplayName", NAME)?;
    text("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    text("Publisher", NAME)?;
    text("DisplayIcon", &home.join(APP).to_string_lossy())?;
    text("InstallLocation", &home.to_string_lossy())?;
    text("UninstallString", &format!("\"{}\" /desinstalar", uninstaller.display()))?;
    text("QuietUninstallString", &format!("\"{}\" /desinstalar /silencioso", uninstaller.display()))?;
    set_number(REGISTRY, "EstimatedSize", (size_of(home) / 1024) as u32)?;
    set_number(REGISTRY, "NoModify", 1)?;
    set_number(REGISTRY, "NoRepair", 1)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_a_running_program() {
        let dir = std::env::temp_dir().join(format!("prelude-em-uso-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let app = dir.join("teste.exe");
        let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap());
        fs::copy(windows.join("System32").join("PING.EXE"), &app).unwrap();
        assert!(!in_use(&app));
        let mut running = Command::new(&app).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(in_use(&app));
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(!in_use(&dir.join("nada.exe")));
        let _ = fs::remove_dir_all(&dir);
    }
}
