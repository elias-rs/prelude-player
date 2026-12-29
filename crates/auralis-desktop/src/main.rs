//! Prelude Player para Windows e Linux.
#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(feature = "foto")]
mod foto;
mod instance;
mod media_keys;
mod models;
mod motion;
mod native;
#[cfg(target_os = "linux")]
mod session_bus;
mod settings;
mod shortcuts;
mod web;

/// Código gerado a partir dos arquivos `.slint`.
mod ui {
    #![allow(clippy::all, unsafe_code)]
    slint::include_modules!();
}

fn main() -> Result<(), slint::PlatformError> {
    native::identify();
    let files: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    let paths = settings::Paths::find();
    match instance::claim(&paths.settings, &files) {
        instance::Role::First(others) => app::run(paths, files, others),
        instance::Role::Delivered => Ok(()),
    }
}
