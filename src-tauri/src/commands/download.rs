//! Descarga segura de instaladores.
//!
//! - Solo HTTPS y solo desde los anfitriones de la lista cerrada (GitHub Releases y el CDN de Looma). Las redirecciones
//!   se siguen a mano y CADA salto se vuelve a comprobar contra esa lista.
//! - El archivo se escribe a medida que llega y se calcula su sha256 en el mismo paso: si el tamaño o el hash no
//!   coinciden con el catálogo, no se entrega nada.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use url::Url;

/// Tope de seguridad para un instalador (el catálogo declara el tamaño real; esto limita un catálogo manipulado).
pub const MAX_INSTALLER_BYTES: u64 = 600_000_000;
/// Mensaje centinela cuando la persona cancela.
pub const CANCELLED: &str = "cancelled";

pub fn host_allowed(host: &str) -> bool {
    host == "github.com" || host == "cdn.getlooma.one" || host.ends_with(".githubusercontent.com")
}

fn name_chars(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Nombre de archivo sin separadores ni `..` (se usa para crear rutas en disco).
pub fn is_safe_file_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 150 && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && name_chars(s) && !s.contains("..")
}

fn is_safe_repo(s: &str) -> bool {
    let mut it = s.split('/');
    let (Some(owner), Some(name), None) = (it.next(), it.next(), it.next()) else { return false };
    [owner, name].iter().all(|p| !p.is_empty() && p.len() <= 100 && name_chars(p) && *p != "." && *p != "..")
}

/// `https://github.com/<owner>/<repo>/releases/download/<tag>/<archivo>`
pub fn release_url(repo: &str, tag: &str, file: &str) -> Option<String> {
    (is_safe_repo(repo) && is_safe_file_name(tag) && is_safe_file_name(file)).then(|| format!("https://github.com/{repo}/releases/download/{tag}/{file}"))
}

/// `<base>/<ruta>`: la base debe ser HTTPS en un anfitrión permitido y cada segmento de la ruta, seguro.
pub fn cdn_url(base: &str, path: &str) -> Option<String> {
    let b = Url::parse(base).ok()?;
    if b.scheme() != "https" || !b.host_str().is_some_and(host_allowed) || path.is_empty() || path.len() > 300 {
        return None;
    }
    path.split('/').all(is_safe_file_name).then(|| format!("{}/{path}", base.trim_end_matches('/')))
}

pub fn url_is_allowed(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(host_allowed) && url.username().is_empty() && url.password().is_none()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex_of(mut r: impl Read) -> std::io::Result<String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok(hex(&h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Copia `r` en `w` comprobando tamaño y sha256. `progress` recibe los bytes acumulados.
pub fn copy_verified<R: Read, W: Write>(
    mut r: R,
    mut w: W,
    expected_size: u64,
    expected_sha: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        let n = r.read(&mut buf).map_err(|_| "Se cortó la descarga".to_string())?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > expected_size {
            return Err("El archivo descargado es más grande de lo que indica el catálogo".into());
        }
        hasher.update(&buf[..n]);
        w.write_all(&buf[..n]).map_err(|_| "No se pudo escribir el archivo en disco".to_string())?;
        progress(total);
    }
    w.flush().map_err(|_| "No se pudo escribir el archivo en disco".to_string())?;
    if total != expected_size {
        return Err("La descarga quedó incompleta".into());
    }
    if !hex(&hasher.finalize()).eq_ignore_ascii_case(expected_sha) {
        return Err("La verificación sha256 falló: el archivo no coincide con el catálogo y se descartó".into());
    }
    Ok(())
}

/// Datos útiles de las cabeceras de la descarga (Hugging Face anuncia el sha256 y el tamaño reales del archivo).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Meta {
    pub linked_sha256: Option<String>,
    pub size: Option<u64>,
}

/// `ETag` de Hugging Face: `"<sha256>"` (a veces con prefijo `W/`).
pub fn parse_etag_sha256(v: &str) -> Option<String> {
    let t = v.trim().trim_start_matches("W/").trim_matches('"');
    is_sha256_hex(t).then(|| t.to_ascii_lowercase())
}

/// Abre la conexión siguiendo las redirecciones a mano (máx. 6), validando cada destino con `host_ok`.
pub fn open_download_with(start: &str, host_ok: fn(&str) -> bool) -> Result<(Box<dyn Read + Send + Sync>, Meta), String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .https_only(true)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .build();
    let mut current = Url::parse(start).map_err(|_| "Dirección de descarga no válida".to_string())?;
    let mut meta = Meta::default();
    for _ in 0..6 {
        let allowed = current.scheme() == "https" && current.host_str().is_some_and(host_ok) && current.username().is_empty() && current.password().is_none();
        if !allowed {
            return Err("La descarga apunta a un servidor no permitido".into());
        }
        let resp = match agent.get(current.as_str()).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => return Err(format!("El servidor respondió con el estado {code}")),
            Err(_) => return Err("Sin conexión con el servidor de descargas".into()),
        };
        if meta.linked_sha256.is_none() {
            meta.linked_sha256 = resp.header("x-linked-etag").and_then(parse_etag_sha256);
        }
        if meta.size.is_none() {
            meta.size = resp.header("x-linked-size").and_then(|v| v.trim().parse().ok());
        }
        if (300..400).contains(&resp.status()) {
            let loc = resp.header("Location").ok_or("Redirección sin destino")?;
            current = current.join(loc).map_err(|_| "Redirección no válida".to_string())?;
            continue;
        }
        if meta.size.is_none() {
            meta.size = resp.header("Content-Length").and_then(|v| v.trim().parse().ok());
        }
        return Ok((Box::new(resp.into_reader()), meta));
    }
    Err("Demasiadas redirecciones".into())
}

