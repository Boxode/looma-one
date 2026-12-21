//! Catálogo de modelos de IA local y recomendación según el equipo del usuario.
//!
//! Todo lo de este archivo es lógica pura (sin red ni disco) para poder probarla con
//! perfiles de hardware distintos. El catálogo integrado vive en `catalog/local-models.json`
//! y puede actualizarse en línea; como un catálogo remoto trae URLs de descarga, se valida de
//! forma estricta: solo `https://huggingface.co/…/*.gguf`, nombres de archivo seguros y tamaños
//! razonables.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Catálogo que viaja dentro de la aplicación (funciona sin internet).
pub const EMBEDDED_CATALOG: &str = include_str!("../../../catalog/local-models.json");
const MAX_CATALOG_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    pub tier: String,
    pub description: String,
    pub size_mb: u64,
    pub min_ram_gb: u64,
    pub params_b: f64,
    pub quality: u8,
    pub filename: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub version: u32,
    #[serde(default)]
    pub updated: String,
    pub models: Vec<CatalogModel>,
}

fn safe_token(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
        && !s.contains("..")
}

/// Valida y deserializa un catálogo. Rechaza todo lo que no sea estrictamente lo esperado.
pub fn parse_catalog(raw: &str) -> Result<Catalog, String> {
    if raw.len() > MAX_CATALOG_BYTES {
        return Err("catálogo demasiado grande".into());
    }
    let cat: Catalog = serde_json::from_str(raw).map_err(|e| format!("catálogo inválido: {e}"))?;
    if cat.models.is_empty() || cat.models.len() > 64 {
        return Err("el catálogo debe tener entre 1 y 64 modelos".into());
    }
    let mut ids = HashSet::new();
    let mut files = HashSet::new();
    for m in &cat.models {
        let first_ok = m
            .id
            .chars()
            .next()
            .map(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            .unwrap_or(false);
        if !safe_token(&m.id, 48) || !first_ok || m.id.chars().any(|c| c.is_ascii_uppercase()) {
            return Err(format!("id de modelo inválido: {:?}", m.id));
        }
        if !safe_token(&m.filename, 128) || !m.filename.ends_with(".gguf") {
            return Err(format!("nombre de archivo inválido en {}", m.id));
        }
        let prefix = "https://huggingface.co/";
        if !m.url.starts_with(prefix)
            || !m.url.ends_with(&format!("/{}", m.filename))
            || m.url.contains(['?', '#', '@', '\\', ' '])
            || m.url.contains("..")
            || m.url.len() > 300
        {
            return Err(format!("URL no permitida en {} (solo huggingface.co/*.gguf)", m.id));
        }
        // https://huggingface.co/<org>/<repo>/resolve/<rev>/<file>
        let parts: Vec<&str> = m.url[prefix.len()..].split('/').collect();
        if parts.len() != 5 || parts[2] != "resolve" || parts.iter().any(|p| p.is_empty()) {
            return Err(format!("URL con formato inesperado en {}", m.id));
        }
        if !(100..=200_000).contains(&m.size_mb) {
            return Err(format!("tamaño fuera de rango en {}", m.id));
        }
        if !(1..=1024).contains(&m.min_ram_gb) {
            return Err(format!("RAM mínima fuera de rango en {}", m.id));
        }
        if !(1..=10).contains(&m.quality) || !(m.params_b > 0.0 && m.params_b <= 2000.0) {
            return Err(format!("calidad o parámetros fuera de rango en {}", m.id));
        }
        if m.name.is_empty() || m.name.len() > 80 || m.description.len() > 300 || m.tier.len() > 24 {
            return Err(format!("textos inválidos en {}", m.id));
        }
        if !ids.insert(m.id.clone()) || !files.insert(m.filename.clone()) {
            return Err(format!("modelo duplicado: {}", m.id));
        }
    }
    Ok(cat)
}

pub fn embedded_catalog() -> Catalog {
    parse_catalog(EMBEDDED_CATALOG).expect("el catálogo integrado debe ser válido")
}

// ───────────────────────── Hardware y recomendación ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hardware {
    pub total_ram_gb: f64,
    pub available_ram_gb: f64,
    pub safe_threads: usize,
    pub free_disk_gb: Option<f64>,
}

