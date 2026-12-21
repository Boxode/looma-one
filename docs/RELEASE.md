# Publicar Looma One, portable y autoactualización

## Cómo se publica
`.github/workflows/release.yml` (misma mecánica que Looma Docs):

1. **Pruebas** (`ci.yml` por `workflow_call`): si algo falla, no se compila ni se publica nada.
2. **Preparar**: la versión sale de `src-tauri/tauri.conf.json`; `package.json` y `src-tauri/Cargo.toml` deben coincidir o el flujo falla. Si en `main` no existe la etiqueta `v<versión>`, es un lanzamiento **estable** (se crea la etiqueta); si existe, se publica un `build-N` de prueba. Subir a mano una etiqueta `v*` también publica estable.
3. **Compilar** Windows (.exe NSIS + .msi), macOS (.dmg universal) y Linux (.AppImage/.deb/.rpm) y subirlos al lanzamiento.
4. **Portable**: Windows (`Looma-One-portable-<v>-windows-x64.zip` con `Looma One.exe` + `portable.txt`), Linux (AppImage) y macOS (`.zip` con la `.app`, Apple Silicon).
5. **Notas** del lanzamiento a partir de los commits convencionales (`scripts/release-notes.mjs`).
6. **Avisar al sitio** (solo estables): `repository_dispatch` `app-release` con `app=looma-one` a `Boxode/looma-website`, que reescribe su catálogo leyendo los archivos reales del lanzamiento (tamaño y sha256). Ver `RELEASE-AUTOMATION.md` en el repositorio del sitio.

Publicar = subir la versión (los tres archivos) a `main`.

### Configuración única en el repositorio de Looma One
- Secreto **`SITE_DISPATCH_TOKEN`**: token de grano fino con *Contents: read/write* sobre el repositorio del sitio.
- Variables (no secretas) **`VITE_SUPABASE_URL`** y **`VITE_SUPABASE_PUBLISHABLE_KEY`** (valores públicos de la cuenta).
- El repositorio debe ser público (los enlaces de descarga son de GitHub Releases) y llamarse como el catálogo espera (`Boxode/looma-one`).

> Los instaladores no están firmados (ni Authenticode ni notarización de Apple): SmartScreen/Gatekeeper avisarán. Es una decisión de distribución pendiente.

## Edición portable
Un `portable.txt` junto al programa activa el modo portable:
- El perfil del WebView (sesión de la cuenta) se guarda en `LoomaData/` junto al programa.
- **No registra `looma://` por sí sola** y no se actualiza sola. En **Ajustes → Enlaces looma://** hay un botón «Registrar en este equipo» (escribe en el registro del usuario, apuntando a esa ubicación exacta; si mueves la carpeta deja de funcionar y se puede quitar desde el mismo sitio).
- Lo compartido con las apps (modelos, recientes, cola, gateway) sigue en `LoomaSuite`: las apps lo leen de ahí, por eso no se mueve con el programa.

## Autoactualización
Ajustes (y el aviso de Inicio) ofrecen **Actualizar a X** cuando el catálogo trae una versión de `launcher` más nueva. Usa **el mismo camino verificado que las demás apps**: instalador de la entrada `launcher` del catálogo, dirección de GitHub Releases (`v<versión>` si no hay etiqueta), tamaño acotado y **sha256 comprobado antes de ejecutar**. En Windows el instalador se lanza sin esperarlo y Looma One se cierra a los 2,5 s para que pueda reemplazar sus archivos; hay que abrirlo de nuevo.

- No se hace nada sin que la persona pulse el botón.
- Mientras el catálogo tenga el hash pendiente (`PENDING_RELEASE_BUILD_HASH`) o falte el instalador, no se ofrece ni se instala.
- La edición portable no se actualiza sola (instalaría una segunda copia): avisa y remite a la web.
- **Límite de este diseño:** la confianza se apoya en el catálogo del sitio (igual que con las otras apps). Un actualizador firmado de Tauri (clave de firma propia y `latest.json`) sería independiente del sitio; requiere generar y custodiar una clave privada, así que se deja como decisión futura.

## Diagnóstico
Ajustes → Diagnóstico genera un informe (versión, sistema, estado de looma://, gateway, motor, recuentos) para pegar en una consulta. No incluye claves, tokens ni contenido de documentos, y sustituye tu carpeta personal por `~`.
