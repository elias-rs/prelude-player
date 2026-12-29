//! O D-Bus é o "correio" que os programas do Linux usam para conversar. As
//! teclas de mídia dependem dele, e a biblioteca `souvlaki` derruba a própria
//! thread quando ele não existe. Por isso conferimos antes de chamá-la.

use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{SocketAddr, UnixStream};

/// Existe um D-Bus da sessão aceitando conexões?
pub fn available() -> bool {
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().filter(|a| !a.is_empty());
    let address = address.or_else(|| Some(format!("unix:path={}/bus", runtime_dir()?)));
    // Pode haver vários endereços, separados por ";": basta um responder.
    address.is_some_and(|a| a.split(';').any(answers))
}

/// Pasta da sessão; sem a variável, o padrão é `/run/user/<número do usuário>`.
fn runtime_dir() -> Option<String> {
    std::env::var("XDG_RUNTIME_DIR").ok().or_else(|| {
        let me = std::fs::metadata("/proc/self").ok()?;
        Some(format!("/run/user/{}", me.uid()))
    })
}

fn answers(address: &str) -> bool {
    let Some(options) = address.strip_prefix("unix:") else {
        return !address.is_empty(); // tcp e outros: raros, quem decide é a souvlaki
    };
    options.split(',').filter_map(|o| o.split_once('=')).any(|(key, value)| match key {
        "path" => UnixStream::connect(value).is_ok(),
        "abstract" => SocketAddr::from_abstract_name(value).is_ok_and(|a| UnixStream::connect_addr(&a).is_ok()),
        _ => false,
    })
}
