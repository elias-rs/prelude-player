//! Baixa um endereço da internet. No Windows, com o WinHTTP do sistema; no Linux,
//! com o programa `curl`. Só `https`.

use auralis_core::online::Fail;
use std::time::Duration;

/// Capas têm menos de 1 MB; é só um limite contra respostas absurdas.
const MAX: usize = 16 << 20;

fn judge(status: u32, body: Vec<u8>) -> Result<Vec<u8>, Fail> {
    match status {
        200 => Ok(body),
        400 | 404 | 410 => Err(Fail::NotFound),
        429 | 500..=599 => Err(Fail::Busy),
        _ => Err(Fail::Offline),
    }
}

/// Espera a resposta; nunca chamar na thread da janela.
pub fn get(url: &str) -> Result<Vec<u8>, Fail> {
    let (status, body) = fetch(url).ok_or(Fail::Offline)?;
    judge(status, body)
}

/// Insiste quando o site está ocupado, esperando cada vez mais, até `stop` dizer que chega.
pub fn get_patiently(url: &str, stop: impl Fn() -> bool) -> Result<Vec<u8>, Fail> {
    for wait in [2, 3, 5, 8] {
        match get(url) {
            Err(Fail::Busy) => pause(Duration::from_secs(wait), &stop),
            other => return other,
        }
        if stop() {
            return Err(Fail::Busy);
        }
    }
    get(url)
}

/// Dorme em pedaços, para desistir logo.
pub fn pause(time: Duration, stop: impl Fn() -> bool) {
    const PIECE: Duration = Duration::from_millis(100);
    let mut left = time;
    while !left.is_zero() && !stop() {
        std::thread::sleep(left.min(PIECE));
        left = left.saturating_sub(PIECE);
    }
}

