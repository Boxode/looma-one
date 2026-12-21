# Servidores MCP compartidos

Configuras un servidor MCP **por HTTP** una vez en Looma One (IA y MCP → Servidores MCP compartidos) y eliges qué apps de la suite pueden usarlo. Las apps no guardan ni ven su autenticación.

## Dónde vive cada cosa
- **Cabecera de autenticación** (p. ej. `Authorization: Bearer …`): solo en el llavero del sistema (`com.looma.one`, entrada `mcp:<id>`). La interfaz solo recibe «hay autenticación» y los últimos 4 caracteres; el campo se vacía al guardar.
- **Configuración no secreta** (nombre, URL, cabecera, activado, apps autorizadas): `LoomaSuite/mcp-servers.json`.
- Los servidores **stdio** (programas que se lanzan en el equipo) NO se centralizan: cada app los valida y ejecuta por su cuenta.

## Contrato del gateway
Con el token de la app (igual que para `/v1`):
- `GET /mcp` → `{ "servers": [{ "id", "name", "path": "/mcp/<id>" }] }`: solo los servidores activados y autorizados para esa app.
- `POST /mcp/<id>` (y `DELETE` para cerrar sesión) → reenvía el cuerpo JSON-RPC al servidor y devuelve su respuesta tal cual (JSON o SSE). Se pasan `Mcp-Session-Id` y `Mcp-Protocol-Version` en ambos sentidos; el resto de cabeceras de la app (token, `Cookie`, …) no se reenvían, ni las del servidor (p. ej. `Set-Cookie`) se devuelven.
- Errores: `403 mcp_not_allowed` (la app no tiene permiso), `404` (no existe), `503 mcp_unavailable` (desactivado o sin conexión).

## Defensas
- Por defecto ninguna app tiene permiso sobre ningún servidor; es una casilla por servidor y app.
- La URL debe ser `https://…` (o `http://` hacia este equipo), sin usuario, `?` ni `#`: los secretos van en la cabecera, no en la URL. No se siguen redirecciones (la cabecera no acompaña a un desvío).
- Nombres de cabecera reservados (`Host`, `Cookie`, `Origin`, `Content-Length`, …) rechazados; valores sin saltos de línea.
- «Probar» hace un `initialize` MCP real (inicia sesión; no ejecuta herramientas).

## Looma Docs
Docs lista automáticamente los servidores que le compartiste (aparecen como «Nombre (Looma One)», «Compartido por Looma One») y los conecta por el gateway con su propio token. No se guardan en su configuración: se piden a Looma One cada vez, así que si lo cierras desaparecen de la lista.

## Pendiente
Las apps Sheets, Slides y PDF aún no consumen esta lista. Las respuestas GET de larga duración (flujo SSE iniciado por el servidor) no se proxifican todavía.
