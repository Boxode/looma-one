# Gateway de IA para las apps de la suite

Looma One expone un gateway local compatible con la API de OpenAI. Las apps **no** hablan con el motor ni conocen su clave: usan un **token propio** que Looma One les entrega y que el usuario puede revocar desde la sección «IA y MCP».

## Cómo lo usa una app (contrato)

1. Leer `<LoomaSuite>/gateway.json` → `{ "version": 1, "port": 11430, "endpoint": "http://127.0.0.1:11430/v1" }`.
   `<LoomaSuite>` = `%APPDATA%\LoomaSuite` · `~/Library/Application Support/LoomaSuite` · `~/.local/share/LoomaSuite`.
   Si el archivo no existe, Looma One no está abierto: la app usa su IA propia (o avisa).
2. Leer su token: `<LoomaSuite>/tokens/<app-id>.token` (`looma-docs`, `looma-sheets`, `looma-slides`, `looma-pdf`). **Releer en cada petición fallida con 401**: el usuario puede haberlo revocado.
3. Llamar con `Authorization: Bearer <token>` y un `Host` igual a `127.0.0.1:<puerto>` (o `localhost`). **No enviar `Origin`**: se rechaza (una página web no puede usar el gateway), así que debe llamarse desde código nativo (Rust), no desde `fetch` del webview.

| Ruta | Descripción |
|---|---|
| `GET /health` | Sin token. `{ "status": "ok" }`. |
| `GET /v1/models` | Modelos ya instalados (lista OpenAI). |
| `POST /v1/chat/completions` | Chat. Admite `stream: true` (SSE). |

Cualquier otra ruta → 404. `max_tokens` se limita a 4096 (1024 por defecto), `n` siempre 1, cuerpo máx. 2 MB, 4 peticiones simultáneas.

### Errores
- `401` token inválido o revocado · `403` Host/Origin no permitidos · `400` cuerpo inválido · `413` demasiado grande.
- `503` motor no disponible: no hay motor/modelo instalado (el gateway **nunca descarga**; el mensaje indica abrir Looma One), Looma One está instalando, o demasiadas peticiones.

## Nube (BYOK)
Un modelo con prefijo `proveedor/modelo` (p. ej. `openai/gpt-4o-mini`) se enruta al proveedor con la clave que guardó la persona, solo si activó **«Permitir nube»** para esa app; si no, `403 cloud_not_allowed`. Detalles en [PROVIDERS.md](PROVIDERS.md).

## MCP compartido
`GET /mcp` y `POST|DELETE /mcp/<id>` reenvían a los servidores MCP que la persona compartió con la app, añadiendo su autenticación. Ver [MCP.md](MCP.md).

## Comportamiento
- Si el motor está apagado, la primera petición lo enciende (último modelo usado, o el más capaz ya instalado): unos segundos.
- Se apaga tras 15 min sin uso (no mientras haya peticiones en curso ni durante una instalación).
- Los tokens son 256 bits aleatorios, uno por app, en archivos del usuario (0600 en macOS/Linux). Revocar genera uno nuevo.

## Seguridad: lo que NO protege
Cualquier proceso del mismo usuario puede leer los archivos de token, igual que hoy lee `ai_config.json` de cada app. El gateway no es un límite contra malware que ya corre como el usuario; protege contra páginas web (Host/Origin), contra otros usuarios del equipo (permisos de carpeta), y permite revocar y ver qué app lo usa.

## Looma Docs
Docs ya lo usa: proveedor «Looma One (IA local compartida)» en el panel de IA (código en `looma_gateway.rs` de Docs). Se elige a mano; no requiere API Key.
