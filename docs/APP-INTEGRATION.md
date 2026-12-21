# Conectar una app de la suite a Looma One

Hoy **solo Looma Docs** está conectada. Sheets, Slides y PDF aún no tienen repositorio en este equipo, así que esta lista es lo que cada una debe hacer el día que exista. Cada punto tiene su implementación de referencia en `looma-docs`.

| Qué | Contrato | Referencia en Docs |
| --- | --- | --- |
| **IA compartida** | Leer `LoomaSuite/gateway.json` y `tokens/<app-id>.token`; pedir `/v1/chat/completions` a `127.0.0.1`; releer el token si hay 401. Ver [GATEWAY.md](GATEWAY.md). Si no hay gateway o responde error, seguir con los modelos propios de la app (la IA propia nunca se quita). | `src-tauri/src/commands/looma_gateway.rs` |
| **MCP compartido** | `GET /mcp` (lista) y `POST /mcp/<id>` con el mismo token; mostrarlos como «Compartido por Looma One» y no guardarlos en su configuración propia. Ver [MCP.md](MCP.md). | `mcp.rs`, `mcp_client.rs`, `AiMcpPanel.tsx` |
| **Cuenta (sin iniciar sesión)** | `GET /account` con el mismo token: devuelve nombre, correo y foto (nunca tokens). Mostrar la cuenta como «Vinculada con Looma One», ocultar el inicio de sesión propio y dejar el cierre de sesión a Looma One. Recordar la última identidad para uso sin conexión. Ver [ACCOUNT.md](ACCOUNT.md). | `suite_files.rs` (`looma_one_account`), `loomaOneAccount.ts`, `useAccountStore.ts` |
| **Recientes** | Escribir `LoomaSuite/recent/<app-id>.json` (`{version:1, items:[{path,title,updatedMs}]}`, ≤ 50 elementos) al abrir/guardar. Ver [FILES.md](FILES.md). | `suite_files.rs`, `recentDocsService.ts` |
| **Abrir un archivo desde Looma One** | Aceptar la ruta como argumento de arranque (`startup_file`) y abrirla. | `suite_files.rs`, `App.tsx` |
| **Funcionar sin internet** | Nada de lo anterior necesita red: es todo local. Sin gateway, la app debe seguir usable. | — |

## Orden recomendado para una app nueva
1. Recientes + abrir archivo (visible enseguida en Looma One → Archivos).
2. Gateway de IA (usa el modelo que el usuario ya instaló en Looma One).
3. MCP compartido.

## Cómo comprobarlo
- Con Looma One abierto y un modelo encendido, la app debe aparecer en **IA y MCP → Apps conectadas** tras su primera petición, y su logo en el panel «Un motor para toda la suite» pasa a mostrar el punto verde.
- Revocar su acceso desde ahí debe hacer que la app pida un token nuevo sin reiniciar.
