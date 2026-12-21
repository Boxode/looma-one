//! Soporte nativo para iniciar sesión con la cuenta de Looma (Supabase) desde el escritorio.
//!
//! El inicio de sesión con proveedores (Google, GitHub, Microsoft) usa el navegador del sistema (nunca un formulario
//! dentro de la app) y PKCE:
//! 1. `account_oauth_listen` abre un puerto local efímero (solo 127.0.0.1) y devuelve su número.
//! 2. La interfaz pide a Supabase la URL de autorización con `redirectTo=http://127.0.0.1:<puerto>/callback` y la abre
//!    con `open_external_url`.
//! 3. Al terminar, el navegador vuelve a ese puerto; se emite `looma-oauth-callback` con el `code`. Sin el verificador
//!    PKCE guardado en la app, ese código no le sirve a nadie más.
//!
//! Solo puede haber un inicio de sesión a la vez, y se puede cancelar.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const LISTEN_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const CALLBACK_EVENT: &str = "looma-oauth-callback";

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Solo se abren fuera de la app direcciones https de Looma y, para el inicio de sesión, la autorización de Supabase.
pub fn is_allowed_external_url(url: &str) -> bool {
    if url.len() > 4096 || url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '<' || c == '>' || c == '`' || c == '^') {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Sin credenciales incrustadas (user@host) ni puertos raros.
    if authority.contains('@') || authority.contains('\\') {
        return false;
    }
    let host = authority.split(':').next().unwrap_or("").to_ascii_lowercase();
    if authority.contains(':') && authority.split(':').nth(1) != Some("443") {
        return false;
    }
    if host == "getlooma.one" || host.ends_with(".getlooma.one") {
        return true;
    }
    // Supabase: únicamente el punto de autorización (no cualquier página de cualquier proyecto).
    let path = rest[authority.len()..].split(['?', '#']).next().unwrap_or("");
    host.ends_with(".supabase.co") && path == "/auth/v1/authorize"
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    if !is_allowed_external_url(&url) {
        return Err("Dirección no permitida".to_string());
    }
    #[cfg(target_os = "windows")]
    let res = {
        use std::os::windows::process::CommandExt;
        // rundll32 recibe la URL como argumento propio (sin pasar por cmd), así «&» no se interpreta.
        std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &url]).creation_flags(0x0800_0000).spawn()
    };
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(&url).spawn();
    res.map(|_| ()).map_err(|e| format!("No se pudo abrir el navegador: {e}"))
}

/// Extrae `code` y `error` de la primera línea de una petición HTTP `GET /callback?...`.
pub fn parse_callback(request: &str) -> Option<(Option<String>, Option<String>)> {
    let line = request.lines().next()?;
    let mut parts = line.split(' ');
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != "/callback" {
        return None;
    }
    let (mut code, mut error) = (None, None);
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = percent_decode(v);
        if v.len() > 2048 {
            continue;
        }
        match k {
            "code" => code = Some(v),
            "error" | "error_description" if error.is_none() => error = Some(v),
            _ => {}
        }
    }
    Some((code, error))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                if let Some(v) = hex {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const DONE_PAGE: &str = "<!doctype html><html lang=\"es\"><meta charset=\"utf-8\"><title>Looma One</title><body style=\"font-family:system-ui;background:#05060A;color:#EDEFF5;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h1 style=\"font-weight:600\">Listo ✓</h1><p>Ya puedes volver a Looma One. Puedes cerrar esta pestaña.</p></div></body></html>";

fn handle_connection(mut stream: TcpStream) -> Option<(Option<String>, Option<String>)> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = vec![0u8; MAX_REQUEST_BYTES];
    let mut total = 0;
    while total < buf.len() {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let request = String::from_utf8_lossy(&buf[..total]).into_owned();
    let parsed = parse_callback(&request);
    let (status, body) = if parsed.is_some() { ("200 OK", DONE_PAGE) } else { ("404 Not Found", "No encontrado") };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    parsed
}

/// Marca «hay un inicio de sesión en curso»; falla si ya había otro.
fn try_begin() -> Result<(), String> {
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return Err("Ya hay un inicio de sesión en curso".to_string());
    }
    CANCEL.store(false, Ordering::SeqCst);
    Ok(())
}

