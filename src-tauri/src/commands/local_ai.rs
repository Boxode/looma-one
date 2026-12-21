//! Motor de IA local compartido por toda la suite (llama.cpp + modelos GGUF).
//!
//! Looma One descarga UNA vez el motor y los modelos en la carpeta compartida (`LoomaSuite`) y mantiene encendido un
//! único `llama-server` solo en 127.0.0.1. Seguridad:
//! - El motor se descarga de GitHub Releases y SOLO se acepta si la release publica el sha256 del paquete (`digest`):
//!   se comprueba mientras se descarga, antes de extraer nada.
//! - Los modelos solo salen de Hugging Face (lista cerrada de anfitriones). El sha256 y el tamaño reales los anuncia
//!   Hugging Face (`x-linked-etag`, `x-linked-size`); el archivo se verifica contra ellos y contra el catálogo.
//! - El servidor exige una clave aleatoria (`--api-key-file`): no queda abierto a cualquier proceso local. La clave
//!   nunca se escribe en `engine.json` ni en la línea de comandos.

use serde::Serialize;
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::download::{copy_verified, is_sha256_hex, open_download_with, Meta, CANCELLED};
use crate::commands::local_models::{self, assess, recommend, roles, sort_for_display, Catalog, CatalogModel, Hardware};
use crate::commands::paths::{join_inside, models_dir, runtime_dir};

const LOCAL_AI_PORT: u16 = 11440;
const PORT_TRIES: u16 = 20;
const ENGINE_RELEASES_API: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=30";
const ENGINE_DOWNLOAD_PREFIX: &str = "https://github.com/ggml-org/llama.cpp/releases/download/";
const MAX_ENGINE_ARCHIVE_BYTES: u64 = 250 * 1024 * 1024;
#[cfg(windows)]
const MAX_ENGINE_ENTRY_BYTES: u64 = 400 * 1024 * 1024;
const MAX_MODEL_BYTES: u64 = 120 * 1024 * 1024 * 1024;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
pub const LOCAL_AI_EVENT: &str = "local-ai-progress";

static CANCEL: AtomicBool = AtomicBool::new(false);

// ───────────────────────── Tipos para la interfaz ─────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalModelInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tier: String,
    pub size_mb: u64,
    pub min_ram_gb: u64,
    pub params_b: f64,
    pub quality: u8,
    pub installed: bool,
    pub active: bool,
    pub recommended: bool,
    /// "smooth" | "good" | "tight" | "heavy"
    pub fit: String,
    /// "fast" | "normal" | "slow" | "veryslow"
    pub speed: String,
    pub needs_gb: f64,
    pub est_tokens_per_s: f64,
    pub low_ram_now: bool,
    pub disk_ok: bool,
    /// "" | "lighter" | "stronger"
    pub role: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAiProgress {
    /// "engine" | "model" | "starting"
    pub stage: String,
    pub label: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAiStatus {
    pub system_ram_gb: u64,
    pub available_ram_gb: f64,
    pub free_disk_gb: Option<f64>,
    pub cpu_cores: usize,
    pub safe_threads: usize,
    pub os: String,
    pub supported: bool,
    pub recommended_model_id: String,
    pub engine_installed: bool,
    pub engine_version: Option<String>,
    pub running_model_id: Option<String>,
    pub endpoint_url: Option<String>,
    pub busy: bool,
    pub progress: Option<LocalAiProgress>,
    pub models: Vec<LocalModelInfo>,
    pub catalog_version: u32,
    pub catalog_updated: String,
    /// Modelos que Docs ya tiene descargados y esta carpeta no.
    pub docs_models_available: usize,
}

pub(crate) struct Inner {
    last_used: Instant,
    active_requests: usize,
    child: Option<Child>,
    running_model_id: Option<String>,
    progress: Option<LocalAiProgress>,
    port: u16,
    busy: bool,
}

/// Estado compartido del motor (se clona barato: el gateway y los comandos ven el mismo).
#[derive(Clone)]
pub struct LocalAiState(std::sync::Arc<Mutex<Inner>>);

impl Default for LocalAiState {
    fn default() -> Self {
        Self(std::sync::Arc::new(Mutex::new(Inner { last_used: Instant::now(), active_requests: 0, child: None, running_model_id: None, progress: None, port: LOCAL_AI_PORT, busy: false })))
    }
}

// ───────────────────────── Lógica pura (comprobable) ─────────────────────────

pub fn engine_host_ok(host: &str) -> bool {
    host == "github.com" || host.ends_with(".githubusercontent.com")
}

pub fn model_host_ok(host: &str) -> bool {
    host == "huggingface.co" || host.ends_with(".hf.co")
}

/// Sufijo del paquete CPU de llama.cpp para este sistema.
pub fn engine_asset_suffix_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("bin-win-cpu-x64.zip"),
        ("windows", "aarch64") => Some("bin-win-cpu-arm64.zip"),
        ("macos", "aarch64") => Some("bin-macos-arm64.tar.gz"),
        ("macos", "x86_64") => Some("bin-macos-x64.tar.gz"),
        ("linux", "x86_64") => Some("bin-ubuntu-x64.tar.gz"),
        ("linux", "aarch64") => Some("bin-ubuntu-arm64.tar.gz"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineAsset {
    pub tag: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Primera release (de la más nueva a la más antigua) que trae el paquete Y su sha256 publicado.
/// Sin hash publicado no se instala nada: no habría con qué verificarlo.
pub fn find_engine_asset(releases: &Value, suffix: &str) -> Option<EngineAsset> {
    let needle = format!("-{suffix}");
    releases.as_array()?.iter().find_map(|rel| {
        if rel.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) {
            return None;
        }
        let tag = rel.get("tag_name")?.as_str()?.to_string();
        if tag.is_empty() || tag.len() > 40 || !tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
            return None;
        }
        rel.get("assets")?.as_array()?.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            let digest = a.get("digest").and_then(|d| d.as_str()).and_then(|d| d.strip_prefix("sha256:"))?;
            let valid = name.starts_with("llama-")
                && name.ends_with(&needle)
                && url.starts_with(ENGINE_DOWNLOAD_PREFIX)
                && url.ends_with(&format!("/{name}"))
                && !url.contains(['?', '#', '@', ' '])
                && size > 0
                && size <= MAX_ENGINE_ARCHIVE_BYTES
                && is_sha256_hex(digest);
            valid.then(|| EngineAsset { tag: tag.clone(), url: url.to_string(), size, sha256: digest.to_ascii_lowercase() })
        })
    })
}

