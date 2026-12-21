//! Instalar, actualizar y restaurar apps de la suite.
//!
//! La interfaz solo dice QUÉ app (id de la lista cerrada) y QUÉ archivo del catálogo (`slot`). Todo lo demás
//! (dirección, tamaño, hash, nombre) sale del catálogo guardado por Rust y se valida aquí. Nada se ejecuta si el hash
//! sha256 no coincide. Looma One convive con el actualizador de cada app: aquí no se asume que somos los únicos que
//! cambian las versiones; la interfaz vuelve a leer lo instalado al terminar.

use super::catalog::{cached_catalog_value, cache_path};
use super::deep_link::SUITE_APP_IDS;
use super::download::{self, CANCELLED, MAX_INSTALLER_BYTES};
use super::installed::SUITE_PRODUCTS;
use super::runner::{self, Kind};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

pub const PROGRESS_EVENT: &str = "looma-install-progress";
/// Versiones de instalador que se conservan por app (para poder restaurar la anterior).
const KEEP_VERSIONS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub app_id: String,
    pub product: String,
    pub version: String,
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub app_id: String,
    /// downloading · verifying · installing · done · cancelled · error
    pub phase: &'static str,
    pub received: u64,
    pub total: u64,
    pub message: Option<String>,
}

#[derive(Default)]
pub struct InstallState {
    active: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl InstallState {
    fn begin(&self, id: &str) -> Result<Arc<AtomicBool>, String> {
        let mut m = self.active.lock().map_err(|_| "Estado interno no disponible".to_string())?;
        if m.contains_key(id) {
            return Err("Ya hay una instalación de esta app en curso".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        m.insert(id.to_string(), flag.clone());
        Ok(flag)
    }
    fn end(&self, id: &str) {
        if let Ok(mut m) = self.active.lock() {
            m.remove(id);
        }
    }
    fn cancel(&self, id: &str) {
        if let Ok(m) = self.active.lock() {
            if let Some(f) = m.get(id) {
                f.store(true, Ordering::Relaxed);
            }
        }
    }
}

pub fn is_safe_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 40 && v.chars().next().is_some_and(|c| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// (mayor, menor, parche) para ordenar versiones guardadas; lo que no se entienda cuenta como 0.
fn version_key(v: &str) -> (u64, u64, u64) {
    let core = v.split(['-', '+']).next().unwrap_or(v);
    let mut p = core.split('.').map(|x| x.parse::<u64>().unwrap_or(0));
    (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0))
}

fn slot_ok_for_os(slot: &str, os: &str) -> bool {
    match os {
        "windows" => matches!(slot, "win-x64-exe" | "win-x64"),
        "macos" => slot == "mac-universal",
        "linux" => slot == "linux-x64-appimage",
        _ => false,
    }
}

pub fn product_for(app_id: &str) -> Option<&'static str> {
    SUITE_PRODUCTS.iter().find(|(id, _)| *id == app_id).map(|(_, p)| *p)
}

/// Decide, desde el catálogo guardado, qué descargar. Cualquier dato fuera de lo esperado es un error.
pub fn resolve_target(catalog: &Value, app_id: &str, slot: &str, os: &str) -> Result<Target, String> {
    let product = product_for(app_id).ok_or("App desconocida")?;
    if !slot_ok_for_os(slot, os) {
        return Err("Ese instalador no es para este sistema (o no se instala automáticamente)".into());
    }
    let app = catalog["apps"].as_array().and_then(|a| a.iter().find(|x| x["id"] == app_id)).ok_or("La app no está en el catálogo")?;
    let tag = app["tag"].as_str().map(String::from);
    build_target(catalog, app, app_id, product, slot, os, tag)
}

/// Qué descargar para actualizar Looma One misma, desde la entrada `launcher` del catálogo. Sin etiqueta explícita se usa
/// `v<versión>` (así publica el sitio los lanzamientos de GitHub).
pub fn resolve_launcher_target(catalog: &Value, slot: &str, os: &str) -> Result<Target, String> {
    if !slot_ok_for_os(slot, os) {
        return Err("Ese instalador no es para este sistema (o no se instala automáticamente)".into());
    }
    let l = &catalog["launcher"];
    if !l.is_object() {
        return Err("El catálogo no trae la actualización de Looma One".into());
    }
    let tag = match (l["tag"].as_str(), l["version"].as_str()) {
        (Some(t), _) => Some(t.to_string()),
        (None, Some(v)) if is_safe_version(v) => Some(format!("v{v}")),
        _ => None,
    };
    build_target(catalog, l, SELF_ID, SELF_PRODUCT, slot, os, tag)
}

/// Identificador y nombre de producto de Looma One como destino de su propia actualización.
pub const SELF_ID: &str = "looma-one";
pub const SELF_PRODUCT: &str = "Looma One";

fn build_target(catalog: &Value, app: &Value, app_id: &str, product: &str, slot: &str, os: &str, tag: Option<String>) -> Result<Target, String> {
    if app["status"] != "available" {
        return Err("Esta app todavía no está disponible".into());
    }
    let version = app["version"].as_str().filter(|v| is_safe_version(v)).ok_or("Versión no válida en el catálogo")?;
    let file = &app["platforms"][slot];
    let file_name = file["fileName"].as_str().filter(|n| download::is_safe_file_name(n)).ok_or("Nombre de archivo no válido en el catálogo")?;
    let kind = runner::kind_from_name(file_name).filter(|k| runner::kind_matches_os(*k, os)).ok_or("Tipo de instalador no válido para este sistema")?;
    let size = file["sizeBytes"].as_u64().filter(|s| (1..=MAX_INSTALLER_BYTES).contains(s)).ok_or("Tamaño no válido en el catálogo")?;
    let sha256 = file["sha256"].as_str().filter(|h| download::is_sha256_hex(h)).ok_or("El catálogo aún no tiene un hash verificable para este instalador")?;
    let url = match (app["repo"].as_str(), tag.as_deref()) {
        (Some(repo), Some(tag)) => download::release_url(repo, tag, file_name),
        _ => catalog["cdnBaseUrl"].as_str().zip(file["path"].as_str()).and_then(|(b, p)| download::cdn_url(b, p)),
    }
    .ok_or("No se pudo construir una dirección de descarga segura")?;
    Ok(Target {
        app_id: app_id.to_string(),
        product: product.to_string(),
        version: version.to_string(),
        file_name: file_name.to_string(),
        size,
        sha256: sha256.to_ascii_lowercase(),
        url,
        kind,
    })
}

// ---- Caché de instaladores: <base>/<app>/<versión>/<archivo> + <archivo>.sha256 ----

fn version_dir(base: &Path, app_id: &str, version: &str) -> PathBuf {
    base.join(app_id).join(version)
}

fn sidecar(file: &Path) -> PathBuf {
    let mut n = file.as_os_str().to_owned();
    n.push(".sha256");
    PathBuf::from(n)
}

/// ¿Hay ya un archivo en disco cuyo hash coincide con el esperado? (se recalcula: no se confía en el nombre)
fn cached_file_is_valid(file: &Path, expected_sha: &str) -> bool {
    let Ok(side) = std::fs::read_to_string(sidecar(file)) else { return false };
    if !side.trim().eq_ignore_ascii_case(expected_sha) {
        return false;
    }
    std::fs::File::open(file).ok().and_then(|f| download::sha256_hex_of(f).ok()).is_some_and(|h| h.eq_ignore_ascii_case(expected_sha))
}

pub fn cached_versions_in(base: &Path, app_id: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(base.join(app_id))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_safe_version(n))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(version_key(x)));
    v
}