/// Abre un puerto local efímero y espera (hasta 5 min) el retorno del navegador. Devuelve el puerto.
#[tauri::command]
pub fn account_oauth_listen(app: AppHandle) -> Result<u16, String> {
    try_begin()?;
    let bound = TcpListener::bind("127.0.0.1:0").and_then(|l| l.set_nonblocking(true).map(|_| l));
    let listener = match bound {
        Ok(l) => l,
        Err(e) => {
            ACTIVE.store(false, Ordering::SeqCst);
            return Err(format!("No se pudo abrir el puerto local: {e}"));
        }
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut outcome = serde_json::json!({ "code": null, "error": "timeout" });
        'wait: while started.elapsed() < LISTEN_TIMEOUT {
            if CANCEL.load(Ordering::SeqCst) {
                outcome = serde_json::json!({ "code": null, "error": "cancelled" });
                break;
            }
            match listener.accept() {
                Ok((stream, addr)) => {
                    if !addr.ip().is_loopback() {
                        continue;
                    }
                    let _ = stream.set_nonblocking(false);
                    if let Some((code, error)) = handle_connection(stream) {
                        outcome = serde_json::json!({ "code": code, "error": error });
                        break 'wait;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                Err(_) => break,
            }
        }
        ACTIVE.store(false, Ordering::SeqCst);
        let _ = app.emit(CALLBACK_EVENT, outcome);
    });
    Ok(port)
}

/// Cancela el inicio de sesión en curso (p. ej. la persona cerró la pestaña del navegador).
#[tauri::command]
pub fn account_oauth_cancel() {
    if ACTIVE.load(Ordering::SeqCst) {
        CANCEL.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_looma_pages_and_the_supabase_authorize_endpoint() {
        for ok in [
            "https://getlooma.one/signup",
            "https://www.getlooma.one/login?x=1&y=2",
            "https://abcdxyz.supabase.co/auth/v1/authorize?provider=google&redirect_to=http%3A%2F%2F127.0.0.1%3A5555%2Fcallback",
            "https://getlooma.one:443/x",
        ] {
            assert!(is_allowed_external_url(ok), "{ok}");
        }
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "http://getlooma.one",
            "https://evil.com",
            "https://getlooma.one.evil.com/",
            "https://evilgetlooma.one/",
            "https://getlooma.one@evil.com/",
            "https://evil.com\\@getlooma.one/",
            "https://getlooma.one:8443/",
            "file:///C:/Windows/System32/cmd.exe",
            "javascript:alert(1)",
            "https://getlooma.one/ with space",
            "https://getlooma.one/\nx",
            "https://x.supabase.co.evil.com/auth/v1/authorize",
            "https://x.supabase.co/",
            "https://x.supabase.co/storage/v1/object/public/a",
            "https://x.supabase.co/auth/v1/authorize/../../x",
            "https://x.supabase.co/auth/v1/authorizeX",
            "ms-msdt:/id",
            "",
        ] {
            assert!(!is_allowed_external_url(bad), "should reject {bad:?}");
        }
    }

    #[test]
    fn parses_oauth_callbacks() {
        let r = parse_callback("GET /callback?code=abc%2D123&state=x HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        assert_eq!(r.0.as_deref(), Some("abc-123"));
        let e = parse_callback("GET /callback?error=access_denied&error_description=No+autorizado HTTP/1.1").unwrap();
        assert_eq!(e.1.as_deref(), Some("access_denied"));
        assert!(parse_callback("GET /otra?code=1 HTTP/1.1").is_none());
        assert!(parse_callback("POST /callback?code=1 HTTP/1.1").is_none());
        assert!(parse_callback("").is_none());
        assert!(parse_callback("GET").is_none());
        let long = format!("GET /callback?code={} HTTP/1.1", "a".repeat(5000));
        assert_eq!(parse_callback(&long).unwrap().0, None);
    }

    #[test]
    fn percent_decoding_is_safe_with_truncated_input() {
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("%"), "%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("%41%42"), "AB");
        assert_eq!(percent_decode("a+b"), "a b");
    }

    #[test]
    fn loopback_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            handle_connection(s)
        });
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(b"GET /callback?code=zzz HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut resp = String::new();
        c.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200"));
        assert_eq!(h.join().unwrap().unwrap().0.as_deref(), Some("zzz"));
    }

    #[test]
    fn a_second_login_cannot_start_while_one_is_active() {
        ACTIVE.store(false, Ordering::SeqCst);
        assert!(try_begin().is_ok());
        assert!(try_begin().unwrap_err().contains("en curso"));
        ACTIVE.store(false, Ordering::SeqCst);
        assert!(try_begin().is_ok());
        ACTIVE.store(false, Ordering::SeqCst);
    }
}