pub fn open_download(start: &str) -> Result<Box<dyn Read + Send + Sync>, String> {
    open_download_with(start, host_allowed).map(|(r, _)| r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const HELLO_SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn parses_hugging_face_etags() {
        let h = "a".repeat(64);
        assert_eq!(parse_etag_sha256(&format!("\"{h}\"")), Some(h.clone()));
        assert_eq!(parse_etag_sha256(&format!("W/\"{}\"", h.to_uppercase())), Some(h));
        for bad in ["", "\"abc\"", "not-a-hash", "\"zz\""] {
            assert!(parse_etag_sha256(bad).is_none());
        }
    }

    #[test]
    fn only_official_hosts_are_allowed() {
        for ok in ["github.com", "cdn.getlooma.one", "objects.githubusercontent.com", "release-assets.githubusercontent.com"] {
            assert!(host_allowed(ok), "{ok}");
        }
        for bad in ["", "evil.com", "github.com.evil.com", "getlooma.one", "githubusercontent.com", "evilgithubusercontent.com", "cdn.getlooma.one.evil.io", "raw.github.com"] {
            assert!(!host_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn redirect_targets_are_checked() {
        for ok in ["https://github.com/a/b", "https://objects.githubusercontent.com/x?y=1"] {
            assert!(url_is_allowed(&Url::parse(ok).unwrap()), "{ok}");
        }
        for bad in ["http://github.com/a", "https://evil.com/a", "https://user:pw@github.com/a", "ftp://github.com/a", "https://github.com@evil.com/a"] {
            assert!(!url_is_allowed(&Url::parse(bad).unwrap()), "{bad}");
        }
    }

    #[test]
    fn builds_release_and_cdn_urls_only_from_safe_parts() {
        assert_eq!(
            release_url("Boxode/looma-docs", "v0.1.0", "Looma.Docs_0.1.0_x64-setup.exe").as_deref(),
            Some("https://github.com/Boxode/looma-docs/releases/download/v0.1.0/Looma.Docs_0.1.0_x64-setup.exe")
        );
        for (repo, tag, file) in [("a/b/c", "v1", "f.exe"), ("a", "v1", "f.exe"), ("../b", "v1", "f.exe"), ("a/b", "v1/../x", "f.exe"), ("a/b", "v1", "..\\f.exe"), ("a/b", "v1", "a/f.exe"), ("a/b", "", "f.exe"), ("a/b", "v1", "f.exe?x=1")] {
            assert_eq!(release_url(repo, tag, file), None, "{repo} {tag} {file}");
        }
        assert_eq!(cdn_url("https://cdn.getlooma.one", "releases/x/v1/f.exe").as_deref(), Some("https://cdn.getlooma.one/releases/x/v1/f.exe"));
        assert_eq!(cdn_url("https://cdn.getlooma.one/", "f.exe").as_deref(), Some("https://cdn.getlooma.one/f.exe"));
        for (base, path) in [("http://cdn.getlooma.one", "f.exe"), ("https://evil.com", "f.exe"), ("https://cdn.getlooma.one", "../f.exe"), ("https://cdn.getlooma.one", "a//f.exe"), ("https://cdn.getlooma.one", "")] {
            assert_eq!(cdn_url(base, path), None, "{base} {path}");
        }
    }

    #[test]
    fn file_names_cannot_escape_the_folder() {
        assert!(is_safe_file_name("Looma.Docs_0.1.0_x64-setup.exe"));
        for bad in ["", ".hidden", "..", "a..b", "a/b", "a\\b", "a b", "a:b", "con?.exe", &"a".repeat(151)] {
            assert!(!is_safe_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn verified_copy_accepts_the_right_file() {
        let mut out = Vec::new();
        let mut last = 0;
        copy_verified(Cursor::new(b"hello"), &mut out, 5, HELLO_SHA, &AtomicBool::new(false), |n| last = n).unwrap();
        assert_eq!((out.as_slice(), last), (&b"hello"[..], 5));
        copy_verified(Cursor::new(b"hello"), Vec::new(), 5, &HELLO_SHA.to_uppercase(), &AtomicBool::new(false), |_| {}).unwrap();
    }

    #[test]
    fn verified_copy_rejects_wrong_hash_size_and_cancel() {
        let no = AtomicBool::new(false);
        assert!(copy_verified(Cursor::new(b"hellO"), Vec::new(), 5, HELLO_SHA, &no, |_| {}).unwrap_err().contains("sha256"));
        assert!(copy_verified(Cursor::new(b"hello!"), Vec::new(), 5, HELLO_SHA, &no, |_| {}).unwrap_err().contains("más grande"));
        assert!(copy_verified(Cursor::new(b"hell"), Vec::new(), 5, HELLO_SHA, &no, |_| {}).unwrap_err().contains("incompleta"));
        assert_eq!(copy_verified(Cursor::new(b"hello"), Vec::new(), 5, HELLO_SHA, &AtomicBool::new(true), |_| {}).unwrap_err(), CANCELLED);
    }

    #[test]
    fn hashes_a_stream() {
        assert_eq!(sha256_hex_of(Cursor::new(b"hello")).unwrap(), HELLO_SHA);
        assert!(is_sha256_hex(HELLO_SHA) && !is_sha256_hex("PENDING_RELEASE_BUILD_HASH") && !is_sha256_hex(&HELLO_SHA[1..]));
    }
}