#[cfg(not(windows))]
fn fetch(url: &str) -> Option<(u32, Vec<u8>)> {
    let out = std::process::Command::new("curl")
        // No AppImage, o curl é o do sistema: não pode usar as bibliotecas que vêm junto do app.
        .env_remove("LD_LIBRARY_PATH")
        .args(["-sSL", "--proto", "=https", "--max-time", "25", "--max-filesize"])
        .arg(MAX.to_string())
        .args(["-A", auralis_core::online::USER_AGENT, "-w", "%{http_code}", "--", url])
        .output()
        .ok()?;
    let at = out.stdout.len().checked_sub(3)?;
    let (body, code) = out.stdout.split_at(at);
    let code = std::str::from_utf8(code).ok()?.parse().ok()?;
    (out.status.success() && code > 0).then(|| (code, body.to_vec()))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn fetch(url: &str) -> Option<(u32, Vec<u8>)> {
    use std::ffi::c_void;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: identificador válido (ver `own`), fechado uma única vez.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let own = |h: *mut c_void| (!h.is_null()).then_some(Handle(h));

    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let (host, path) = (HSTRING::from(host), HSTRING::from(format!("/{path}")));
    let agent = HSTRING::from(auralis_core::online::USER_AGENT);
    // SAFETY: os textos vivem durante as chamadas, os identificadores são fechados na
    // ordem inversa e cada leitura cabe no pedaço informado.
    unsafe {
        let session = own(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 10_000, 15_000).ok()?;
        let site = own(WinHttpConnect(session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = own(WinHttpOpenRequest(
            site.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &raw mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        let mut body = Vec::new();
        let mut piece = vec![0u8; 64 << 10];
        loop {
            let mut read = 0u32;
            WinHttpReadData(request.0, piece.as_mut_ptr().cast(), piece.len() as u32, &raw mut read).ok()?;
            if read == 0 {
                return Some((status, body));
            }
            body.extend_from_slice(&piece[..read as usize]);
            if body.len() > MAX {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_understood() {
        assert_eq!(judge(200, vec![1]), Ok(vec![1]));
        assert_eq!([404, 503, 429, 407].map(|s| judge(s, vec![])), [
            Err(Fail::NotFound), Err(Fail::Busy), Err(Fail::Busy), Err(Fail::Offline)
        ]);
        assert_eq!(get("http://exemplo.invalid/"), Err(Fail::Offline));
    }

    #[test]
    fn gives_up_when_asked() {
        let start = std::time::Instant::now();
        pause(Duration::from_secs(30), || true);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// Fala com os sites de verdade: `cargo test -- --ignored`.
    #[test]
    #[ignore = "precisa de internet"]
    fn reaches_the_real_sites() {
        let song = get("https://lrclib.net/api/search?track_name=Yesterday&artist_name=The%20Beatles").unwrap();
        assert!(song.starts_with(b"["));
        let art = get("https://coverartarchive.org/release-group/9162580e-5df4-32de-80cc-f45a8d8a9b1d/front-500").unwrap();
        assert!(art.starts_with(&[0xff, 0xd8]), "não é JPEG");
        let album = "https://musicbrainz.org/ws/2/release-group/?fmt=json&limit=1&query=abbey";
        assert!(get_patiently(album, || false).unwrap().starts_with(b"{"));
        assert_eq!(get("https://coverartarchive.org/release-group/00000000-0000-0000-0000-000000000000/front-500"), Err(Fail::NotFound));
    }

    /// Mede acertos com listas de fora: `PRELUDE_MEDIR=pasta cargo test medir -- --ignored --nocapture`.
    #[test]
    #[ignore = "precisa de internet"]
    fn medir_letras() {
        use auralis_core::online;
        let Ok(dir) = std::env::var("PRELUDE_MEDIR") else { return };
        for line in std::fs::read_to_string(format!("{dir}/letras.tsv")).unwrap().lines() {
            let c: Vec<&str> = line.split('\t').collect();
            let track = song(c[0], c[1], "", c[2].parse().unwrap());
            let seen = std::cell::RefCell::new(Vec::new());
            let get = |url: &str| get_patiently(url, || false).inspect(|b| seen.borrow_mut().push(b.clone()));
            let got = match online::find_lyrics(&track, get, || false) { online::Answer::Found(t) => Some(t), _ => None };
            let seen = seen.into_inner();
            println!("L {} | {} | {} | {}", c[3], c[0], c[1], which(got.as_deref(), &seen));
        }
    }

    #[test]
    #[ignore = "precisa de internet"]
    fn medir_capas() {
        use auralis_core::online;
        let Ok(dir) = std::env::var("PRELUDE_MEDIR") else { return };
        for line in std::fs::read_to_string(format!("{dir}/albuns.tsv")).unwrap().lines() {
            let c: Vec<&str> = line.split('\t').collect();
            let w = online::Wanted { key: String::new(), album: c[0].into(), artist: c[1].into() };
            let seen = std::cell::RefCell::new(Vec::new());
            let get = |url: &str| get_patiently(url, || false).inspect(|b| seen.borrow_mut().push((url.to_owned(), b.clone())));
            let rest = || std::thread::sleep(Duration::from_millis(online::PAUSE_MS));
            let answer = online::find_cover(&w, get, |_| Some(()), rest, || false);
            let seen = seen.into_inner();
            let id = seen.last().filter(|(u, _)| u.contains("coverart")).and_then(|(u, _)| u.split('/').nth(4)).unwrap_or("-");
            let name = seen.iter().filter_map(|(_, b)| serde_json::from_slice::<serde_json::Value>(b).ok())
                .flat_map(|v| v["release-groups"].as_array().cloned().unwrap_or_default()).find(|g| g["id"] == id)
                .map_or("-".to_owned(), |g| format!("{} / {}", g["title"], g["artist-credit"][0]["name"]));
            println!("C {} | {} | {} | {answer:?} {name}", c[2], c[0], c[1]);
            rest();
        }
    }

    fn song(title: &str, artist: &str, album: &str, seconds: u64) -> auralis_core::Track {
        serde_json::from_value(serde_json::json!({"id":1,"uri":"x","title":title,"artist":artist,"album":album,"folder":"x",
            "duration_ms":seconds*1000,"track_no":1,"cover":null,"accent":{"main":[0,0,0],"second":[0,0,0]}})).unwrap()
    }

    /// De qual gravação veio a letra escolhida.
    fn which(text: Option<&str>, bodies: &[Vec<u8>]) -> String {
        let Some(text) = text else { return "-".into() };
        for body in bodies {
            let all: serde_json::Value = serde_json::from_slice(body).unwrap();
            for i in all.as_array().unwrap() {
                let kind = if i["syncedLyrics"] == text { "sinc" } else if i["plainLyrics"] == text { "texto" } else { continue };
                return format!("{kind} {} / {} / {} / {}", i["trackName"], i["artistName"], i["albumName"], i["duration"]);
            }
        }
        "?".into()
    }
}
