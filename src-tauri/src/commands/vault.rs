//! Bóveda de secretos (claves de proveedores de IA) en el llavero del sistema:
//! Windows Credential Manager, macOS Keychain y Secret Service en Linux.
//!
//! Las claves nunca se escriben en archivos de Looma One ni salen hacia la interfaz: la interfaz solo envía una clave
//! nueva y recibe «hay clave» y sus últimos 4 caracteres.

use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "com.looma.one";

pub trait SecretStore: Send + Sync {
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    fn get(&self, name: &str) -> Option<String>;
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// Llavero real del sistema.
pub struct KeyringStore;

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, name).map_err(|_| "No se pudo acceder al llavero del sistema".to_string())
}

impl SecretStore for KeyringStore {
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        entry(name)?.set_password(value).map_err(|_| "No se pudo guardar la clave en el llavero del sistema".to_string())
    }
    fn get(&self, name: &str) -> Option<String> {
        entry(name).ok()?.get_password().ok()
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("No se pudo quitar la clave del llavero del sistema".to_string()),
        }
    }
}

/// Para pruebas.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "bloqueado".to_string())?.insert(name.to_string(), value.to_string());
        Ok(())
    }
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().ok()?.get(name).cloned()
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "bloqueado".to_string())?.remove(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrip() {
        let s = MemoryStore::default();
        assert_eq!(s.get("a"), None);
        s.set("a", "x").unwrap();
        assert_eq!(s.get("a").as_deref(), Some("x"));
        s.delete("a").unwrap();
        s.delete("a").unwrap();
        assert_eq!(s.get("a"), None);
    }

    /// Usa el llavero REAL con una entrada de prueba propia (se borra al terminar).
    /// `cargo test --lib live_keyring -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_keyring_roundtrip() {
        let s = KeyringStore;
        let name = format!("test:looma-one-{}", std::process::id());
        s.set(&name, "valor-de-prueba-123").expect("guardar");
        assert_eq!(s.get(&name).as_deref(), Some("valor-de-prueba-123"));
        s.set(&name, "otro-valor").expect("reemplazar");
        assert_eq!(s.get(&name).as_deref(), Some("otro-valor"));
        s.delete(&name).expect("borrar");
        assert_eq!(s.get(&name), None);
        s.delete(&name).expect("borrar dos veces no falla");
        println!("[llavero] guardar, leer, reemplazar y borrar OK");
    }
}