/// Cómo se espera que se sienta el modelo en este equipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Cabe de sobra: no afecta al resto de programas.
    Smooth,
    /// Cabe bien.
    Good,
    /// Cabe, pero el equipo irá justo.
    Tight,
    /// Demasiado pesado para este equipo.
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Speed {
    Fast,
    Normal,
    Slow,
    VerySlow,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub fit: Fit,
    pub speed: Speed,
    /// Memoria que necesita el modelo cargado (archivo + contexto + motor), en GB.
    pub needs_gb: f64,
    /// Velocidad aproximada en palabras-fragmento («tokens») por segundo, solo CPU.
    pub est_tokens_per_s: f64,
    /// Ahora mismo hay menos RAM libre de la que necesita (aunque el equipo sea suficiente).
    pub low_ram_now: bool,
    /// Hay espacio en disco para descargarlo.
    pub disk_ok: bool,
}

pub fn assess(m: &CatalogModel, hw: &Hardware) -> Assessment {
    let size_gb = m.size_mb as f64 / 1000.0;
    // Archivo cargado + caché de contexto (4096) + motor.
    let needs_gb = size_gb * 1.15 + 0.9;
    let ratio = needs_gb / hw.total_ram_gb.max(1.0);
    let mut fit = if ratio <= 0.30 {
        Fit::Smooth
    } else if ratio <= 0.45 {
        Fit::Good
    } else if ratio <= 0.62 {
        Fit::Tight
    } else {
        Fit::Heavy
    };
    // En CPU la velocidad la limita la memoria: aprox. proporcional a los hilos e inversa al tamaño.
    let est = (hw.safe_threads as f64 * 3.5).min(45.0) / size_gb.max(0.1);
    let speed = if est >= 10.0 {
        Speed::Fast
    } else if est >= 4.0 {
        Speed::Normal
    } else if est >= 2.0 {
        Speed::Slow
    } else {
        Speed::VerySlow
    };
    // Si además sería insoportablemente lento, no se recomienda aunque quepa.
    if speed == Speed::VerySlow && fit != Fit::Heavy {
        fit = Fit::Heavy;
    }
    let disk_ok = hw
        .free_disk_gb
        .map(|free| free >= size_gb + 1.0)
        .unwrap_or(true);
    Assessment {
        fit,
        speed,
        needs_gb,
        est_tokens_per_s: (est * 10.0).round() / 10.0,
        low_ram_now: hw.available_ram_gb < needs_gb,
        disk_ok,
    }
}

/// Modelo más capaz que se siente bien en este equipo: cabe con holgura y responde a una
/// velocidad normal. En empate gana el que aparece antes en el catálogo.
pub fn recommend(models: &[CatalogModel], hw: &Hardware) -> Option<String> {
    let mut best: Option<(&CatalogModel, u8)> = None;
    for m in models {
        let a = assess(m, hw);
        if !a.disk_ok || !matches!(a.fit, Fit::Smooth | Fit::Good) || a.speed > Speed::Normal {
            continue;
        }
        if best.map(|(_, q)| m.quality > q).unwrap_or(true) {
            best = Some((m, m.quality));
        }
    }
    if let Some((m, _)) = best {
        return Some(m.id.clone());
    }
    // Equipo muy limitado: el modelo más pequeño que quepa.
    models
        .iter()
        .filter(|m| assess(m, hw).fit != Fit::Heavy)
        .min_by_key(|m| m.size_mb)
        .or_else(|| models.iter().min_by_key(|m| m.size_mb))
        .map(|m| m.id.clone())
}

/// Etiquetas extra para orientar la elección: «lighter» (más rápido) y «stronger» (más potente).
pub fn roles(models: &[CatalogModel], hw: &Hardware, recommended: &str) -> (Option<String>, Option<String>) {
    let Some(rec) = models.iter().find(|m| m.id == recommended) else {
        return (None, None);
    };
    let lighter = models
        .iter()
        .filter(|m| m.quality < rec.quality && assess(m, hw).speed == Speed::Fast)
        .max_by_key(|m| (m.quality, std::cmp::Reverse(m.size_mb)))
        .map(|m| m.id.clone());
    let stronger = models
        .iter()
        .filter(|m| m.quality > rec.quality && assess(m, hw).fit <= Fit::Tight)
        .min_by_key(|m| (m.quality, m.size_mb))
        .map(|m| m.id.clone());
    (lighter, stronger)
}

