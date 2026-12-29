//! Ícones e "Abrir com" dos formatos de música.
//!
//! Nada é tomado de outro programa: o Prelude só se oferece. Quem escolhe o app
//! padrão é a pessoa, nas Configurações do Windows; aí os arquivos ganham o ícone.

use crate::registry::{delete_tree, delete_value, set_text};
use std::path::Path;
use std::{fs, io};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

const NAME: &str = "Prelude Player";
const CAPABILITIES: &str = "Software\\PreludePlayer\\Capabilities";
const REGISTERED: &str = "Software\\RegisteredApplications";

/// Os formatos vêm dos ícones instalados: `mp3.ico`, `flac.ico`…
fn formats(home: &Path) -> io::Result<Vec<String>> {
    let mut all: Vec<String> = fs::read_dir(home.join("icones"))?
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".ico")?.to_owned()))
        .filter(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        .collect();
    all.sort();
    Ok(all)
}

fn class(format: &str) -> String {
    format!("PreludePlayer.{format}")
}

pub fn register(home: &Path, app: &Path) -> io::Result<()> {
    let run = format!("\"{}\" \"%1\"", app.display());
    set_text(CAPABILITIES, "ApplicationName", NAME)?;
    set_text(CAPABILITIES, "ApplicationDescription", "Suas músicas, no seu aparelho")?;
    set_text(CAPABILITIES, "ApplicationIcon", &format!("{},0", app.display()))?;
    for format in formats(home)? {
        let class = class(&format);
        let key = format!("Software\\Classes\\{class}");
        set_text(&key, "", &format!("Música {}", format.to_uppercase()))?;
        set_text(&format!("{key}\\DefaultIcon"), "", &home.join("icones").join(format!("{format}.ico")).to_string_lossy())?;
        set_text(&format!("{key}\\shell\\open"), "FriendlyAppName", NAME)?;
        // Selecionar várias músicas e apertar Enter abre todas.
        set_text(&format!("{key}\\shell\\open"), "MultiSelectModel", "Player")?;
        set_text(&format!("{key}\\shell\\open\\command"), "", &run)?;
        set_text(&format!("Software\\Classes\\.{format}\\OpenWithProgids"), &class, "")?;
        set_text(&format!("{CAPABILITIES}\\FileAssociations"), &format!(".{format}"), &class)?;
    }
    set_text(REGISTERED, NAME, CAPABILITIES)?;
    refresh();
    Ok(())
}

/// Tira só o que `register` pôs. Chamar antes de apagar a pasta do app.
pub fn unregister(home: &Path) {
    for format in formats(home).unwrap_or_default() {
        let class = class(&format);
        delete_tree(&format!("Software\\Classes\\{class}"));
        delete_value(&format!("Software\\Classes\\.{format}\\OpenWithProgids"), &class);
    }
    delete_value(REGISTERED, NAME);
    delete_tree("Software\\PreludePlayer");
    refresh();
}

/// O Explorador relê os ícones sem precisar reiniciar.
fn refresh() {
    // SAFETY: aviso sem ponteiros.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