fn prune_old(base: &Path, app_id: &str, keep: usize) {
    for old in cached_versions_in(base, app_id).into_iter().skip(keep) {
        let _ = std::fs::remove_dir_all(version_dir(base, app_id, &old));
    }
}

type Emit<'a> = &'a dyn Fn(ProgressEvent);

fn ev(app_id: &str, phase: &'static str, received: u64, total: u64, message: Option<String>) -> ProgressEvent {
    ProgressEvent { app_id: app_id.to_string(), phase, received, total, message }
}

fn finish_err(app_id: &str, err: String, emit: Emit) -> String {
    if err == CANCELLED {
        emit(ev(app_id, "cancelled", 0, 0, None));
    } else {
        emit(ev(app_id, "error", 0, 0, Some(err.clone())));
    }
    err
}

/// Descarga real a un archivo `.part` que solo se renombra si el hash coincide.
fn real_download(t: &Target, part: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
    let reader = download::open_download(&t.url)?;
    let file = std::fs::File::create(part).map_err(|_| "No se pudo crear el archivo de descarga".to_string())?;
    download::copy_verified(reader, std::io::BufWriter::new(file), t.size, &t.sha256, cancel, progress)
}

pub type DownloadFn<'a> = &'a dyn Fn(&Target, &Path, &AtomicBool, &mut dyn FnMut(u64)) -> Result<(), String>;
pub type RunFn<'a> = &'a dyn Fn(&Path, Kind, &str) -> Result<(), String>;

