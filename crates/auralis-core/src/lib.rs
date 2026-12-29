//! Núcleo do Auralis: tudo que não depende de tela nem de sistema operacional.
//!
//! O mesmo código roda no Windows, no Linux e no Android.
#![forbid(unsafe_code)]

pub mod az;
pub mod eq;
pub mod fundo;
pub mod library;
pub mod lyrics;
pub mod model;
pub mod names;
pub mod online;
pub mod palette;
pub mod queue;
#[cfg(feature = "scan")]
pub mod scan;
pub mod sleep;
pub mod store;
pub mod text;
pub mod wave;

pub use library::{Library, Order, UserData};
pub use lyrics::Lyrics;
pub use model::*;
pub use queue::{Queue, Repeat};
