//! Cuenta compartida con las apps de la suite.
//!
//! Se inicia sesión una sola vez, en Looma One. La interfaz publica aquí SOLO la identidad (nombre, correo, foto)
//! y el gateway la entrega a cada app con su token (`GET /account`). Nunca se comparte la sesión de Supabase:
//! ni el access token ni el refresh token salen de la ventana de Looma One (Supabase rota los refresh tokens y
//! compartirlos entre procesos revoca la sesión). La identidad vive sólo en memoria: al cerrar Looma One se pierde.

use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

const MAX_AVATAR_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub id: String,
    pub email: String,
    pub name: String,
    pub provider: String,
    /// Foto ya descargada y validada, como `data:` URL (las apps no tocan la red ni necesitan CSP especial).
    pub avatar: Option<String>,
}

static PROFILE: Mutex<Option<Profile>> = Mutex::new(None);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub id: String,
    pub email: String,
    pub name: String,
    pub provider: String,
    pub avatar_url: Option<String>,
}

fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(max).collect()
}

pub fn validate(input: &ProfileInput) -> Result<Profile, String> {
    let id = clean(&input.id, 64);
    if id.is_empty() {
        return Err("Falta el identificador de la cuenta.".to_string());
    }
    let email = clean(&input.email, 254);
    let name = clean(&input.name, 80);
    Ok(Profile { id, email: email.clone(), name: if name.is_empty() { email.split('@').next().unwrap_or("").to_string() } else { name }, provider: clean(&input.provider, 30), avatar: None })
}

/// Sólo `https`, sin direcciones IP ni `localhost` (la URL viene de los datos del proveedor de acceso, pero no se confía en ella).
pub fn avatar_url_ok(raw: &str) -> bool {
    if raw.len() > 500 {
        return false;
    }
    let Ok(u) = url::Url::parse(raw) else { return false };
    if u.scheme() != "https" {
        return false;
    }
    match u.host() {
        Some(url::Host::Domain(d)) => !(d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local") || d.ends_with(".internal")),
        _ => false,
    }
}

/// Sólo PNG, JPEG, GIF o WebP (nunca SVG: puede llevar scripts). Devuelve el tipo MIME.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn fetch_avatar(url: &str) -> Option<String> {
    if !avatar_url_ok(url) {
        return None;
    }
    let agent = ureq::AgentBuilder::new().redirects(2).timeout(Duration::from_secs(8)).build();
    let resp = agent.get(url).set("User-Agent", "LoomaOne").call().ok()?;
    let mut buf = Vec::new();
    resp.into_reader().take(MAX_AVATAR_BYTES + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > MAX_AVATAR_BYTES {
        return None;
    }
    let mime = image_mime(&buf)?;
    Some(format!("data:{mime};base64,{}", base64(&buf)))
}

pub fn current() -> Option<Profile> {
    PROFILE.lock().ok().and_then(|g| g.clone())
}

/// Lo que ve una app en `GET /account`.
pub fn to_json(p: Option<&Profile>) -> Value {
    match p {
        None => json!({ "signedIn": false }),
        Some(p) => json!({ "signedIn": true, "id": p.id, "email": p.email, "name": p.name, "provider": p.provider, "avatar": p.avatar }),
    }
}

pub fn current_json() -> Value {
    to_json(current().as_ref())
}

fn set(p: Option<Profile>) {
    if let Ok(mut g) = PROFILE.lock() {
        *g = p;
    }
}

/// La interfaz de Looma One llama aquí cada vez que cambia la sesión (`None` al cerrar sesión).
#[tauri::command]
pub fn account_publish(profile: Option<ProfileInput>) -> Result<(), String> {
    let Some(input) = profile else {
        set(None);
        return Ok(());
    };
    let p = validate(&input)?;
    let same_user_avatar = current().filter(|c| c.id == p.id).and_then(|c| c.avatar);
    let id = p.id.clone();
    set(Some(Profile { avatar: same_user_avatar, ..p }));
    if let Some(url) = input.avatar_url {
        // La foto se descarga aparte para no retrasar el inicio de sesión; sólo se guarda si sigue siendo la misma cuenta.
        std::thread::spawn(move || {
            if let Some(data) = fetch_avatar(&url) {
                if let Ok(mut g) = PROFILE.lock() {
                    if let Some(cur) = g.as_mut().filter(|c| c.id == id) {
                        cur.avatar = Some(data);
                    }
                }
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str) -> ProfileInput {
        ProfileInput { id: "u1".into(), email: "ana@example.com".into(), name: name.into(), provider: "google".into(), avatar_url: None }
    }

    #[test]
    fn the_profile_is_cleaned_and_named_after_the_email_if_needed() {
        assert_eq!(validate(&input("Ana\u{0}  Pérez")).unwrap().name, "Ana  Pérez");
        assert_eq!(validate(&input("   ")).unwrap().name, "ana");
        let mut bad = input("x");
        bad.id = " \n".into();
        assert!(validate(&bad).is_err());
        assert_eq!(validate(&input(&"n".repeat(300))).unwrap().name.chars().count(), 80);
    }

    #[test]
    fn only_public_https_avatar_urls_are_fetched() {
        assert!(avatar_url_ok("https://lh3.googleusercontent.com/a/photo=s96"));
        for bad in ["http://example.com/a.png", "https://127.0.0.1/a.png", "https://[::1]/a.png", "https://localhost/a.png", "https://x.local/a.png", "file:///c:/a.png", "javascript:alert(1)", &format!("https://e.com/{}", "a".repeat(600))] {
            assert!(!avatar_url_ok(bad), "{bad}");
        }
    }

    #[test]
    fn only_real_raster_images_are_accepted() {
        assert_eq!(image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]), Some("image/png"));
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_mime(b"GIF89a.."), Some("image/gif"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_mime(b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>"), None);
        assert_eq!(image_mime(b"<html>"), None);
    }

    #[test]
    fn base64_matches_the_standard_vectors() {
        for (i, o) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(i.as_bytes()), o);
        }
    }

    #[test]
    fn apps_get_identity_only_never_session_tokens() {
        let p = Profile { id: "u1".into(), email: "ana@example.com".into(), name: "Ana".into(), provider: "google".into(), avatar: Some("data:image/png;base64,AA==".into()) };
        let v = to_json(Some(&p));
        assert_eq!(v["signedIn"], true);
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert!(keys.iter().all(|k| ["signedIn", "id", "email", "name", "provider", "avatar"].contains(k)), "{keys:?}");
        assert_eq!(to_json(None), json!({ "signedIn": false }));
    }
}