/// Flujo completo con descarga y ejecución inyectables (así se prueba sin red ni instaladores reales).
pub fn perform_install(base: &Path, t: &Target, cancel: &AtomicBool, emit: Emit, download_fn: DownloadFn, run: RunFn) -> Result<(), String> {
    let work = || -> Result<(), String> {
        let dir = version_dir(base, &t.app_id, &t.version);
        std::fs::create_dir_all(&dir).map_err(|_| "No se pudo crear la carpeta de descargas".to_string())?;
        let file = dir.join(&t.file_name);

        emit(ev(&t.app_id, "downloading", 0, t.size, None));
        if cached_file_is_valid(&file, &t.sha256) {
            emit(ev(&t.app_id, "verifying", t.size, t.size, None));
        } else {
            let part = dir.join(format!("{}.part", t.file_name));
            let _ = std::fs::remove_file(&part);
            let mut last = 0u64;
            let res = download_fn(t, &part, cancel, &mut |n| {
                // Se avisa como mucho una vez por cada ~1 % para no saturar la interfaz.
                if n == t.size || n.saturating_sub(last) >= t.size / 100 {
                    last = n;
                    emit(ev(&t.app_id, "downloading", n, t.size, None));
                }
            });
            if let Err(e) = res {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
            emit(ev(&t.app_id, "verifying", t.size, t.size, None));
            std::fs::rename(&part, &file).map_err(|_| "No se pudo guardar el instalador".to_string())?;
            std::fs::write(sidecar(&file), &t.sha256).map_err(|_| "No se pudo guardar la verificación".to_string())?;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.to_string());
        }
        emit(ev(&t.app_id, "installing", t.size, t.size, None));
        run(&file, t.kind, &t.product)?;
        prune_old(base, &t.app_id, KEEP_VERSIONS);
        Ok(())
    };
    match work() {
        Ok(()) => {
            emit(ev(&t.app_id, "done", t.size, t.size, None));
            Ok(())
        }
        Err(e) => Err(finish_err(&t.app_id, e, emit)),
    }
}

