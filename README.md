# Looma One

Centro de escritorio de la suite Looma: instala, actualiza y administra **Looma Docs, Sheets, Slides y PDF**, con IA local, MCP y trabajo sin conexión. Rust + Tauri v2 (sin Electron). Open source (Apache-2.0).

- Web y descargas: <https://getlooma.one/apps/desktop>
- Estado: **secciones 1 a 5 del plan** (base, catálogo e Inicio, instalar/actualizar, deep links, cuenta). Las demás aparecen como marcadores en la interfaz.

## Plan de construcción

| # | Sección | Estado |
|---|---|---|
| 1 | Base: Tauri v2 + React 19, tokens Looma, protocolo `looma://`, CI | ✅ |
| 2 | Catálogo (`apps.json`) e Inicio | ✅ |
| 3 | Instalar y actualizar (sha256, restaurar versión anterior) | ✅ Windows verificado en pruebas; macOS/Linux sin probar |
| 4 | Deep links y relación con las apps (abrir apps, peticiones, contrato) | ✅ |
| 5 | Cuenta (Supabase, PKCE, 2FA TOTP) — ver [docs/ACCOUNT.md](docs/ACCOUNT.md) | ✅ falta probar un inicio de sesión real |
| 6 | IA local, BYOK y MCP centralizados | ✅ motor local, gateway, claves BYOK y MCP compartido ([LOCAL-AI](docs/LOCAL-AI.md), [GATEWAY](docs/GATEWAY.md), [PROVIDERS](docs/PROVIDERS.md), [MCP](docs/MCP.md)); Docs ya los usa |
| 7 | Archivos y cola sin conexión | ✅ recientes de la suite y cola de instalaciones ([FILES](docs/FILES.md)); Docs ya publica sus recientes; sin sincronización de documentos en la nube |
| 8 | Ajustes, diagnóstico y distribución | ✅ Ajustes y diagnóstico, portable, autoactualización verificada y flujo de publicación ([RELEASE](docs/RELEASE.md)); sin firma de instaladores |

## Contrato con las apps de la suite

Resumen; el detalle (integración, añadir apps, abrir apps) está en [docs/DEEP-LINKS.md](docs/DEEP-LINKS.md).

Las apps (p. ej. Looma Docs) detectan y abren Looma One con el protocolo `looma://`. Looma One solo acepta estas formas exactas (lista cerrada, en `src-tauri/src/commands/deep_link.rs`):

- `looma://open`
- `looma://install/<app-id>` con `app-id` ∈ `looma-docs`, `looma-sheets`, `looma-slides`, `looma-pdf`

Un enlace es solo una petición: nunca instala nada sin que la persona lo confirme en la ventana. En producción el instalador registra el esquema (`plugins.deep-link` en `tauri.conf.json`); en desarrollo se registra para el ejecutable de depuración.

## Desarrollo

Requisitos: Node 22+, pnpm 12, Rust estable. En Linux, además WebKitGTK 4.1.

```powershell
pnpm install
pnpm desktop        # ventana de escritorio (tauri dev)
pnpm dev            # solo la interfaz, en el navegador (puerto 5174)
pnpm test:all       # tipos + Vitest + tests de Rust
```

## Estructura

```
src/                  interfaz (React 19, Tailwind 4, zustand)
  config/             constantes (versión, lista cerrada de apps)
  services/           acceso a Tauri y deep links
  store/              estado (zustand)
  styles/             tokens de diseño compartidos con Looma Docs
  ui/shell/           barra de título, navegación y secciones
src-tauri/            backend Rust (Tauri v2)
  src/commands/       deep_link, catalog, installed, install, download, runner, launch, web
tests/                Vitest: deep links, coherencia de versiones, CSP y capacidades
```

La versión vive en tres sitios que deben coincidir (`tauri.conf.json`, `package.json`, `Cargo.toml`); un test lo comprueba.

## Instalar y actualizar (convivencia con las apps)

Looma One y cada app (p. ej. Looma Docs) tienen su propio actualizador y ambos pueden cambiar la versión instalada. Por eso Looma One **nunca asume** una versión: la relee al arrancar, al recuperar el foco y tras cada operación.

- La interfaz solo indica *qué app* y *qué archivo del catálogo*; Rust decide URL, tamaño y hash desde el catálogo guardado.
- Descarga solo por HTTPS desde GitHub Releases o `cdn.getlooma.one`; cada redirección se valida.
- Nada se ejecuta si el sha256 no coincide. Los instaladores verificados se guardan (2 versiones por app) para **volver a la anterior**.
- Windows: `.exe` con `/S` o `.msi` con `msiexec /qn`. macOS: copia la `.app` del `.dmg`. Linux: solo AppImage (`.deb`/`.rpm` piden administrador).
- Límite conocido: el hash viaja en el mismo catálogo HTTPS; protege contra archivos corruptos o alterados en el CDN, no contra un catálogo comprometido (haría falta firmar los releases).
