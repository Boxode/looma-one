# Proveedores en la nube con tus claves (BYOK)

Opcional. Si prefieres un modelo en la nube (OpenAI, Anthropic, Google, xAI o uno «personalizado» compatible con OpenAI), guardas tu clave **una vez** en Looma One y las apps de la suite la usan sin verla.

## Dónde vive cada cosa
- **La clave:** solo en el llavero del sistema (Credential Manager / Keychain / Secret Service), bajo el servicio `com.looma.one`. Nunca en un archivo de Looma One ni en la interfaz: la pantalla recibe solo «hay clave» y los últimos 4 caracteres, y el campo se vacía al guardar.
- **La configuración no secreta** (modelo, URL del proveedor personalizado, activado, qué apps tienen permiso): `LoomaSuite/ai-cloud.json`.

## Cómo la usa una app
Por el gateway (ver [GATEWAY.md](GATEWAY.md)), pidiendo el modelo `proveedor/modelo`, por ejemplo `openai/gpt-4o-mini`, `anthropic/claude-sonnet-5-5`, `google/gemini-2.5-flash`, `grok/grok-3-mini`, `custom/<modelo>`. Un nombre sin prefijo va al motor local. El gateway cambia el token de la app por la clave del proveedor, ajusta `model` y reenvía; la respuesta (incluido `stream: true`) vuelve tal cual. `GET /v1/models` lista, además de los locales, los `proveedor/modelo` listos para usar.

## Dos permisos, ambos tuyos
1. El proveedor debe estar **activado y con clave** en Looma One.
2. La app debe tener activado **«Permitir nube»** (Apps conectadas). Por defecto ninguna app puede enviar nada fuera de tu equipo; sin permiso el gateway responde `403 cloud_not_allowed` y no sale ninguna petición.

## Límites y defensas
- Destinos fijos por proveedor (las APIs compatibles con OpenAI de cada uno). Solo «personalizado» acepta una URL: `https://…` o `http://` hacia este mismo equipo (127.0.0.1/localhost); sin usuario/contraseña, consulta ni fragmento.
- Sin redirecciones al reenviar (la clave no acompaña a un desvío) y solo https salvo bucle local.
- El token de la app no se reenvía al proveedor; la clave del proveedor no se reenvía a la app.
- Los errores del proveedor se explican sin incluir nunca la clave (el `Debug` del destino la oculta).
- **«Probar»** envía una pregunta corta real al proveedor: puede consumir una fracción de tu saldo.

## Compatibilidad
Las rutas compatibles con OpenAI de Anthropic y Google son capas de compatibilidad de esos proveedores: cubren chat y herramientas básicas, pero no todas las funciones propias de cada uno.

## Relacionado
Servidores MCP compartidos: [MCP.md](MCP.md).