/// Un modelo está instalado si el archivo pesa al menos el 90 % de lo que dice el catálogo.
pub fn model_file_ok(len: u64, size_mb: u64) -> bool {
    len >= size_mb * 1_000_000 / 10 * 9
}

/// Comprueba lo que anuncia Hugging Face contra el catálogo y devuelve (sha256, bytes).
pub fn expected_for_model(meta: &Meta, model: &CatalogModel) -> Result<(String, u64), String> {
    let sha = meta.linked_sha256.clone().ok_or("Hugging Face no publicó el sha256 de este modelo; no se puede verificar y no se instalará.")?;
    let size = meta.size.ok_or("No se pudo conocer el tamaño real del modelo.")?;
    let nominal = model.size_mb * 1_000_000;
    if size > MAX_MODEL_BYTES || size < nominal / 100 * 85 || size > nominal / 100 * 125 {
        return Err("El tamaño del modelo no coincide con el catálogo; se canceló por seguridad.".to_string());
    }
    Ok((sha, size))
}

/// Argumentos de `llama-server`. La clave va en un archivo, nunca en la línea de comandos.
pub fn server_args(model: &Path, port: u16, threads: usize, key_file: &Path) -> Vec<String> {
    vec![
        "-m".into(),
        model.to_string_lossy().into_owned(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string(),
        "-t".into(),
        threads.to_string(),
        "-c".into(),
        "4096".into(),
        "--no-webui".into(),
        "--api-key-file".into(),
        key_file.to_string_lossy().into_owned(),
    ]
}

pub fn safe_threads_for(cores: usize) -> usize {
    (cores / 2).clamp(2, 6)
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn new_api_key() -> Result<String, String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|_| "No se pudo generar una clave segura".to_string())?;
    Ok(to_hex(&b))
}

// ───────────────────────── Disco, hardware y catálogo ─────────────────────────

fn server_exe_path() -> PathBuf {
    runtime_dir().join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" })
}
/// Clave del motor (solo la usa el gateway; nunca sale de este equipo ni llega a las apps).
pub(crate) fn chat_key() -> Result<String, ()> {
    std::fs::read_to_string(key_path()).map(|k| k.trim().to_string()).ok().filter(|k| !k.is_empty()).ok_or(())
}

pub(crate) fn key_path() -> PathBuf {
    runtime_dir().join("engine.key")
}
fn engine_version_path() -> PathBuf {
    runtime_dir().join("engine.version")
}
fn last_model_path() -> PathBuf {
    crate::commands::paths::suite_dir().join("last-model.txt")
}
fn engine_state_path() -> PathBuf {
    crate::commands::paths::suite_dir().join("engine.json")
}

fn free_space_bytes(path: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let norm = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    let target = norm(path);
    disks
        .iter()
        .filter(|d| target.starts_with(&norm(d.mount_point())))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

struct HwSnapshot {
    total_gb: f64,
    available_gb: f64,
    cores: usize,
    safe_threads: usize,
    free_disk_gb: Option<f64>,
}

fn detect_hardware() -> HwSnapshot {
    let (total, avail) = match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            (sys.total_memory() as f64 / GIB, sys.available_memory() as f64 / GIB)
        }
        Err(_) => (0.0, 0.0),
    };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    HwSnapshot {
        // Si el sistema no informa la memoria, se asume un equipo modesto de 8 GB.
        total_gb: if total >= 0.5 { total } else { 8.0 },
        available_gb: if total >= 0.5 { avail } else { 4.0 },
        cores,
        safe_threads: safe_threads_for(cores),
        free_disk_gb: free_space_bytes(&models_dir()).map(|b| b as f64 / GIB),
    }
}

fn load_catalog() -> Catalog {
    local_models::embedded_catalog()
}

// ───────────────────────── Progreso y descargas ─────────────────────────

/// Destino de los avisos de progreso (la app los emite como evento; las pruebas los ignoran o imprimen).
type Sink<'a> = &'a dyn Fn(Option<LocalAiProgress>);

fn emit_progress(sink: Sink, state: &LocalAiState, prog: Option<LocalAiProgress>) {
    if let Ok(mut g) = state.0.lock() {
        g.progress = prog.clone();
    }
    sink(prog);
}

fn progress(stage: &str, label: &str, done: u64, total: u64) -> LocalAiProgress {
    let percent = if total > 0 { ((done as f64 / total as f64) * 100.0).min(99.0) as u8 } else { 0 };
    LocalAiProgress { stage: stage.into(), label: label.into(), downloaded_bytes: done, total_bytes: total, percent }
}