/// Reinstala una versión guardada (restaurar), volviendo a comprobar su hash contra el registro guardado.
pub fn perform_rollback(base: &Path, app_id: &str, version: &str, os: &str, emit: Emit, run: RunFn) -> Result<(), String> {
    let product = product_for(app_id).ok_or("App desconocida")?;
    if !is_safe_version(version) {
        return Err("Versión no válida".into());
    }
    let work = || -> Result<(), String> {
        let dir = version_dir(base, app_id, version);
        let (file, kind) = std::fs::read_dir(&dir)
            .map_err(|_| "No hay un instalador guardado de esa versión".to_string())?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let kind = runner::kind_from_name(&name).filter(|k| runner::kind_matches_os(*k, os))?;
                Some((e.path(), kind))
            })
            .next()
            .ok_or("No hay un instalador guardado de esa versión")?;
        let expected = std::fs::read_to_string(sidecar(&file)).map_err(|_| "Falta el registro de verificación".to_string())?;
        if !download::is_sha256_hex(expected.trim()) || !cached_file_is_valid(&file, expected.trim()) {
            return Err("El instalador guardado no pasa la verificación sha256".into());
        }
        emit(ev(app_id, "installing", 0, 0, None));
        run(&file, kind, product)
    };
    match work() {
        Ok(()) => {
            emit(ev(app_id, "done", 0, 0, None));
            Ok(())
        }
        Err(e) => Err(finish_err(app_id, e, emit)),
    }
}

fn installers_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_cache_dir().map(|d| d.join("installers")).map_err(|_| "No se pudo ubicar la carpeta de caché".to_string())
}

fn emitter(app: &AppHandle) -> impl Fn(ProgressEvent) + Send + Sync + 'static {
    let app = app.clone();
    move |e| {
        let _ = app.emit(PROGRESS_EVENT, e);
    }
}

#[tauri::command]
pub async fn install_app(app: AppHandle, state: State<'_, InstallState>, app_id: String, slot: String) -> Result<String, String> {
    let catalog = cached_catalog_value(&cache_path(&app)?).ok_or("El catálogo no está disponible. Busca novedades con conexión e inténtalo de nuevo")?;
    let target = resolve_target(&catalog, &app_id, &slot, std::env::consts::OS)?;
    let base = installers_dir(&app)?;
    let cancel = state.begin(&app_id)?;
    let version = target.version.clone();
    let handle = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let emit = emitter(&handle);
        perform_install(&base, &target, &cancel, &emit, &real_download, &|p, k, prod| runner::run_installer(p, k, prod))
    })
    .await
    .map_err(|_| "La instalación se interrumpió".to_string());
    state.end(&app_id);
    res??;
    Ok(version)
}

/// Actualiza Looma One misma con el instalador de su entrada `launcher` del catálogo (mismas comprobaciones: tamaño,
/// sha256, dirección segura). Al terminar, Looma One se cierra para que el instalador pueda reemplazarla.
#[tauri::command]
pub async fn self_update(app: AppHandle, state: State<'_, InstallState>, slot: String) -> Result<String, String> {
    if crate::commands::settings::is_portable() {
        return Err("La edición portable no se actualiza sola: descarga la versión nueva desde getlooma.one.".into());
    }
    let catalog = cached_catalog_value(&cache_path(&app)?).ok_or("El catálogo no está disponible. Busca novedades con conexión e inténtalo de nuevo")?;
    let target = resolve_launcher_target(&catalog, &slot, std::env::consts::OS)?;
    if target.version == app.package_info().version.to_string() {
        return Err("Ya tienes esta versión de Looma One.".into());
    }
    let base = installers_dir(&app)?;
    let cancel = state.begin(SELF_ID)?;
    let version = target.version.clone();
    let handle = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let emit = emitter(&handle);
        perform_install(&base, &target, &cancel, &emit, &real_download, &|p, k, prod| runner::run_installer_detached(p, k, prod))
    })
    .await
    .map_err(|_| "La actualización se interrumpió".to_string());
    state.end(SELF_ID);
    res??;
    // Un instante para que la interfaz muestre el aviso; después se cierra para liberar los archivos.
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        h.exit(0);
    });
    Ok(version)
}

