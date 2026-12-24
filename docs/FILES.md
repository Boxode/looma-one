# Archivos y cola sin conexión

## Documentos recientes de la suite
Looma One → **Archivos** junta lo último que abriste o guardaste en cualquier app. **No sube nada a ningún sitio**: solo lee listas que las apps dejan en tu equipo.

### Contrato para las apps
Cada app escribe SOLO su archivo `LoomaSuite/recent/<app-id>.json` (un único escritor, escritura atómica):

```json
{ "version": 1, "items": [{ "path": "C:\\Users\\…\\Informe.docx", "title": "Informe", "updatedMs": 1700000000000 }] }
```

Looma One lo trata como dato no confiable: máx. 256 kB y 50 entradas por app (100 en total); solo rutas **absolutas**, sin `..`, sin caracteres de control y con una extensión propia de esa app (Docs: `.docx .looma .txt` · Sheets: `.xlsx .csv .looma` · Slides: `.pptx .ppsx .potx .pptm .ppsm .potm .ppt .pps .looma` · PDF: `.pdf`). Marca como «no está en su ubicación» lo que ya no existe.

**Abrir** lanza la app dueña pasándole la ruta como primer argumento; **Mostrar** abre el explorador en el archivo. En ambos casos Looma One solo actúa sobre una ruta que esté en la lista que acaba de leer (lo que manda la interfaz únicamente identifica la entrada).

Una app debe aceptar un documento como argumento de línea de comandos (es lo mismo que hace el sistema al hacer doble clic en un archivo asociado).

### Estado por app
- **Docs**: ya publica sus recientes (al abrir/guardar/quitar) y ya abre el documento recibido como argumento (también al hacer doble clic en un `.docx`).
- **Sheets, Slides, PDF**: pendientes de adoptar el contrato.

## Cola sin conexión
Si pides instalar o actualizar una app **sin internet**, el botón pasa a «Poner en cola». La petición queda en `LoomaSuite/one-queue.json` (durable, escritura atómica, máx. 20) y se atiende sola, **en orden**, al volver la conexión o al arrancar Looma One.

- Solo se guarda la intención («instalar la app X»): sin rutas, URL ni secretos. La versión y el instalador se eligen al ejecutarla, con el catálogo del momento, y se verifican con su sha256 como cualquier instalación.
- Si uno falla se detiene la cola (los siguientes suelen fallar por la misma causa), se anota el motivo y se suma un intento; tras 5 intentos queda «detenido» hasta que pulses **Reintentar** o **Quitar**.
- Una instalación que cancelas sale de la cola sin contar como fallo.
- No se instala nada en segundo plano si ya hay otra instalación en curso.

## No incluido
La sincronización de documentos con la nube: hoy no existe un servicio donde guardarlos y no se subirá nada sin diseñarlo antes (cifrado, cuotas, cuenta).