#[allow(clippy::too_many_arguments)]
/// Descarga verificada: escribe a `.part`, comprueba tamaño y sha256 y solo entonces renombra.
fn download_verified(
    url: &str,
    dest: &Path,
    host_ok: fn(&str) -> bool,
    stage: &str,
    label: &str,
    resolve: impl FnOnce(&Meta) -> Result<(String, u64), String>,
    sink: Sink,
    state: &LocalAiState,
) -> Result<(), String> {
    let (reader, meta) = open_download_with(url, host_ok)?;
    let (sha, size) = resolve(&meta)?;
    if let Some(free) = free_space_bytes(dest.parent().unwrap_or(Path::new("."))) {
        let needed = size + 512 * 1024 * 1024;
        if free < needed {
            return Err(format!("No hay espacio suficiente en el disco para {label}: necesitas {:.1} GB libres y hay {:.1} GB.", needed as f64 / GIB, free as f64 / GIB));
        }
    }
    let part = dest.with_extension("part");
    let result = (|| -> Result<(), String> {
        let file = File::create(&part).map_err(|_| "No se pudo crear el archivo temporal".to_string())?;
        emit_progress(sink, state, Some(progress(stage, label, 0, size)));
        let mut last = Instant::now();
        copy_verified(reader, file, size, &sha, &CANCEL, |done| {
            if last.elapsed() >= Duration::from_millis(250) {
                emit_progress(sink, state, Some(progress(stage, label, done, size)));
                last = Instant::now();
            }
        })
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest).map_err(|_| format!("No se pudo finalizar {label}"))
}

/// Un modelo válido empieza con «GGUF».
fn verify_gguf(path: &Path) -> Result<(), String> {
    let mut magic = [0u8; 4];
    File::open(path).and_then(|mut f| f.read_exact(&mut magic)).map_err(|e| e.to_string())?;
    if &magic != b"GGUF" {
        return Err("El archivo descargado no es un modelo GGUF válido.".to_string());
    }
    Ok(())
}

// ───────────────────────── Motor llama.cpp ─────────────────────────

#[cfg(windows)]
fn extract_engine(archive_path: &Path, rt_dir: &Path) -> Result<(), String> {
    let zip_bytes = std::fs::read(archive_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| format!("Archivo ZIP del motor corrupto: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
        if entry.is_dir() {
            continue;
        }
        // Se aplana: solo el servidor y sus DLL, sin respetar rutas internas del ZIP.
        let file_name = Path::new(&name).file_name().and_then(|f| f.to_str()).unwrap_or("");
        if file_name == "llama-server.exe" || (file_name.ends_with(".dll") && join_inside(rt_dir, file_name).is_some()) {
            let dest = join_inside(rt_dir, file_name).ok_or("nombre no válido en el paquete")?;
            let mut out = File::create(dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut (&mut entry).take(MAX_ENGINE_ENTRY_BYTES), &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn find_file(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let meta = std::fs::symlink_metadata(&p).ok()?;
        if meta.is_dir() {
            if let Some(found) = find_file(&p, name, depth + 1) {
                return Some(found);
            }
        } else if p.file_name().and_then(|f| f.to_str()) == Some(name) {
            return Some(p);
        }
    }
    None
}

#[cfg(not(windows))]
fn extract_engine(archive_path: &Path, rt_dir: &Path) -> Result<(), String> {
    let tmp = rt_dir.join("engine_tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        let f = File::open(archive_path).map_err(|e| e.to_string())?;
        let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
        ar.set_preserve_permissions(true);
        ar.unpack(&tmp).map_err(|e| format!("Paquete del motor corrupto: {e}"))?;
        let server = find_file(&tmp, "llama-server", 0).ok_or_else(|| "No se encontró llama-server dentro del paquete descargado.".to_string())?;
        let dir = server.parent().ok_or("ruta inválida")?.to_path_buf();
        for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let dest = rt_dir.join(entry.file_name());
            let _ = std::fs::remove_file(&dest);
            std::fs::rename(entry.path(), &dest).map_err(|e| e.to_string())?;
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(rt_dir.join("llama-server"), std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn ensure_engine(sink: Sink, state: &LocalAiState) -> Result<PathBuf, String> {
    let exe = server_exe_path();
    if exe.exists() {
        return Ok(exe);
    }
    let suffix = engine_asset_suffix_for(std::env::consts::OS, std::env::consts::ARCH)
        .ok_or_else(|| format!("La IA local aún no está disponible para {} ({}).", std::env::consts::OS, std::env::consts::ARCH))?;
    emit_progress(sink, state, Some(progress("engine", "Buscando el motor llama.cpp…", 0, 0)));

    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout(Duration::from_secs(20)).build();
    let releases: Value = agent
        .get(ENGINE_RELEASES_API)
        .set("User-Agent", "LoomaOne")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| "No se pudo consultar el motor llama.cpp en GitHub. Revisa tu conexión.".to_string())?
        .into_json()
        .map_err(|_| "Respuesta de GitHub no válida".to_string())?;
    let asset = find_engine_asset(&releases, suffix).ok_or_else(|| format!("No se encontró un paquete verificable de llama.cpp para este sistema ({suffix})."))?;

    let rt = runtime_dir();
    let archive = rt.join(if suffix.ends_with(".zip") { "llama-runtime.zip" } else { "llama-runtime.tar.gz" });
    let (sha, size) = (asset.sha256.clone(), asset.size);
    download_verified(&asset.url, &archive, engine_host_ok, "engine", "Descargando el motor de IA local…", move |_| Ok((sha, size)), sink, state)?;

    emit_progress(sink, state, Some(LocalAiProgress { percent: 100, ..progress("engine", "Preparando el motor…", 0, 0) }));
    let extracted = extract_engine(&archive, &rt);
    let _ = std::fs::remove_file(&archive);
    extracted?;
    if !exe.exists() {
        return Err("No se encontró el motor dentro del paquete descargado.".to_string());
    }
    let _ = std::fs::write(engine_version_path(), &asset.tag);
    Ok(exe)
}

// ───────────────────────── Uso compartido (gateway) ─────────────────────────

impl LocalAiState {
    pub fn running_port(&self) -> Option<u16> {
        let mut g = self.0.lock().ok()?;
        if g.child.as_mut().is_some_and(|ch| matches!(ch.try_wait(), Ok(Some(_)))) {
            stop_child(&mut g);
        }
        g.running_model_id.as_ref().map(|_| g.port)
    }
    pub fn begin_request(&self) {
        if let Ok(mut g) = self.0.lock() {
            g.active_requests += 1;
            g.last_used = Instant::now();
        }
    }
    pub fn end_request(&self) {
        if let Ok(mut g) = self.0.lock() {
            g.active_requests = g.active_requests.saturating_sub(1);
            g.last_used = Instant::now();
        }
    }
    pub fn touch(&self) {
        if let Ok(mut g) = self.0.lock() {
            g.last_used = Instant::now();
        }
    }
    pub fn stop(&self) {
        if let Ok(mut g) = self.0.lock() {
            stop_child(&mut g);
        }
    }
    /// Apaga el motor si lleva `limit` sin uso y no hay peticiones en curso ni instalación. Devuelve si lo apagó.
    pub fn stop_if_idle(&self, limit: Duration) -> bool {
        let Ok(mut g) = self.0.lock() else { return false };
        let idle = g.child.is_some() && !g.busy && g.active_requests == 0 && g.last_used.elapsed() >= limit;
        if idle {
            stop_child(&mut g);
        }
        idle
    }
}

/// Modelo que se enciende bajo demanda: el último usado y, si no hay, cualquiera ya instalado. Nunca descarga nada.
fn on_demand_model() -> Option<String> {
    let catalog = load_catalog();
    let installed = |m: &CatalogModel| join_inside(&models_dir(), &m.filename).and_then(|p| std::fs::metadata(p).ok()).is_some_and(|md| model_file_ok(md.len(), m.size_mb));
    let last = std::fs::read_to_string(last_model_path()).ok().map(|s| s.trim().to_string());
    if let Some(id) = last {
        if catalog.models.iter().any(|m| m.id == id && installed(m)) {
            return Some(id);
        }
    }
    catalog.models.iter().filter(|m| installed(m)).max_by_key(|m| m.quality).map(|m| m.id.clone())
}

/// Enciende el motor si estaba apagado (sin descargar nada). Devuelve el puerto.
pub fn ensure_running(state: &LocalAiState) -> Result<u16, String> {
    if let Some(p) = state.running_port() {
        return Ok(p);
    }
    if !server_exe_path().exists() {
        return Err("El motor de IA aún no está instalado. Abre Looma One, sección IA, e instala un modelo.".to_string());
    }
    let id = on_demand_model().ok_or("No hay ningún modelo instalado. Abre Looma One, sección IA, e instala uno.")?;
    {
        let mut g = state.0.lock().map_err(|_| "estado bloqueado".to_string())?;
        if g.busy {
            return Err("Looma One está instalando o encendiendo la IA; inténtalo en unos segundos.".to_string());
        }
        g.busy = true;
    }
    CANCEL.store(false, Ordering::SeqCst);
    let result = install_and_start_core(state, &|_| {}, &id);
    if let Ok(mut g) = state.0.lock() {
        g.busy = false;
        g.progress = None;
    }
    result?;
    state.running_port().ok_or_else(|| "El motor no quedó encendido.".to_string())
}

// ───────────────────────── Modelos que ya tiene Docs ─────────────────────────

/// Archivos del catálogo que ya existen en `src_dir` (carpeta de otra app) y faltan en `dst_dir`.
pub fn adoptable_models(src_dir: &Path, dst_dir: &Path, models: &[CatalogModel]) -> Vec<(PathBuf, PathBuf)> {
    models
        .iter()
        .filter_map(|m| {
            let (src, dst) = (join_inside(src_dir, &m.filename)?, join_inside(dst_dir, &m.filename)?);
            let ok_src = std::fs::metadata(&src).is_ok_and(|md| md.is_file() && model_file_ok(md.len(), m.size_mb)) && verify_gguf(&src).is_ok();
            let have = std::fs::metadata(&dst).is_ok_and(|md| model_file_ok(md.len(), m.size_mb));
            (ok_src && !have).then_some((src, dst))
        })
        .collect()
}

/// Enlace duro (no ocupa espacio extra) o, si no se puede, copia atómica. Cada app sigue siendo dueña de su archivo.
fn link_or_copy(src: &Path, dst: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(dst);
    if std::fs::hard_link(src, dst).is_ok() {
        return Ok(());
    }
    let part = dst.with_extension("part");
    std::fs::copy(src, &part).map_err(|_| "No se pudo copiar el modelo".to_string())?;
    std::fs::rename(&part, dst).map_err(|_| "No se pudo finalizar la copia del modelo".to_string())
}

#[tauri::command]
pub fn local_ai_adopt_docs_models(state: State<'_, LocalAiState>) -> Result<LocalAiStatus, String> {
    let todo = adoptable_models(&crate::commands::paths::docs_models_dir(), &models_dir(), &load_catalog().models);
    for (src, dst) in todo {
        link_or_copy(&src, &dst)?;
    }
    Ok(build_status(&state))
}

// ───────────────────────── Estado ─────────────────────────

fn pick_port() -> Option<u16> {
    (LOCAL_AI_PORT..LOCAL_AI_PORT + PORT_TRIES).find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
}

pub(crate) fn stop_child(g: &mut Inner) {
    if let Some(ref mut ch) = g.child {
        let _ = ch.kill();
        let _ = ch.wait();
    }
    g.child = None;
    g.running_model_id = None;
    let _ = std::fs::remove_file(engine_state_path());
}

/// Apaga el motor (se llama al cerrar la app).
pub fn shutdown(app: &AppHandle) {
    if let Some(state) = app.try_state::<LocalAiState>() {
        if let Ok(mut g) = state.0.lock() {
            stop_child(&mut g);
        }
    }
}

fn level(v: impl Serialize) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn build_status(state: &LocalAiState) -> LocalAiStatus {
    let hw = detect_hardware();
    let catalog = load_catalog();

    let (running_model_id, progress, port, busy) = match state.0.lock() {
        Ok(mut g) => {
            if g.child.as_mut().is_some_and(|ch| matches!(ch.try_wait(), Ok(Some(_)))) {
                stop_child(&mut g);
            }
            (g.running_model_id.clone(), g.progress.clone(), g.port, g.busy)
        }
        Err(_) => (None, None, LOCAL_AI_PORT, false),
    };

    let profile = Hardware { total_ram_gb: hw.total_gb, available_ram_gb: hw.available_gb, safe_threads: hw.safe_threads, free_disk_gb: hw.free_disk_gb };
    let rec = recommend(&catalog.models, &profile).unwrap_or_default();
    let (lighter, stronger) = roles(&catalog.models, &profile, &rec);

    let mdir = models_dir();
    let mut rows: Vec<_> = catalog.models.iter().cloned().map(|m| { let a = assess(&m, &profile); (m, a) }).collect();
    sort_for_display(&mut rows, &rec);

    let models = rows
        .into_iter()
        .map(|(m, a)| {
            let installed = join_inside(&mdir, &m.filename).and_then(|p| std::fs::metadata(p).ok()).is_some_and(|md| model_file_ok(md.len(), m.size_mb));
            let role = if lighter.as_deref() == Some(m.id.as_str()) { "lighter" } else if stronger.as_deref() == Some(m.id.as_str()) { "stronger" } else { "" };
            LocalModelInfo {
                active: running_model_id.as_deref() == Some(m.id.as_str()),
                recommended: rec == m.id,
                fit: level(a.fit),
                speed: level(a.speed),
                needs_gb: (a.needs_gb * 10.0).round() / 10.0,
                est_tokens_per_s: a.est_tokens_per_s,
                low_ram_now: a.low_ram_now,
                disk_ok: a.disk_ok || installed,
                role: role.to_string(),
                installed,
                id: m.id,
                name: m.name,
                description: m.description,
                tier: m.tier,
                size_mb: m.size_mb,
                min_ram_gb: m.min_ram_gb,
                params_b: m.params_b,
                quality: m.quality,
            }
        })
        .collect();

    LocalAiStatus {
        system_ram_gb: hw.total_gb.round() as u64,
        available_ram_gb: (hw.available_gb * 10.0).round() / 10.0,
        free_disk_gb: hw.free_disk_gb.map(|g| (g * 10.0).round() / 10.0),
        cpu_cores: hw.cores,
        safe_threads: hw.safe_threads,
        os: std::env::consts::OS.to_string(),
        supported: engine_asset_suffix_for(std::env::consts::OS, std::env::consts::ARCH).is_some(),
        recommended_model_id: rec,
        engine_installed: server_exe_path().exists(),
        engine_version: std::fs::read_to_string(engine_version_path()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        endpoint_url: running_model_id.as_ref().map(|_| format!("http://127.0.0.1:{port}/v1")),
        running_model_id,
        busy,
        progress,
        models,
        docs_models_available: adoptable_models(&crate::commands::paths::docs_models_dir(), &mdir, &catalog.models).len(),
        catalog_version: catalog.version,
        catalog_updated: catalog.updated,
    }
}

#[tauri::command]
pub fn local_ai_get_status(state: State<'_, LocalAiState>) -> LocalAiStatus {
    build_status(&state)
}

#[tauri::command]
pub fn local_ai_stop(state: State<'_, LocalAiState>) -> LocalAiStatus {
    if let Ok(mut g) = state.0.lock() {
        stop_child(&mut g);
        g.progress = None;
    }
    build_status(&state)
}

/// Cancela la descarga en curso.
#[tauri::command]
pub fn local_ai_cancel(state: State<'_, LocalAiState>) {
    if state.0.lock().map(|g| g.busy).unwrap_or(false) {
        CANCEL.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
pub fn local_ai_delete_model(model_id: String, state: State<'_, LocalAiState>) -> Result<LocalAiStatus, String> {
    if state.0.lock().map(|g| g.busy).unwrap_or(false) {
        return Err("Espera a que termine la instalación en curso.".to_string());
    }
    if let Ok(mut g) = state.0.lock() {
        if g.running_model_id.as_deref() == Some(model_id.as_str()) {
            stop_child(&mut g);
        }
    }
    // Solo se borra un archivo del catálogo, dentro de la carpeta de modelos.
    let catalog = load_catalog();
    if let Some(m) = catalog.models.iter().find(|m| m.id == model_id) {
        if let Some(p) = join_inside(&models_dir(), &m.filename) {
            if p.exists() {
                std::fs::remove_file(&p).map_err(|_| "No se pudo eliminar el modelo (¿está en uso?).".to_string())?;
            }
        }
    }
    Ok(build_status(&state))
}

fn log_tail(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(6)..].join(" | ")
}

fn write_key_file() -> Result<(), String> {
    let key = new_api_key()?;
    let path = key_path();
    std::fs::write(&path, key).map_err(|_| "No se pudo guardar la clave del motor".to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub(crate) fn install_and_start_core(state: &LocalAiState, sink: Sink, model_id: &str) -> Result<(), String> {
    let model = load_catalog().models.into_iter().find(|m| m.id == model_id).ok_or_else(|| format!("Modelo local desconocido: {model_id}"))?;
    let model_path = join_inside(&models_dir(), &model.filename).ok_or("Nombre de modelo no válido")?;

    // 1. Motor
    let exe_path = ensure_engine(sink, state)?;

    // 2. Modelo
    let already = std::fs::metadata(&model_path).is_ok_and(|md| model_file_ok(md.len(), model.size_mb));
    if !already {
        let m2 = model.clone();
        download_verified(&model.url, &model_path, model_host_ok, "model", &format!("Descargando {}…", model.name), move |meta| expected_for_model(meta, &m2), sink, state)?;
    }
    if let Err(e) = verify_gguf(&model_path) {
        let _ = std::fs::remove_file(&model_path);
        return Err(e);
    }

    // 3. Reemplazar la instancia anterior y elegir puerto
    let port = {
        let mut g = state.0.lock().map_err(|_| "estado bloqueado".to_string())?;
        stop_child(&mut g);
        drop(g);
        std::thread::sleep(Duration::from_millis(300));
        pick_port().ok_or("No hay un puerto local libre para iniciar la IA. Cierra otros programas de IA local e inténtalo de nuevo.")?
    };

    emit_progress(sink, state, Some(LocalAiProgress { percent: 100, ..progress("starting", &format!("Cargando {} en memoria (puede tardar)…", model.name), 0, 0) }));

    // 4. Lanzar llama-server (solo loopback, con clave, hilos seguros y prioridad baja en Windows)
    write_key_file()?;
    let log_path = runtime_dir().join("llama-server.log");
    let log = File::create(&log_path).map_err(|e| e.to_string())?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    let threads = safe_threads_for(std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(runtime_dir()).args(server_args(&model_path, port, threads, &key_path())).stdin(Stdio::null()).stdout(Stdio::from(log)).stderr(Stdio::from(log_err));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    let child = cmd.spawn().map_err(|e| format!("No se pudo iniciar el motor de IA local: {e}"))?;
    let pid = child.id();
    if let Ok(mut g) = state.0.lock() {
        g.child = Some(child);
        g.running_model_id = Some(model.id.clone());
        g.port = port;
    }

    // 5. Esperar a /health (los modelos grandes tardan en cargar)
    let health_url = format!("http://127.0.0.1:{port}/health");
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build();
    let deadline = Instant::now() + Duration::from_secs(60 + model.size_mb / 40);
    let (mut ready, mut failure) = (false, None::<String>);
    while Instant::now() < deadline {
        if CANCEL.load(Ordering::SeqCst) {
            failure = Some(CANCELLED.to_string());
            break;
        }
        if let Ok(mut g) = state.0.lock() {
            if let Some(status) = g.child.as_mut().and_then(|ch| ch.try_wait().ok().flatten()) {
                failure = Some(format!("El motor de IA local se cerró al iniciar ({status}). {}", log_tail(&log_path)));
                g.child = None;
                g.running_model_id = None;
                break;
            }
        }
        if agent.get(&health_url).call().is_ok_and(|r| r.status() == 200) {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    emit_progress(sink, state, None);
    if !ready {
        if let Ok(mut g) = state.0.lock() {
            stop_child(&mut g);
        }
        return Err(failure.unwrap_or_else(|| "El motor de IA local tardó demasiado en iniciar. Prueba con un modelo más ligero.".to_string()));
    }

    // 6. Publicar dónde está (sin la clave) para que otras partes de la suite lo encuentren
    let info = serde_json::json!({ "version": 1, "port": port, "modelId": model.id, "pid": pid });
    let _ = std::fs::write(engine_state_path(), info.to_string());
    let _ = std::fs::write(last_model_path(), &model.id);
    if let Ok(mut g) = state.0.lock() {
        g.last_used = Instant::now();
    }
    Ok(())
}

fn install_and_start(app: &AppHandle, model_id: &str) -> Result<LocalAiStatus, String> {
    let state = app.state::<LocalAiState>();
    let sink = |p: Option<LocalAiProgress>| {
        let _ = app.emit(LOCAL_AI_EVENT, &p);
    };
    install_and_start_core(&state, &sink, model_id)?;
    Ok(build_status(&state))
}

#[tauri::command]
pub async fn local_ai_install_and_start(model_id: String, app: AppHandle) -> Result<LocalAiStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<LocalAiState>();
        {
            let mut g = state.0.lock().map_err(|_| "estado bloqueado".to_string())?;
            if g.busy {
                return Err("Ya hay una instalación de IA local en curso.".to_string());
            }
            g.busy = true;
        }
        CANCEL.store(false, Ordering::SeqCst);
        let result = install_and_start(&app, &model_id);
        if let Ok(mut g) = state.0.lock() {
            g.busy = false;
            g.progress = None;
        }
        let _ = app.emit(LOCAL_AI_EVENT, Option::<LocalAiProgress>::None);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Prueba rápida del motor desde Looma One (una sola respuesta corta).
#[tauri::command]
pub async fn local_ai_test(prompt: String, app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() || prompt.chars().count() > 500 {
            return Err("Escribe una pregunta corta (hasta 500 caracteres).".to_string());
        }
        let state = app.state::<LocalAiState>();
        let (port, running) = {
            let g = state.0.lock().map_err(|_| "estado bloqueado".to_string())?;
            (g.port, g.running_model_id.is_some())
        };
        if !running {
            return Err("El motor no está encendido.".to_string());
        }
        state.touch();
        chat_once(port, &prompt)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn chat_once(port: u16, prompt: &str) -> Result<String, String> {
    {
        let key = std::fs::read_to_string(key_path()).map_err(|_| "Falta la clave del motor; reinícialo.".to_string())?;
        let body = serde_json::json!({ "messages": [{ "role": "user", "content": prompt }], "max_tokens": 120, "temperature": 0.4 });
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(90)).build();
        let resp: Value = agent
            .post(&format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .set("Authorization", &format!("Bearer {}", key.trim()))
            .send_json(body)
            .map_err(|_| "El motor no respondió.".to_string())?
            .into_json()
            .map_err(|_| "Respuesta no válida del motor.".to_string())?;
        resp.pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "El motor devolvió una respuesta vacía.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(tag: &str, assets: Value) -> Value {
        json!({ "tag_name": tag, "draft": false, "assets": assets })
    }
    fn asset(name: &str, size: u64, digest: Option<&str>) -> Value {
        let mut a = json!({ "name": name, "size": size, "browser_download_url": format!("https://github.com/ggml-org/llama.cpp/releases/download/b1/{name}") });
        if let Some(d) = digest {
            a["digest"] = json!(d);
        }
        a
    }
    const H: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn picks_the_newest_release_that_has_a_verifiable_package() {
        let r = json!([
            rel("b3", json!([asset("llama-b3-bin-win-cpu-x64.zip", 1000, None)])),
            rel("b2", json!([asset("llama-b2-bin-win-cpu-x64.zip", 1000, Some(H))])),
            rel("b1", json!([asset("llama-b1-bin-win-cpu-x64.zip", 1000, Some(H))])),
        ]);
        let a = find_engine_asset(&r, "bin-win-cpu-x64.zip").unwrap();
        assert_eq!(a.tag, "b2");
        assert_eq!(a.sha256.len(), 64);
        assert!(find_engine_asset(&r, "bin-macos-arm64.tar.gz").is_none());
    }

    #[test]
    fn refuses_unsafe_or_unverifiable_assets() {
        let mut bad_host = asset("llama-b1-bin-win-cpu-x64.zip", 1000, Some(H));
        bad_host["browser_download_url"] = json!("https://evil.com/ggml-org/llama.cpp/releases/download/b1/llama-b1-bin-win-cpu-x64.zip");
        let mut other_repo = asset("llama-b1-bin-win-cpu-x64.zip", 1000, Some(H));
        other_repo["browser_download_url"] = json!("https://github.com/evil/llama.cpp/releases/download/b1/llama-b1-bin-win-cpu-x64.zip");
        for a in [
            bad_host,
            other_repo,
            asset("llama-b1-bin-win-cpu-x64.zip", 1000, Some("sha256:zz")),
            asset("llama-b1-bin-win-cpu-x64.zip", 1000, Some("md5:0123")),
            asset("llama-b1-bin-win-cpu-x64.zip", 0, Some(H)),
            asset("llama-b1-bin-win-cpu-x64.zip", MAX_ENGINE_ARCHIVE_BYTES + 1, Some(H)),
            asset("evil-b1-bin-win-cpu-x64.zip", 1000, Some(H)),
        ] {
            assert!(find_engine_asset(&json!([rel("b1", json!([a]))]), "bin-win-cpu-x64.zip").is_none());
        }
        assert!(find_engine_asset(&json!([{ "tag_name": "b1", "draft": true, "assets": [asset("llama-b1-bin-win-cpu-x64.zip", 1, Some(H))] }]), "bin-win-cpu-x64.zip").is_none());
        assert!(find_engine_asset(&json!([rel("b1/../x", json!([asset("llama-b1-bin-win-cpu-x64.zip", 1, Some(H))]))]), "bin-win-cpu-x64.zip").is_none());
    }

    #[test]
    fn download_hosts_are_closed_lists() {
        for h in ["github.com", "objects.githubusercontent.com"] {
            assert!(engine_host_ok(h));
        }
        for h in ["huggingface.co", "evil.com", "githubusercontent.com.evil.com", "notgithub.com"] {
            assert!(!engine_host_ok(h), "{h}");
        }
        for h in ["huggingface.co", "cas-bridge.xethub.hf.co", "cdn-lfs.hf.co"] {
            assert!(model_host_ok(h));
        }
        for h in ["github.com", "hf.co.evil.com", "evilhuggingface.co", "xhf.co.evil"] {
            assert!(!model_host_ok(h), "{h}");
        }
    }

    #[test]
    fn engine_package_exists_for_each_supported_platform() {
        for (os, arch) in [("windows", "x86_64"), ("windows", "aarch64"), ("macos", "aarch64"), ("macos", "x86_64"), ("linux", "x86_64"), ("linux", "aarch64")] {
            assert!(engine_asset_suffix_for(os, arch).is_some());
        }
        assert!(engine_asset_suffix_for("freebsd", "x86_64").is_none());
    }

    fn model() -> CatalogModel {
        local_models::embedded_catalog().models.into_iter().find(|m| m.id == "qwen2.5-0.5b").unwrap()
    }

    #[test]
    fn model_needs_a_published_hash_and_a_matching_size() {
        let m = model();
        let sha = "a".repeat(64);
        let ok = Meta { linked_sha256: Some(sha.clone()), size: Some(m.size_mb * 1_000_000) };
        assert_eq!(expected_for_model(&ok, &m).unwrap(), (sha.clone(), m.size_mb * 1_000_000));
        assert!(expected_for_model(&Meta { linked_sha256: None, size: ok.size }, &m).is_err());
        assert!(expected_for_model(&Meta { linked_sha256: Some(sha.clone()), size: None }, &m).is_err());
        assert!(expected_for_model(&Meta { linked_sha256: Some(sha.clone()), size: Some(m.size_mb * 1_000_000 * 3) }, &m).is_err());
        assert!(expected_for_model(&Meta { linked_sha256: Some(sha), size: Some(10_000) }, &m).is_err());
    }

    #[test]
    fn every_catalog_model_is_downloadable_from_an_allowed_host() {
        for m in local_models::embedded_catalog().models {
            let host = url::Url::parse(&m.url).unwrap().host_str().unwrap().to_string();
            assert!(model_host_ok(&host), "{} → {host}", m.id);
            assert!(join_inside(&models_dir(), &m.filename).is_some());
        }
    }

    #[test]
    fn model_file_check_tolerates_small_differences_only() {
        assert!(model_file_ok(491_000_000, 491));
        assert!(model_file_ok(445_000_000, 491));
        assert!(!model_file_ok(100_000_000, 491));
    }

    #[test]
    fn server_listens_only_on_loopback_and_never_carries_the_key_inline() {
        let args = server_args(Path::new("m.gguf"), 11440, 4, Path::new("engine.key"));
        let at = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone());
        assert_eq!(at("--host").as_deref(), Some("127.0.0.1"));
        assert_eq!(at("--api-key-file").as_deref(), Some("engine.key"));
        assert!(!args.iter().any(|a| a == "--api-key"));
        assert!(args.contains(&"--no-webui".to_string()));
    }

    #[test]
    fn adopts_only_valid_model_files_that_are_missing() {
        let base = std::env::temp_dir().join(format!("looma-adopt-{}", std::process::id()));
        let (src, dst) = (base.join("docs"), base.join("suite"));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        let models = local_models::embedded_catalog().models;
        let m = models.iter().find(|m| m.id == "qwen2.5-0.5b").unwrap();
        let write = |dir: &Path, name: &str, magic: &[u8], len: u64| {
            let mut f = File::create(dir.join(name)).unwrap();
            std::io::Write::write_all(&mut f, magic).unwrap();
            f.set_len(len).unwrap();
        };
        let full = m.size_mb * 1_000_000;
        write(&src, &m.filename, b"GGUF", full);
        assert_eq!(adoptable_models(&src, &dst, &models).len(), 1);
        // Ya está en destino → nada que hacer.
        write(&dst, &m.filename, b"GGUF", full);
        assert!(adoptable_models(&src, &dst, &models).is_empty());
        std::fs::remove_file(dst.join(&m.filename)).unwrap();
        // Archivo corrupto o incompleto → se ignora.
        write(&src, &m.filename, b"NOPE", full);
        assert!(adoptable_models(&src, &dst, &models).is_empty());
        write(&src, &m.filename, b"GGUF", 1000);
        assert!(adoptable_models(&src, &dst, &models).is_empty());
        // Archivos que no están en el catálogo no se tocan.
        write(&src, "otro.gguf", b"GGUF", full);
        assert!(adoptable_models(&src, &dst, &models).is_empty());
        // Enlazar/copiar deja un archivo válido y no borra el original.
        write(&src, &m.filename, b"GGUF", full);
        let (s, d) = adoptable_models(&src, &dst, &models).remove(0);
        link_or_copy(&s, &d).unwrap();
        assert!(verify_gguf(&d).is_ok() && s.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn api_keys_are_random_and_long() {
        let (a, b) = (new_api_key().unwrap(), new_api_key().unwrap());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn safe_threads_leave_room_for_the_rest_of_the_pc() {
        assert_eq!(safe_threads_for(1), 2);
        assert_eq!(safe_threads_for(8), 4);
        assert_eq!(safe_threads_for(64), 6);
    }

    /// PRUEBA REAL de punta a punta: descarga el motor (~27 MB) y el modelo más pequeño (~490 MB), los verifica,
    /// enciende llama-server, comprueba que exige clave, hace una pregunta y lo apaga.
    /// `cargo test --lib live_full_install -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_full_install_start_chat_stop() {
        let state = LocalAiState::default();
        let last = std::sync::Mutex::new(String::new());
        let sink = |p: Option<LocalAiProgress>| {
            if let Some(p) = p {
                let mut l = last.lock().unwrap();
                let line = format!("{} {}%", p.label, p.percent / 10 * 10);
                if *l != line {
                    println!("[progreso] {line}");
                    *l = line;
                }
            }
        };
        install_and_start_core(&state, &sink, "qwen2.5-0.5b").expect("instalar y encender");
        let port = state.0.lock().unwrap().port;
        println!("[motor] encendido en el puerto {port}");

        // Sin clave debe rechazar.
        let anon = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
        let r = anon.post(&format!("http://127.0.0.1:{port}/v1/chat/completions")).send_json(json!({"messages":[{"role":"user","content":"hola"}],"max_tokens":4}));
        assert!(matches!(r, Err(ureq::Error::Status(401, _))), "sin clave debía dar 401: {r:?}");
        println!("[motor] sin clave → 401 (correcto)");

        let reply = chat_once(port, "Responde solo con la palabra: hola").expect("chat");
        println!("[motor] respuesta: {reply}");
        assert!(!reply.is_empty());

        let state_file = std::fs::read_to_string(engine_state_path()).unwrap();
        assert!(!state_file.contains(&std::fs::read_to_string(key_path()).unwrap().trim().to_string()), "engine.json no debe contener la clave");

        {
            let mut g = state.0.lock().unwrap();
            stop_child(&mut g);
        }
        assert!(!engine_state_path().exists());
        assert!(anon.get(&format!("http://127.0.0.1:{port}/health")).call().is_err(), "el motor debía quedar apagado");
        println!("[motor] apagado");
    }

    /// Prueba en vivo y sin descargar nada pesado: solo cabeceras de Hugging Face (ignorada por defecto).
    /// `cargo test --lib live_huggingface -- --ignored`
    #[test]
    #[ignore]
    fn live_huggingface_publishes_hash_and_size() {
        let m = model();
        let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(15)).build();
        let r = agent.get(&m.url).call().expect("sin conexión");
        let meta = Meta { linked_sha256: r.header("x-linked-etag").and_then(crate::commands::download::parse_etag_sha256), size: r.header("x-linked-size").and_then(|v| v.parse().ok()) };
        assert!(expected_for_model(&meta, &m).is_ok(), "{meta:?}");
    }
}
