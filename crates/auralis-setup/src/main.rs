//! Instalador do Prelude Player para Windows, sem administrador e só para o
//! usuário atual.
//!
//! O arquivo entregue é este programa seguido de um `.tar.gz` com o app, do
//! tamanho dele (8 bytes) e de uma marca. Sem nada no fim, ele é o desinstalador.
//!
//! `/silencioso` não pergunta nada; `/desinstalar` remove o app.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod formats;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod setup;

#[cfg(windows)]
fn main() {
    std::process::exit(setup::run());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Este instalador é só para Windows.");
}
