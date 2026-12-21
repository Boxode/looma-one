# IA local compartida (sección 6b)

Looma One administra **un solo motor** (llama.cpp) y **un solo juego de modelos** GGUF para toda la suite, en la carpeta compartida `LoomaSuite` (`%APPDATA%\LoomaSuite`, `~/Library/Application Support/LoomaSuite`, `~/.local/share/LoomaSuite`). No toca la carpeta de ninguna app.

## Seguridad

- **Motor:** se descarga de GitHub Releases (`ggml-org/llama.cpp`) y solo se instala si la release publica el sha256 del paquete (`digest`). Se verifica mientras baja, antes de extraer. Del ZIP solo se extraen `llama-server.exe` y las DLL, aplanadas.
- **Modelos:** solo de Hugging Face (`huggingface.co`, `*.hf.co`), con redirecciones validadas salto a salto. Hugging Face anuncia el sha256 y el tamaño reales (`x-linked-etag`, `x-linked-size`); el archivo se verifica contra ellos y contra el tamaño del catálogo (±15–25 %). Sin hash publicado, no se instala.
- **Servidor:** solo en `127.0.0.1`, con clave aleatoria de 256 bits (`--api-key-file`; nunca en la línea de comandos ni en `engine.json`). Puerto desde 11440 (Docs usa 11439).
- Los archivos se escriben como `.part` y solo se renombran si la verificación pasa; cancelar descarta el `.part`.
- Los modelos del catálogo se validan con las mismas reglas estrictas que en Docs (URLs, nombres, rangos).

## Qué hay y qué falta

- Hecho: catálogo con recomendación según RAM/hilos/disco, instalar y encender, apagar, quitar del disco, cancelar, probar con una pregunta, `engine.json` (puerto, modelo, pid; sin clave) para descubrimiento.
- Se apaga al cerrar Looma One. Si la app se cierra de forma abrupta, el proceso puede quedar vivo.
- Hecho en 6c: gateway con tokens por app (ver [GATEWAY.md](GATEWAY.md)), encendido bajo demanda, apagado por inactividad (15 min) y reutilizar los modelos de Docs (enlace duro: no ocupa espacio extra).
- Falta: actualizar el motor, catálogo remoto desde el CDN, apagar un motor huérfano tras un cierre abrupto, el cambio en Docs para usar el gateway.
- No verificado en macOS/Linux (el código de extracción `tar.gz` no se compiló aquí).