#[tauri::command]
pub async fn rollback_app(app: AppHandle, state: State<'_, InstallState>, app_id: String, version: String) -> Result<String, String> {
    let base = installers_dir(&app)?;
    state.begin(&app_id)?;
    let (id, ver, handle) = (app_id.clone(), version.clone(), app.clone());
    let res = tauri::async_runtime::spawn_blocking(move || {
        let emit = emitter(&handle);
        perform_rollback(&base, &id, &ver, std::env::consts::OS, &emit, &|p, k, prod| runner::run_installer(p, k, prod))
    })
    .await
    .map_err(|_| "La restauración se interrumpió".to_string());
    state.end(&app_id);
    res??;
    Ok(version)
}

#[tauri::command]
pub fn cancel_install(state: State<'_, InstallState>, app_id: String) {
    if SUITE_APP_IDS.contains(&app_id.as_str()) {
        state.cancel(&app_id);
    }
}

/// Versiones de instalador guardadas (de la más nueva a la más vieja), para ofrecer «restaurar».
#[tauri::command]
pub fn cached_versions(app: AppHandle, app_id: String) -> Vec<String> {
    if !SUITE_APP_IDS.contains(&app_id.as_str()) {
        return vec![];
    }
    installers_dir(&app).map(|b| cached_versions_in(&b, &app_id)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    const SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"; // sha256("hello")

    fn catalog() -> Value {
        json!({
            "cdnBaseUrl": "https://cdn.getlooma.one",
            "apps": [
                { "id": "looma-docs", "status": "available", "version": "0.2.0", "repo": "Boxode/looma-docs", "tag": "v0.2.0",
                  "platforms": {
                    "win-x64-exe": { "fileName": "Looma.Docs_0.2.0_x64-setup.exe", "sizeBytes": 5, "sha256": SHA, "path": "x" },
                    "win-x64": { "fileName": "Looma.Docs_0.2.0_x64_en-US.msi", "sizeBytes": 5, "sha256": "PENDING_RELEASE_BUILD_HASH" },
                    "win-x64-portable": { "fileName": "p.zip", "sizeBytes": 5, "sha256": SHA },
                    "mac-universal": { "fileName": "Looma.Docs_0.2.0_universal.dmg", "sizeBytes": 5, "sha256": SHA }
                  } },
                { "id": "looma-sheets", "status": "coming_soon", "version": "0.1.0", "platforms": { "win-x64-exe": { "fileName": "s.exe", "sizeBytes": 5, "sha256": SHA } } },
                { "id": "looma-pdf", "status": "available", "version": "0.1.0", "platforms": { "win-x64-exe": { "fileName": "pdf.exe", "sizeBytes": 5, "sha256": SHA, "path": "releases/looma-pdf/v0.1.0/pdf.exe" } } }
            ]
        })
    }

    fn launcher_catalog(sha: &str, tag: Option<&str>) -> Value {
        let mut l = serde_json::json!({
            "id": "looma-one", "version": "0.2.0", "status": "available", "repo": "Boxode/looma-one",
            "platforms": { "win-x64-exe": { "fileName": "Looma-One-Setup-0.2.0.exe", "sizeBytes": 22_400_000u64, "sha256": sha, "path": "releases/looma-one/v0.2.0/Looma-One-Setup-0.2.0.exe" } }
        });
        if let Some(t) = tag {
            l["tag"] = t.into();
        }
        serde_json::json!({ "cdnBaseUrl": "https://cdn.getlooma.one", "launcher": l, "apps": [] })
    }

    #[test]
    fn looma_one_updates_itself_only_from_a_verifiable_catalog_entry() {
        let good = "a".repeat(64);
        let t = resolve_launcher_target(&launcher_catalog(&good, None), "win-x64-exe", "windows").unwrap();
        assert_eq!((t.app_id.as_str(), t.product.as_str(), t.version.as_str()), ("looma-one", "Looma One", "0.2.0"));
        assert_eq!(t.url, "https://github.com/Boxode/looma-one/releases/download/v0.2.0/Looma-One-Setup-0.2.0.exe");
        // Con etiqueta explícita se usa esa.
        assert!(resolve_launcher_target(&launcher_catalog(&good, Some("v0.2.0")), "win-x64-exe", "windows").unwrap().url.contains("/v0.2.0/"));
        // Hash pendiente (aún no hay compilación real), sistema equivocado, ranura equivocada, sin launcher: no se instala.
        assert!(resolve_launcher_target(&launcher_catalog("PENDING_RELEASE_BUILD_HASH", None), "win-x64-exe", "windows").unwrap_err().contains("hash"));
        assert!(resolve_launcher_target(&launcher_catalog(&good, None), "win-x64-exe", "macos").is_err());
        assert!(resolve_launcher_target(&launcher_catalog(&good, None), "win-x64", "windows").is_err());
        assert!(resolve_launcher_target(&serde_json::json!({ "apps": [] }), "win-x64-exe", "windows").is_err());
        let mut bad = launcher_catalog(&good, Some("v0.2.0/../x"));
        bad["launcher"]["platforms"]["win-x64-exe"]["fileName"] = "..\\evil.exe".into();
        assert!(resolve_launcher_target(&bad, "win-x64-exe", "windows").is_err());
        // Una app de la suite no se puede pedir como «looma-one» ni al revés.
        assert!(resolve_target(&launcher_catalog(&good, None), "looma-one", "win-x64-exe", "windows").is_err());
    }

    #[test]
    fn resolves_a_valid_target_from_the_catalog() {
        let t = resolve_target(&catalog(), "looma-docs", "win-x64-exe", "windows").unwrap();
        assert_eq!((t.version.as_str(), t.size, t.kind), ("0.2.0", 5, Kind::Exe));
        assert_eq!(t.url, "https://github.com/Boxode/looma-docs/releases/download/v0.2.0/Looma.Docs_0.2.0_x64-setup.exe");
        assert_eq!(t.product, "Looma Docs");
        let cdn = resolve_target(&catalog(), "looma-pdf", "win-x64-exe", "windows").unwrap();
        assert_eq!(cdn.url, "https://cdn.getlooma.one/releases/looma-pdf/v0.1.0/pdf.exe");
    }

    #[test]
    fn refuses_anything_unexpected() {
        let c = catalog();
        let cases = [
            ("looma-docs", "win-x64", "windows", "hash verificable"),
            ("looma-docs", "win-x64-portable", "windows", "este sistema"),
            ("looma-docs", "mac-universal", "windows", "este sistema"),
            ("looma-docs", "win-x64-exe", "freebsd", "este sistema"),
            ("looma-docs", "../../x", "windows", "este sistema"),
            ("looma-sheets", "win-x64-exe", "windows", "todavía no"),
            ("looma-nope", "win-x64-exe", "windows", "desconocida"),
            ("looma-slides", "win-x64-exe", "windows", "catálogo"),
        ];
        for (id, slot, os, msg) in cases {
            let e = resolve_target(&c, id, slot, os).unwrap_err();
            assert!(e.contains(msg), "{id} {slot} {os}: {e}");
        }
    }

    #[test]
    fn a_tampered_catalog_is_rejected() {
        for (field, value) in [("fileName", json!("..\\evil.exe")), ("fileName", json!("a/b.exe")), ("sizeBytes", json!(0)), ("sizeBytes", json!(MAX_INSTALLER_BYTES + 1)), ("sizeBytes", json!("5")), ("sha256", json!("abc"))] {
            let mut c = catalog();
            c["apps"][0]["platforms"]["win-x64-exe"][field] = value.clone();
            assert!(resolve_target(&c, "looma-docs", "win-x64-exe", "windows").is_err(), "{field}={value}");
        }
        let mut c = catalog();
        c["apps"][0]["version"] = json!("1.0/../x");
        assert!(resolve_target(&c, "looma-docs", "win-x64-exe", "windows").is_err());
        let mut c = catalog();
        c["apps"][0]["repo"] = json!("evil/../repo");
        assert!(resolve_target(&c, "looma-docs", "win-x64-exe", "windows").is_err());
        let mut c = catalog();
        c["apps"][2]["platforms"]["win-x64-exe"]["path"] = json!("../../etc/x");
        assert!(resolve_target(&c, "looma-pdf", "win-x64-exe", "windows").is_err());
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("looma-one-install-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn target(version: &str) -> Target {
        let mut t = resolve_target(&catalog(), "looma-docs", "win-x64-exe", "windows").unwrap();
        t.version = version.to_string();
        t
    }

    /// Descarga falsa que escribe «hello» (cuyo sha256 es SHA).
    fn fake_download(_: &Target, part: &Path, _: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        std::fs::write(part, b"hello").unwrap();
        progress(5);
        Ok(())
    }

    #[test]
    fn full_flow_downloads_installs_and_reports_phases() {
        let base = tmp("flow");
        let events = Mutex::new(vec![]);
        let ran = Mutex::new(vec![]);
        let t = target("0.2.0");
        perform_install(&base, &t, &AtomicBool::new(false), &|e| events.lock().unwrap().push(e.phase), &fake_download, &|p, k, prod| {
            ran.lock().unwrap().push((p.file_name().unwrap().to_string_lossy().into_owned(), k, prod.to_string()));
            Ok(())
        })
        .unwrap();
        assert_eq!(*events.lock().unwrap().first().unwrap(), "downloading");
        assert_eq!(*events.lock().unwrap().last().unwrap(), "done");
        assert!(events.lock().unwrap().contains(&"installing"));
        assert_eq!(*ran.lock().unwrap(), vec![("Looma.Docs_0.2.0_x64-setup.exe".to_string(), Kind::Exe, "Looma Docs".to_string())]);
        assert_eq!(cached_versions_in(&base, "looma-docs"), vec!["0.2.0"]);
    }

    #[test]
    fn a_valid_cached_file_is_not_downloaded_again() {
        let base = tmp("cached");
        let t = target("0.2.0");
        perform_install(&base, &t, &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Ok(())).unwrap();
        let downloads = Mutex::new(0);
        perform_install(&base, &t, &AtomicBool::new(false), &|_| {}, &|a, b, c, d| { *downloads.lock().unwrap() += 1; fake_download(a, b, c, d) }, &|_, _, _| Ok(())).unwrap();
        assert_eq!(*downloads.lock().unwrap(), 0);
    }

    #[test]
    fn a_corrupted_cached_file_is_downloaded_again() {
        let base = tmp("corrupt");
        let t = target("0.2.0");
        perform_install(&base, &t, &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Ok(())).unwrap();
        std::fs::write(version_dir(&base, "looma-docs", "0.2.0").join(&t.file_name), b"tampered").unwrap();
        let downloads = Mutex::new(0);
        perform_install(&base, &t, &AtomicBool::new(false), &|_| {}, &|a, b, c, d| { *downloads.lock().unwrap() += 1; fake_download(a, b, c, d) }, &|_, _, _| Ok(())).unwrap();
        assert_eq!(*downloads.lock().unwrap(), 1);
    }

    #[test]
    fn a_failed_download_never_runs_the_installer_and_leaves_no_partial_file() {
        let base = tmp("faildl");
        let t = target("0.2.0");
        let ran = Mutex::new(false);
        let events = Mutex::new(vec![]);
        let err = perform_install(&base, &t, &AtomicBool::new(false), &|e| events.lock().unwrap().push((e.phase, e.message)), &|_, part, _, _| { std::fs::write(part, b"x").unwrap(); Err("La verificación sha256 falló".into()) }, &|_, _, _| { *ran.lock().unwrap() = true; Ok(()) }).unwrap_err();
        assert!(err.contains("sha256"));
        assert!(!*ran.lock().unwrap());
        assert_eq!(events.lock().unwrap().last().unwrap().0, "error");
        let dir = version_dir(&base, "looma-docs", "0.2.0");
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn cancelling_is_reported_as_cancelled_not_error() {
        let base = tmp("cancel");
        let events = Mutex::new(vec![]);
        let err = perform_install(&base, &target("0.2.0"), &AtomicBool::new(false), &|e| events.lock().unwrap().push(e.phase), &|_, _, _, _| Err(CANCELLED.into()), &|_, _, _| Ok(())).unwrap_err();
        assert_eq!(err, CANCELLED);
        assert_eq!(*events.lock().unwrap().last().unwrap(), "cancelled");
    }

    #[test]
    fn a_failed_install_keeps_the_verified_installer_for_retry() {
        let base = tmp("failrun");
        let err = perform_install(&base, &target("0.2.0"), &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Err("código 5".into())).unwrap_err();
        assert_eq!(err, "código 5");
        assert_eq!(cached_versions_in(&base, "looma-docs"), vec!["0.2.0"]);
    }

    #[test]
    fn only_the_two_newest_versions_are_kept() {
        let base = tmp("prune");
        for v in ["0.1.0", "0.9.0", "0.10.0", "0.2.0"] {
            perform_install(&base, &target(v), &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Ok(())).unwrap();
        }
        assert_eq!(cached_versions_in(&base, "looma-docs"), vec!["0.10.0", "0.9.0"], "ordena por número, no por texto");
    }

    #[test]
    fn rollback_reinstalls_a_verified_cached_version() {
        let base = tmp("rollback");
        perform_install(&base, &target("0.1.0"), &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Ok(())).unwrap();
        let ran = Mutex::new(vec![]);
        perform_rollback(&base, "looma-docs", "0.1.0", "windows", &|_| {}, &|p, k, _| { ran.lock().unwrap().push((p.to_path_buf(), k)); Ok(()) }).unwrap();
        assert_eq!(ran.lock().unwrap().len(), 1);
        assert_eq!(ran.lock().unwrap()[0].1, Kind::Exe);
    }

    #[test]
    fn rollback_refuses_tampered_or_missing_versions() {
        let base = tmp("rollbad");
        perform_install(&base, &target("0.1.0"), &AtomicBool::new(false), &|_| {}, &fake_download, &|_, _, _| Ok(())).unwrap();
        std::fs::write(version_dir(&base, "looma-docs", "0.1.0").join("Looma.Docs_0.2.0_x64-setup.exe"), b"tampered").unwrap();
        let never = |_: &Path, _: Kind, _: &str| -> Result<(), String> { panic!("no debe ejecutarse") };
        assert!(perform_rollback(&base, "looma-docs", "0.1.0", "windows", &|_| {}, &never).unwrap_err().contains("sha256"));
        assert!(perform_rollback(&base, "looma-docs", "9.9.9", "windows", &|_| {}, &never).is_err());
        assert!(perform_rollback(&base, "looma-docs", "../../x", "windows", &|_| {}, &never).is_err());
        assert!(perform_rollback(&base, "looma-docs", "0.1.0", "linux", &|_| {}, &never).is_err(), "el tipo no corresponde al sistema");
        assert!(perform_rollback(&base, "nope", "0.1.0", "windows", &|_| {}, &never).is_err());
    }

    #[test]
    fn only_one_operation_per_app_at_a_time() {
        let s = InstallState::default();
        let flag = s.begin("looma-docs").unwrap();
        assert!(s.begin("looma-docs").is_err());
        assert!(s.begin("looma-pdf").is_ok());
        s.cancel("looma-docs");
        assert!(flag.load(Ordering::Relaxed));
        s.end("looma-docs");
        assert!(s.begin("looma-docs").is_ok());
    }

    #[test]
    fn version_ordering_is_numeric() {
        assert!(version_key("0.10.0") > version_key("0.9.0"));
        assert!(version_key("1.0.0-rc.1") == version_key("1.0.0"));
        assert!(is_safe_version("0.1.0") && is_safe_version("1.0.0-rc.1") && !is_safe_version("../1") && !is_safe_version("v1") && !is_safe_version(""));
    }
}
