# Contrato entre Looma One y las apps de la suite

Looma One y cada app (Docs, Sheets, Slides, PDF) se hablan por dos canales, y solo por esos.

## 1. App → Looma One: enlaces `looma://`

| Enlace | Efecto en Looma One |
|---|---|
| `looma://open` | Trae la ventana al frente. |
| `looma://install/<app-id>` | Muestra una petición para instalar o actualizar esa app y resalta su tarjeta. **No instala nada:** la persona pulsa el botón. |

`<app-id>` ∈ `looma-docs`, `looma-sheets`, `looma-slides`, `looma-pdf` (los `id` del catálogo).

Reglas de interpretación (en `src-tauri/src/commands/deep_link.rs`, con tests):

- Coincidencia **exacta**: sin mayúsculas, barra final, parámetros, `#`, espacios ni rutas relativas. Cualquier otra cosa se descarta y no se explica (no hay canal de errores hacia quien lo lanzó).
- Un enlace es solo una petición. Looma One decide qué mostrar según lo que realmente hay instalado (pide instalar, pide actualizar, «ya está al día», «todavía no disponible»).
- Si Looma One ya está abierta, el enlace se entrega a esa instancia. Si no, se abre con el enlace y la interfaz lo recoge cuando está lista.

### Cómo integrarlo en una app

1. **Detectar** Looma One: el instalador registra el protocolo `looma://` (Windows: `HKCU\Software\Classes\looma`; macOS: `Looma One.app`; Linux: `x-scheme-handler/looma`). Looma Docs ya lo hace en `looma_one.rs`.
2. **Abrirlo** con el enlace usando una **lista cerrada** (no construir enlaces con texto de la interfaz ni de la red). Docs solo permite hoy `looma://open` y `looma://install/looma-docs`.
3. Conservar su propio actualizador si se quiere: Looma One **no** asume ser el único que cambia versiones. Relee lo instalado al arrancar, al recuperar el foco y tras cada operación.

### Añadir una app nueva a la suite

Hay que tocar tres sitios que deben coincidir (los tests lo comprueban):

1. `SUITE_APP_IDS` en `src-tauri/src/commands/deep_link.rs`.
2. `SUITE_PRODUCTS` en `src-tauri/src/commands/installed.rs` (id → nombre de producto de Tauri).
3. `SUITE_APP_IDS` y `SUITE_APP_NAMES` en `src/config/app.ts`.

Y que el catálogo de la web (`apps.json`) la publique con `deepLink: "looma://install/<id>"`. Un test de Rust lee una copia del catálogo real (`tests/fixtures/apps.json`) y comprueba que todos sus enlaces se entienden.

## 2. Looma One → app: abrirla

Las apps no registran protocolo propio. Looma One localiza el ejecutable donde lo dejó el instalador de la app y lo lanza como proceso independiente (sigue abierto aunque se cierre Looma One). Solo recibe el `id`; la ruta nunca viene de fuera.

- **Windows:** `DisplayIcon` / `InstallLocation` de la clave de desinstalación `…\Uninstall\<Producto>` (HKCU, HKLM). Sin ejecutables ambiguos: si no hay uno claro, no adivina.
- **macOS:** `/Applications/<Producto>.app` o `~/Applications`, con `open`.
- **Linux:** AppImage instalado por Looma One en `~/.local/share/looma/apps`.

Para que una app sea localizable en Windows basta con el instalador estándar de Tauri (NSIS o MSI) con `productName` = nombre de la tabla `SUITE_PRODUCTS`.
