//! Cola sin conexión de Looma One: instalaciones/actualizaciones que la persona pidió sin internet.
//!
//! Es durable (archivo `LoomaSuite/one-queue.json`, escritura atómica) y ordenada: se atiende en el orden en que se
//! pidió. Solo guarda la INTENCIÓN («instalar la app X»); qué versión e instalador se usan se decide al ejecutarla,
//! con el catálogo del momento. No lleva rutas, URLs ni secretos.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::commands::deep_link::SUITE_APP_IDS;
use crate::commands::paths::suite_dir;

const MAX_ITEMS: usize = 20;
pub const MAX_ATTEMPTS: u32 = 5;
static IO: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: u64,
    pub app_id: String,
    pub created_ms: u64,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct QueueFile {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    items: Vec<QueueItem>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn load(path: &PathBuf) -> QueueFile {
    let mut f: QueueFile = std::fs::read_to_string(path).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
    f.items.retain(|i| SUITE_APP_IDS.contains(&i.app_id.as_str()));
    f.items.truncate(MAX_ITEMS);
    f.items.iter_mut().for_each(|i| i.last_error = i.last_error.take().map(|e| e.chars().filter(|c| !c.is_control()).take(300).collect()));
    f.next_id = f.next_id.max(f.items.iter().map(|i| i.id + 1).max().unwrap_or(0));
    f
}

fn save(path: &PathBuf, f: &QueueFile) -> Result<(), String> {
    let json = serde_json::to_string_pretty(f).map_err(|_| "No se pudo preparar la cola".to_string())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, json).map_err(|_| "No se pudo guardar la cola".to_string())?;
    std::fs::rename(&tmp, path).map_err(|_| "No se pudo guardar la cola".to_string())
}

pub fn list_at(path: &PathBuf) -> Vec<QueueItem> {
    load(path).items
}

/// Añade una instalación. Si esa app ya está en la cola no se duplica (se conserva su lugar).
pub fn add_at(path: &PathBuf, app_id: &str) -> Result<Vec<QueueItem>, String> {
    if !SUITE_APP_IDS.contains(&app_id) {
        return Err("App desconocida".to_string());
    }
    let _g = IO.lock().map_err(|_| "bloqueado".to_string())?;
    let mut f = load(path);
    if !f.items.iter().any(|i| i.app_id == app_id) {
        if f.items.len() >= MAX_ITEMS {
            return Err("La cola está llena.".to_string());
        }
        let id = f.next_id;
        f.next_id += 1;
        f.items.push(QueueItem { id, app_id: app_id.to_string(), created_ms: now_ms(), attempts: 0, last_error: None });
        save(path, &f)?;
    }
    Ok(f.items)
}

pub fn remove_at(path: &PathBuf, id: u64) -> Result<Vec<QueueItem>, String> {
    let _g = IO.lock().map_err(|_| "bloqueado".to_string())?;
    let mut f = load(path);
    f.items.retain(|i| i.id != id);
    save(path, &f)?;
    Ok(f.items)
}

/// Anota el resultado de un intento fallido (suma un intento y guarda el motivo).
pub fn fail_at(path: &PathBuf, id: u64, error: &str) -> Result<Vec<QueueItem>, String> {
    let _g = IO.lock().map_err(|_| "bloqueado".to_string())?;
    let mut f = load(path);
    if let Some(i) = f.items.iter_mut().find(|i| i.id == id) {
        i.attempts += 1;
        i.last_error = Some(error.chars().filter(|c| !c.is_control()).take(300).collect());
    }
    save(path, &f)?;
    Ok(f.items)
}

/// Permite reintentar uno que llegó al máximo de intentos.
pub fn retry_at(path: &PathBuf, id: u64) -> Result<Vec<QueueItem>, String> {
    let _g = IO.lock().map_err(|_| "bloqueado".to_string())?;
    let mut f = load(path);
    if let Some(i) = f.items.iter_mut().find(|i| i.id == id) {
        i.attempts = 0;
        i.last_error = None;
    }
    save(path, &f)?;
    Ok(f.items)
}

fn file() -> PathBuf {
    suite_dir().join("one-queue.json")
}

pub fn list_len() -> usize {
    list_at(&file()).len()
}

#[tauri::command]
pub fn queue_list() -> Vec<QueueItem> {
    list_at(&file())
}
#[tauri::command]
pub fn queue_add(app_id: String) -> Result<Vec<QueueItem>, String> {
    add_at(&file(), &app_id)
}
#[tauri::command]
pub fn queue_remove(id: u64) -> Result<Vec<QueueItem>, String> {
    remove_at(&file(), id)
}
#[tauri::command]
pub fn queue_fail(id: u64, error: String) -> Result<Vec<QueueItem>, String> {
    fail_at(&file(), id, &error)
}
#[tauri::command]
pub fn queue_retry(id: u64) -> Result<Vec<QueueItem>, String> {
    retry_at(&file(), id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(tag: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("looma-queue-{tag}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        f
    }

    #[test]
    fn keeps_order_and_does_not_duplicate() {
        let f = p("order");
        add_at(&f, "looma-sheets").unwrap();
        add_at(&f, "looma-docs").unwrap();
        let l = add_at(&f, "looma-sheets").unwrap();
        assert_eq!(l.iter().map(|i| i.app_id.as_str()).collect::<Vec<_>>(), ["looma-sheets", "looma-docs"]);
        assert!(add_at(&f, "../x").is_err() && add_at(&f, "").is_err());
        // Sobrevive a reiniciar (se lee del disco) y los ids no se reutilizan.
        let l = list_at(&f);
        assert_eq!(l.len(), 2);
        let first = l[0].id;
        remove_at(&f, first).unwrap();
        let l = add_at(&f, "looma-pdf").unwrap();
        assert!(l.iter().all(|i| i.id != first) && l.len() == 2);
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn records_failures_and_allows_retry() {
        let f = p("fail");
        let id = add_at(&f, "looma-docs").unwrap()[0].id;
        let l = fail_at(&f, id, "sin red\u{7}").unwrap();
        assert_eq!((l[0].attempts, l[0].last_error.as_deref()), (1, Some("sin red")));
        let l = retry_at(&f, id).unwrap();
        assert_eq!((l[0].attempts, l[0].last_error.clone()), (0, None));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn corrupt_or_foreign_files_are_cleaned() {
        let f = p("bad");
        std::fs::write(&f, r#"{"items":[{"id":3,"appId":"evil","createdMs":1},{"id":4,"appId":"looma-docs","createdMs":1}]}"#).unwrap();
        let l = list_at(&f);
        assert_eq!(l.len(), 1);
        assert_eq!(add_at(&f, "looma-pdf").unwrap().last().unwrap().id, 5);
        std::fs::write(&f, "no json").unwrap();
        assert!(list_at(&f).is_empty());
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn the_queue_has_a_limit() {
        let f = p("limit");
        let mut file = QueueFile::default();
        for i in 0..MAX_ITEMS as u64 {
            file.items.push(QueueItem { id: i, app_id: "looma-docs".into(), created_ms: 0, attempts: 0, last_error: None });
        }
        file.next_id = MAX_ITEMS as u64;
        save(&f, &file).unwrap();
        assert!(add_at(&f, "looma-pdf").is_err());
        let _ = std::fs::remove_file(&f);
    }
}
