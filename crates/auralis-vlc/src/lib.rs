//! Motor de áudio: a libVLC (os mesmos codecs do VLC) atrás de uma API segura.
//!
//! * Só `ffi` e `live_eq` usam `unsafe`.
//! * A libVLC roda numa thread própria e conversa com a interface por canais,
//!   então abrir um arquivo lento (rede, HD externo) nunca trava a tela.
#![deny(unsafe_code)]

mod engine;
#[allow(unsafe_code)]
mod ffi;
#[allow(unsafe_code)]
pub mod live_eq;

pub use engine::{sound, Command, Engine, Event, EqPreset, Info};
