# Cuenta de Looma en el escritorio

Es la **misma cuenta que la web** (Supabase Auth). Looma One solo usa la clave pública (*publishable*); nunca una `service_role`.

## Qué hace la app

- Inicio de sesión con correo y contraseña, o con Google / Microsoft / GitHub.
- Con proveedores: se abre el **navegador del sistema** (nunca un formulario dentro de la app), con PKCE y retorno a `http://127.0.0.1:<puerto>/callback`. El puerto es efímero, solo escucha en loopback, admite un inicio de sesión a la vez y se puede cancelar.
- **Verificación en dos pasos (TOTP):** si la cuenta la tiene, la sesión no se da por iniciada hasta pasar el código de 6 dígitos. Si no se puede comprobar el nivel (sin red), tampoco. Otros tipos de factor se dirigen a la web.
- Registro, olvido de contraseña, créditos/plan, cambio de contraseña o correo, 2FA y borrar la cuenta se hacen en la web (la app abre solo páginas de una lista cerrada).
- Cerrar sesión borra la sesión de este equipo aunque no haya conexión.

## Decisiones de seguridad

1. **No se comparten tokens entre apps.** Cada app guarda su sesión en el almacenamiento de su propia ventana. Supabase rota los refresh tokens: usar uno desde otro proceso dispara la revocación por «token comprometido» (que la web tiene activada). Con el navegador ya autenticado, entrar en cada app con un proveedor es un solo clic.
2. **La sesión vive en el almacenamiento de la ventana** (igual que Looma Docs), no en el llavero del sistema. Guardarla cifrada con una clave del llavero queda como endurecimiento para la sección 8.
3. `open_external_url` solo acepta páginas de `getlooma.one` y, de Supabase, únicamente `/auth/v1/authorize`.
4. Los créditos y la suscripción **no se muestran en la app**: las rutas de la web (`/api/account/*`) exigen la cookie del sitio y mismo origen. Mostrarlos aquí requiere un endpoint con *bearer token* en la web.

## Configuración necesaria (fuera de este repositorio)

- **Compilación:** `VITE_SUPABASE_URL` y `VITE_SUPABASE_PUBLISHABLE_KEY` (valores públicos, los mismos de la web). En local van en `.env.local` (ignorado por git); en el CI de releases, como *variables* del repositorio.
- **Supabase → Authentication → URL configuration → Redirect URLs:** debe permitir `http://127.0.0.1:*/callback` (el puerto cambia en cada inicio de sesión). Sin eso, el inicio de sesión con proveedores vuelve a la web en lugar de a la app. La web documenta una lista de permitidos más estricta (solo `https://getlooma.one/auth/callback` y la URL local de desarrollo): hay que añadir esta entrada para Looma One y para Looma Docs.

## Cuenta compartida con las apps de la suite
Se inicia sesión **una sola vez, en Looma One**. Docs, Sheets, Slides y PDF quedan vinculadas sin pedir credenciales: reciben el **nombre, el correo y la foto** y los usan (autor de los documentos, avatar).

- **Qué se comparte:** sólo identidad (`id`, `email`, `name`, `provider`, `avatar`). **Nunca** el access token ni el refresh token: Supabase rota los refresh tokens y usar uno desde otro proceso revoca la sesión. La sesión sólo existe en Looma One.
- **Cómo:** la interfaz publica la identidad al arrancar la sesión (`account_publish`) y la borra al cerrar sesión o mientras falte el segundo paso (2FA). El gateway la sirve en `GET /account` con el token de cada app (mismo contrato que `/v1` y `/mcp`).
- **La foto** la descarga Looma One (sólo `https`, sin IPs ni `localhost`, ≤ 256 kB, sólo PNG/JPEG/GIF/WebP, nunca SVG) y la entrega ya incrustada (`data:`): las apps no tocan la red.
- **En memoria:** la identidad no se guarda en disco en Looma One. Cada app puede recordar la última (nombre y foto, no secretos) para mostrarla aunque Looma One esté cerrado o no haya internet.
- **Cerrar sesión** se hace en Looma One; las apps dejan de mostrar la cuenta en cuanto lo consultan (al enfocar la ventana y cada 30 s).
- **Respuesta:** `{"signedIn":false}` o `{"signedIn":true,"id","email","name","provider","avatar"}`.

Si una app necesitara llamadas autenticadas a la nube de Looma (créditos de Studio), no se le daría la sesión: se añadiría un endpoint que entregue tokens de acceso **cortos** generados por Looma One.
