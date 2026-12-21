import { useState, type FormEvent } from 'react';
import { APP_LABELS, MCP_APP_IDS, authStatus, validMcpUrl, type McpServer } from '@/services/ai/mcpService';
import { useMcpStore } from '@/store/useMcpStore';

const field = 'min-w-0 flex-1 border border-looma-hairline-strong bg-looma-surface px-3 py-1.5 text-[13px] text-looma-text placeholder:text-looma-muted focus:border-looma-accent';
const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';
const primary = 'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';

function AddForm() {
  const { add, busyId } = useMcpStore();
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [header, setHeader] = useState('Authorization');
  const [secret, setSecret] = useState('');
  const ok = name.trim().length > 0 && validMcpUrl(url);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!ok) return;
    const value = secret;
    setSecret('');
    if (await add({ name, url, headerName: header, secret: value })) {
      setName('');
      setUrl('');
    }
  };

  return (
    <form onSubmit={(e) => void submit(e)} aria-label="Añadir servidor MCP" className="grid gap-2 border border-looma-hairline bg-looma-surface p-4">
      <h3 className="font-serif text-xl text-looma-text">Añadir servidor</h3>
      <div className="grid gap-2 sm:grid-cols-2">
        <input className={field} placeholder="Nombre" value={name} maxLength={60} onChange={(e) => setName(e.target.value)} aria-label="Nombre del servidor" />
        <input className={field} placeholder="https://servidor.ejemplo.com/mcp" value={url} maxLength={300} onChange={(e) => setUrl(e.target.value)} aria-label="Dirección del servidor MCP" />
        <input className={field} placeholder="Cabecera (Authorization)" value={header} maxLength={40} onChange={(e) => setHeader(e.target.value)} aria-label="Nombre de la cabecera de autenticación" />
        <input className={field} type="password" autoComplete="off" spellCheck={false} placeholder="Valor (p. ej. Bearer …) — opcional" value={secret} onChange={(e) => setSecret(e.target.value)} aria-label="Valor de la cabecera de autenticación" />
      </div>
      {url.trim() !== '' && !validMcpUrl(url) && <p className="text-[11px] text-looma-rose">Usa https://… (o http://127.0.0.1:… para un servidor local), sin usuario, «?» ni «#». La clave va en la cabecera, no en la URL.</p>}
      <div>
        <button type="submit" className={primary} disabled={!ok || busyId === 'new'}>
          Añadir
        </button>
      </div>
    </form>
  );
}

function ServerCard({ s }: { s: McpServer }) {
  const { busyId, tests, update, setSecret, clearSecret, remove, setApp, test } = useMcpStore();
  const [secret, setSecretValue] = useState('');
  const busy = busyId === s.id;
  const result = tests[s.id];

  const save = async (e: FormEvent) => {
    e.preventDefault();
    const v = secret.trim();
    if (v.length < 4) return;
    setSecretValue('');
    await setSecret(s.id, v);
  };

  return (
    <li className="border border-looma-hairline bg-looma-surface p-4">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h3 className="font-serif text-xl text-looma-text">{s.name}</h3>
        <span className="font-mono text-[10px] tracking-wider text-looma-muted uppercase">{s.enabled ? 'Activado' : 'Desactivado'}</span>
      </div>
      <p className="mt-1 break-all font-mono text-[11px] text-looma-muted">{s.url}</p>
      <p className="mt-1 font-mono text-[11px] text-looma-muted">{authStatus(s)}</p>

      <form onSubmit={(e) => void save(e)} className="mt-3 flex gap-2" aria-label={`Autenticación de ${s.name}`}>
        <input type="password" autoComplete="off" spellCheck={false} value={secret} onChange={(e) => setSecretValue(e.target.value)} placeholder="Valor nuevo (reemplaza el actual)" aria-label={`Valor de ${s.headerName} para ${s.name}`} className={field} disabled={busy} />
        <button type="submit" className={primary} disabled={busy || secret.trim().length < 4}>
          Guardar
        </button>
      </form>

      <fieldset className="mt-3">
        <legend className="text-[11px] text-looma-muted-strong">Apps que pueden usarlo (ninguna por defecto)</legend>
        <div className="mt-1 flex flex-wrap gap-4">
          {MCP_APP_IDS.map((a) => (
            <label key={a} className="flex items-center gap-2 text-[12px] text-looma-muted-strong">
              <input type="checkbox" checked={s.apps.includes(a)} disabled={busy} onChange={(e) => void setApp(s.id, a, e.target.checked)} />
              {APP_LABELS[a]}
            </label>
          ))}
        </div>
      </fieldset>

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button type="button" className={secondary} disabled={busy} onClick={() => void test(s.id)} title="Inicia una sesión MCP con el servidor (no ejecuta herramientas)">
          {busy ? 'Trabajando…' : 'Probar'}
        </button>
        <label className="flex items-center gap-2 text-[12px] text-looma-muted-strong">
          <input type="checkbox" checked={s.enabled} disabled={busy} onChange={(e) => void update(s.id, { enabled: e.target.checked })} />
          Activado
        </label>
        {s.hasAuth && (
          <button type="button" className={secondary} disabled={busy} onClick={() => void clearSecret(s.id)}>
            Quitar autenticación
          </button>
        )}
        <button type="button" className={secondary} disabled={busy} onClick={() => void remove(s.id)}>
          Eliminar
        </button>
      </div>
      {result && (
        <p role="status" className={result.ok ? 'mt-2 text-[12px] text-looma-accent' : 'mt-2 text-[12px] text-looma-rose'}>
          {result.text}
        </p>
      )}
    </li>
  );
}

export function McpSection() {
  const { servers, loaded, error } = useMcpStore();
  return (
    <>
      <h2 className="mt-10 font-serif text-2xl text-looma-text">Servidores MCP compartidos</h2>
      <p className="mt-2 max-w-xl text-[12px] leading-snug text-looma-muted-strong">
        Configura un servidor MCP (por HTTP) una vez y elige qué apps pueden usarlo. Las apps hablan con Looma One y este añade la cabecera de autenticación, que se guarda en el llavero del sistema: ninguna app la ve. Los servidores que se ejecutan como programa (stdio) siguen configurándose en cada app.
      </p>
      {error && (
        <p role="alert" className="mt-3 text-[12px] leading-snug text-looma-rose">
          {error}
        </p>
      )}
      <ul className="mt-4 grid gap-3">
        {servers.map((s) => (
          <ServerCard key={s.id} s={s} />
        ))}
      </ul>
      {loaded && servers.length === 0 && <p className="mt-3 text-[13px] text-looma-muted">Aún no hay servidores MCP compartidos.</p>}
      <div className="mt-4">
        <AddForm />
      </div>
    </>
  );
}
