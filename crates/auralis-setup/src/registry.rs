//! Registro do Windows, só na parte do usuário.

use std::io;
use windows::core::HSTRING;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
};

fn set(key: &str, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: os textos vivem durante a chamada e `bytes` tem o tamanho informado.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            kind.0,
            Some(bytes.as_ptr().cast()),
            bytes.len() as u32,
        )
    }
    .ok()?;
    Ok(())
}

/// `name` vazio é o valor padrão da chave.
pub fn set_text(key: &str, name: &str, value: &str) -> io::Result<()> {
    let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    set(key, name, REG_SZ, &bytes)
}

pub fn set_number(key: &str, name: &str, value: u32) -> io::Result<()> {
    set(key, name, REG_DWORD, &value.to_le_bytes())
}

/// Não existir também serve.
pub fn delete_tree(key: &str) {
    // SAFETY: o texto vive durante a chamada.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
}

pub fn delete_value(key: &str, name: &str) {
    // SAFETY: os textos vivem durante a chamada.
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
}