/// Orden para mostrar: recomendado primero, luego por ajuste (mejor→peor) y calidad descendente.
pub fn sort_for_display(models: &mut [(CatalogModel, Assessment)], recommended: &str) {
    models.sort_by(|a, b| {
        let ra = a.0.id != recommended;
        let rb = b.0.id != recommended;
        ra.cmp(&rb)
            .then(a.1.fit.cmp(&b.1.fit))
            .then(b.0.quality.cmp(&a.0.quality))
            .then(a.0.size_mb.cmp(&b.0.size_mb))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(ram: f64, threads: usize) -> Hardware {
        Hardware { total_ram_gb: ram, available_ram_gb: ram * 0.6, safe_threads: threads, free_disk_gb: Some(500.0) }
    }
    fn cat() -> Vec<CatalogModel> {
        embedded_catalog().models
    }

    #[test]
    fn el_catalogo_integrado_es_valido_y_variado() {
        let c = embedded_catalog();
        assert!(c.models.len() >= 12);
        let ram: Vec<u64> = c.models.iter().map(|m| m.min_ram_gb).collect();
        assert!(*ram.iter().min().unwrap() <= 4 && *ram.iter().max().unwrap() >= 32);
    }

    #[test]
    fn recomendaciones_por_equipo() {
        let m = cat();
        let rec = |ram: f64, t: usize| recommend(&m, &hw(ram, t)).unwrap();
        assert_eq!(rec(4.0, 2), "qwen2.5-0.5b");
        assert_eq!(rec(8.0, 2), "qwen2.5-1.5b");
        assert_eq!(rec(8.0, 4), "qwen2.5-3b");
        assert_eq!(rec(16.0, 4), "gemma-3-4b");
        // El equipo del usuario: 32 GB y 4 hilos seguros → Gemma 3 4B (como antes).
        assert_eq!(rec(32.0, 4), "gemma-3-4b");
        // Con más hilos caben modelos mayores a buena velocidad.
        assert_eq!(rec(32.0, 6), "qwen2.5-7b");
        assert_eq!(rec(64.0, 6), "qwen2.5-7b");
    }

    #[test]
    fn nunca_recomienda_algo_que_no_cabe() {
        let m = cat();
        for ram in [2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 128.0] {
            for t in [1usize, 2, 4, 6, 8] {
                let h = hw(ram, t);
                let id = recommend(&m, &h).unwrap();
                let model = m.iter().find(|x| x.id == id).unwrap();
                if ram >= 4.0 {
                    assert_ne!(assess(model, &h).fit, Fit::Heavy, "{id} con {ram} GB/{t} hilos");
                }
            }
        }
    }

    #[test]
    fn mas_ram_nunca_recomienda_un_modelo_peor() {
        let m = cat();
        let q = |ram: f64| {
            let id = recommend(&m, &hw(ram, 4)).unwrap();
            m.iter().find(|x| x.id == id).unwrap().quality
        };
        let mut prev = 0;
        for ram in [4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 64.0] {
            let cur = q(ram);
            assert!(cur >= prev, "con {ram} GB la calidad bajó de {prev} a {cur}");
            prev = cur;
        }
    }

    #[test]
    fn marca_como_pesado_lo_que_no_cabe() {
        let m = cat();
        let big = m.iter().find(|x| x.id == "qwen2.5-32b").unwrap();
        assert_eq!(assess(big, &hw(8.0, 4)).fit, Fit::Heavy);
        assert_eq!(assess(big, &hw(16.0, 4)).fit, Fit::Heavy);
        // Aunque quepa de sobra, en CPU un 32B va a ~1 palabra/s: no se recomienda.
        assert_eq!(assess(big, &hw(128.0, 8)).fit, Fit::Heavy);
        let mid = m.iter().find(|x| x.id == "qwen2.5-14b").unwrap();
        assert_eq!(assess(mid, &hw(128.0, 8)).fit, Fit::Smooth);
        let tiny = m.iter().find(|x| x.id == "qwen2.5-0.5b").unwrap();
        assert_eq!(assess(tiny, &hw(4.0, 2)).fit, Fit::Good);
    }

    #[test]
    fn el_disco_lleno_descarta_modelos() {
        let m = cat();
        let mut h = hw(32.0, 4);
        h.free_disk_gb = Some(3.0);
        let id = recommend(&m, &h).unwrap();
        let model = m.iter().find(|x| x.id == id).unwrap();
        assert!(model.size_mb < 2000, "recomendó {id} con 3 GB libres");
        assert!(!assess(m.iter().find(|x| x.id == "gemma-3-4b").unwrap(), &h).disk_ok);
    }

    #[test]
    fn avisa_si_ahora_hay_poca_ram_libre() {
        let m = cat();
        let mut h = hw(16.0, 4);
        h.available_ram_gb = 2.0;
        assert!(assess(m.iter().find(|x| x.id == "gemma-3-4b").unwrap(), &h).low_ram_now);
        h.available_ram_gb = 12.0;
        assert!(!assess(m.iter().find(|x| x.id == "gemma-3-4b").unwrap(), &h).low_ram_now);
    }

    #[test]
    fn alternativas_mas_rapida_y_mas_potente() {
        let m = cat();
        let h = hw(32.0, 4);
        let rec = recommend(&m, &h).unwrap();
        let (lighter, stronger) = roles(&m, &h, &rec);
        let l = m.iter().find(|x| Some(&x.id) == lighter.as_ref()).unwrap();
        let s = m.iter().find(|x| Some(&x.id) == stronger.as_ref()).unwrap();
        let r = m.iter().find(|x| x.id == rec).unwrap();
        assert!(l.quality < r.quality && s.quality > r.quality);
        assert_eq!(assess(l, &h).speed, Speed::Fast);
    }

    #[test]
    fn orden_de_pantalla_pone_el_recomendado_primero() {
        let m = cat();
        let h = hw(32.0, 4);
        let rec = recommend(&m, &h).unwrap();
        let mut rows: Vec<_> = m.iter().cloned().map(|x| { let a = assess(&x, &h); (x, a) }).collect();
        sort_for_display(&mut rows, &rec);
        assert_eq!(rows[0].0.id, rec);
        let fits: Vec<Fit> = rows.iter().skip(1).map(|r| r.1.fit).collect();
        assert!(fits.windows(2).all(|w| w[0] <= w[1]));
    }

    // ── Validación del catálogo (un catálogo remoto no puede traer cualquier cosa) ──

    fn with(f: impl Fn(&mut serde_json::Value)) -> Result<Catalog, String> {
        let mut v: serde_json::Value = serde_json::from_str(EMBEDDED_CATALOG).unwrap();
        f(&mut v["models"][0]);
        parse_catalog(&v.to_string())
    }

    #[test]
    fn rechaza_urls_y_nombres_peligrosos() {
        assert!(with(|_| {}).is_ok());
        let bad_urls = [
            "http://huggingface.co/a/b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://evil.com/a/b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co.evil.com/a/b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co@evil.com/a/b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co/a/b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf?x=1",
            "https://huggingface.co/a/b/blob/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "https://huggingface.co/../b/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
            "file:///C:/Windows/system32/cmd.exe",
        ];
        for u in bad_urls {
            assert!(with(|m| m["url"] = u.into()).is_err(), "aceptó {u}");
        }
        for f in ["../x.gguf", "a/b.gguf", "a\\b.gguf", "model.exe", "model.gguf.exe", ".gguf..gguf", ""] {
            assert!(with(|m| { m["filename"] = f.into(); }).is_err(), "aceptó nombre {f:?}");
        }
        for id in ["", "A", "-x", "a b", "a/b", "../x"] {
            assert!(with(|m| m["id"] = id.into()).is_err(), "aceptó id {id:?}");
        }
    }

    #[test]
    fn rechaza_valores_fuera_de_rango_y_duplicados() {
        assert!(with(|m| m["sizeMb"] = 5.into()).is_err());
        assert!(with(|m| m["sizeMb"] = 9_999_999.into()).is_err());
        assert!(with(|m| m["minRamGb"] = 0.into()).is_err());
        assert!(with(|m| m["quality"] = 11.into()).is_err());
        assert!(with(|m| m["paramsB"] = 0.into()).is_err());
        let mut v: serde_json::Value = serde_json::from_str(EMBEDDED_CATALOG).unwrap();
        let first = v["models"][0].clone();
        v["models"].as_array_mut().unwrap().push(first);
        assert!(parse_catalog(&v.to_string()).is_err());
        assert!(parse_catalog("{}").is_err());
        assert!(parse_catalog("no es json").is_err());
        assert!(parse_catalog(r#"{"version":1,"models":[]}"#).is_err());
        assert!(parse_catalog(&"x".repeat(300_000)).is_err());
    }
}
