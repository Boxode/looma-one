import { useEffect, useState, type FormEvent } from 'react';
import { SUITE_APP_IDS, SUITE_APP_NAMES, isSuiteAppId } from '@/config/app';
import { lastSeenLabel } from '@/services/ai/localAiService';
import { formatBytes } from '@/services/format';
import { useLocalAiStore } from '@/store/useLocalAiStore';
import { useProvidersStore } from '@/store/useProvidersStore';
import { ModelCard } from './ModelCard';
import { useMcpStore } from '@/store/useMcpStore';
import { McpSection } from './McpSection';
import { useSuiteStore } from '@/store/useSuiteStore';
import { useQueueStore } from '@/store/useQueueStore';
import { Constellation } from '@/ui/brand/Constellation';
import { logoOf } from '@/ui/apps/SuiteAppCard';
import { ProviderCard } from './ProviderCard';

const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';

export function AiView() {
  const { status, progress, workingOn, error, testReply, testing, gateway, refresh, refreshGateway, revokeApp, adoptDocs, start, stop, cancel, remove, test } = useLocalAiStore();
  const { providers, loaded: providersLoaded, error: providersError, refresh: refreshProviders, setAppCloud } = useProvidersStore();
  const refreshMcp = useMcpStore((m) => m.refresh);
  const online = useQueueStore((q) => q.online);
  const installedApps = useSuiteStore((st) => st.installed);
  const [prompt, setPrompt] = useState('¿Qué es un archivo GGUF? Responde en una frase.');

  useEffect(() => {
    void refresh();
    void refreshGateway();
    void refreshProviders();
    void refreshMcp();
  }, [refresh, refreshGateway, refreshProviders, refreshMcp]);

  const busy = workingOn !== null || status?.busy === true;
  const running = status?.models.find((m) => m.active);
  const pct = progress && progress.totalBytes > 0 ? Math.min(100, Math.round((progress.downloadedBytes / progress.totalBytes) * 100)) : progress?.percent ?? 0;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (prompt.trim()) void test(prompt);
  };

  return (
    <section className="w-full px-8 py-10 2xl:px-14">
      <p className="font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase">Looma One · IA y MCP</p>
      <h1 className="mt-2 font-serif text-4xl text-looma-text">IA en tu equipo</h1>
      <p className="mt-3 max-w-xl text-[13px] leading-relaxed text-looma-muted-strong">
        Un solo motor y un solo juego de modelos para toda la suite. Se descargan una vez, se verifican (sha256) y corren solo en tu equipo, sin enviar nada a internet.
      </p>

      {!status ? (
        <p className="mt-6 text-[13px] text-looma-muted">Leyendo tu equipo…</p>
      ) : !status.supported ? (
        <p role="status" className="mt-6 border border-looma-amber/40 px-4 py-3 text-[13px] text-looma-amber">
          La IA local todavía no está disponible para este sistema ({status.os}).
        </p>
      ) : (
        <>
          <dl className="mt-6 grid grid-cols-2 gap-px border border-looma-hairline bg-looma-hairline text-[12px] sm:grid-cols-4">
            {[
              ['Memoria', `${status.systemRamGb} GB (${status.availableRamGb} libres)`],
              ['Procesador', `${status.cpuCores} núcleos · usa ${status.safeThreads}`],
              ['Disco libre', status.freeDiskGb != null ? `${status.freeDiskGb} GB` : '—'],
              ['Motor', status.engineInstalled ? `llama.cpp ${status.engineVersion ?? ''}`.trim() : 'No instalado'],
            ].map(([k, v]) => (
              <div key={k} className="bg-looma-surface px-3 py-2">
                <dt className="font-mono text-[10px] tracking-wider text-looma-muted uppercase">{k}</dt>
                <dd className="mt-0.5 text-looma-text">{v}</dd>
              </div>
            ))}
          </dl>

          <div className="relative mt-5 overflow-hidden border border-looma-hairline bg-looma-surface">
            <Constellation />
            <div className="relative flex flex-wrap items-center justify-between gap-5 p-5">
              <div className="max-w-md">
                <p className="font-mono text-[10px] tracking-[0.16em] text-looma-muted uppercase">Un motor para toda la suite</p>
                <p className="mt-2 text-[13px] leading-relaxed text-looma-muted-strong">
                  Instala un modelo aquí y <span className="text-looma-text">todas las apps lo usan</span>, sin descargarlo otra vez. Si prefieres, cada app también puede tener sus propios modelos: Looma One no se lo impide.
                </p>
                <p className="mt-3 flex flex-wrap gap-2 font-mono text-[10px] tracking-wider uppercase">
                  <span className="border border-looma-emerald/50 px-2 py-0.5 text-looma-emerald">{online ? 'Con conexión' : 'Sin conexión'} · la IA local funciona igual</span>
                  <span className={running ? 'border border-looma-accent/50 px-2 py-0.5 text-looma-accent' : 'border border-looma-hairline-strong px-2 py-0.5 text-looma-muted'}>{running ? 'Motor encendido' : 'Motor en reposo'}</span>
                </p>
              </div>
              <ul className="flex items-center gap-4" aria-label="Apps conectadas">
                {SUITE_APP_IDS.map((id) => {
                  const seen = gateway?.apps.find((a) => a.appId === id);
                  const live = Boolean(running) && Boolean(seen);
                  return (
                    <li key={id} className="flex flex-col items-center gap-1.5" title={SUITE_APP_NAMES[id]}>
                      <span className="relative">
                        <img src={logoOf(id)} alt={SUITE_APP_NAMES[id]} className={installedApps[id]?.installed ? 'h-11 w-11' : 'h-11 w-11 opacity-40 grayscale'} />
                        <span aria-hidden="true" className={live ? 'absolute -right-0.5 -bottom-0.5 h-2.5 w-2.5 rounded-full bg-looma-emerald shadow-[0_0_8px_var(--looma-emerald)]' : 'absolute -right-0.5 -bottom-0.5 h-2.5 w-2.5 rounded-full bg-looma-hairline-strong'} />
                      </span>
                      <span className="font-mono text-[9px] tracking-wider text-looma-muted uppercase">{SUITE_APP_NAMES[id].replace('Looma ', '')}</span>
                    </li>
                  );
                })}
              </ul>
            </div>
          </div>

          {status.docsModelsAvailable > 0 && (
            <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border border-looma-hairline px-4 py-3">
              <p className="max-w-md text-[13px] text-looma-muted-strong">
                Looma Docs ya tiene {status.docsModelsAvailable} {status.docsModelsAvailable === 1 ? 'modelo descargado' : 'modelos descargados'}. Puedes reutilizarlos sin volver a bajarlos ni ocupar más disco.
              </p>
              <button type="button" className={secondary} disabled={busy} onClick={() => void adoptDocs()}>
                Reutilizar
              </button>
            </div>
          )}

        </>
      )}

      <div className="mt-2 grid items-start gap-x-10 xl:grid-cols-2">
        <div className="min-w-0">
          {status?.supported && (
            <>
          {running && (
            <div className="mt-5 border border-looma-accent/50 px-4 py-3">
              <p className="text-[13px] text-looma-text">
                Encendido: <strong>{running.name}</strong> <span className="font-mono text-[11px] text-looma-muted">{status.endpointUrl}</span>
              </p>
              <p className="mt-1 text-[12px] text-looma-muted-strong">Si cierras esta ventana, Looma One seguirá en segundo plano mientras el modelo esté activo.</p>
              <form onSubmit={submit} className="mt-3 flex gap-2" aria-label="Probar el motor">
                <input
                  value={prompt}
                  maxLength={500}
                  onChange={(e) => setPrompt(e.target.value)}
                  aria-label="Pregunta de prueba"
                  className="min-w-0 flex-1 border border-looma-hairline-strong bg-looma-surface px-3 py-1.5 text-[13px] text-looma-text focus:border-looma-accent"
                />
                <button type="submit" className={secondary} disabled={testing || !prompt.trim()}>
                  {testing ? 'Pensando…' : 'Probar'}
                </button>
              </form>
              {testReply && (
                <p role="status" className="mt-3 text-[13px] leading-relaxed text-looma-muted-strong">
                  {testReply}
                </p>
              )}
            </div>
          )}

          {progress && (
            <div role="status" className="mt-5 border border-looma-hairline px-4 py-3">
              <p className="text-[13px] text-looma-text">{progress.label}</p>
              <div className="mt-2 h-1 w-full bg-looma-hairline" aria-hidden="true">
                <div className="h-full bg-looma-accent transition-[width]" style={{ width: `${pct}%` }} />
              </div>
              <div className="mt-2 flex items-center justify-between font-mono text-[11px] text-looma-muted">
                <span>{progress.totalBytes > 0 ? `${formatBytes(progress.downloadedBytes)} de ${formatBytes(progress.totalBytes)}` : 'Un momento…'}</span>
                <button type="button" onClick={() => void cancel()} className="underline underline-offset-2 hover:text-looma-text">
                  Cancelar
                </button>
              </div>
            </div>
          )}

          {error && (
            <p role="alert" className="mt-5 text-[12px] leading-snug text-looma-rose">
              {error}
            </p>
          )}

          {gateway && (
            <div className="mt-6 border border-looma-hairline px-4 py-4">
              <h2 className="font-serif text-xl text-looma-text">Apps conectadas</h2>
              <p className="mt-1 text-[12px] leading-snug text-looma-muted-strong">
                Las apps de la suite piden IA a Looma One con su propio acceso (nunca conocen la clave del motor). El motor se enciende solo cuando una app lo pide y se apaga tras {gateway.idleMinutes} min sin uso.
              </p>
              <p className="mt-1 font-mono text-[11px] text-looma-muted">{gateway.endpointUrl}</p>
              <ul className="mt-3 divide-y divide-looma-hairline border border-looma-hairline">
                {gateway.apps.map((a) => (
                  <li key={a.appId} className="flex items-center justify-between gap-3 px-3 py-2">
                    <div className="flex items-center gap-3">
                      {isSuiteAppId(a.appId) && <img src={logoOf(a.appId)} alt="" className="h-8 w-8" />}
                      <div>
                        <p className="text-[13px] text-looma-text">{isSuiteAppId(a.appId) ? SUITE_APP_NAMES[a.appId] : a.appId}</p>
                        <p className="font-mono text-[11px] text-looma-muted">{lastSeenLabel(a.lastSeenMs)}</p>
                      </div>
                    </div>
                    <div className="flex flex-col items-end gap-2">
                      <label className="flex items-center gap-2 text-[12px] text-looma-muted-strong" title="Si lo activas, esta app podrá enviar lo que escribas a los proveedores en la nube que configuraste, con tus claves.">
                        <input type="checkbox" checked={a.cloudAllowed} onChange={(e) => void setAppCloud(a.appId, e.target.checked)} />
                        Permitir nube
                      </label>
                      <button type="button" className={secondary} onClick={() => void revokeApp(a.appId)} title="Genera un acceso nuevo: el anterior deja de funcionar">
                        Revocar acceso
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          )}

          <h2 className="mt-8 font-serif text-2xl text-looma-text">Modelos en tu equipo</h2>
          <p role="note" className="mt-2 max-w-2xl border-l-2 border-looma-accent/60 pl-3 text-[12px] leading-snug text-looma-muted-strong">
            Con un modelo encendido, <span className="text-looma-text">Looma One seguirá en segundo plano aunque cierres su ventana</span> (verás su icono en la bandeja del sistema y una notificación). Se mantiene mientras Docs, Sheets, Slides o PDF lo usen y, tras {gateway?.idleMinutes ?? 15} min sin uso, el modelo se apaga solo y Looma One se cierra. Sin modelo activo, cerrar la ventana cierra todo.
          </p>
          <ul className="mt-3 grid gap-3">
            {status.models.map((m) => (
              <ModelCard key={m.id} model={m} disabled={busy} onStart={() => void start(m.id)} onStop={() => void stop()} onDelete={() => void remove(m.id)} />
            ))}
          </ul>
            </>
          )}
        </div>
        <div className="min-w-0 [&>h2:first-child]:mt-8">
      <h2 className="mt-10 font-serif text-2xl text-looma-text">Proveedores en la nube (tus propias claves)</h2>
      <p className="mt-2 max-w-xl text-[12px] leading-snug text-looma-muted-strong">
        Opcional. Si prefieres un modelo en la nube, guarda aquí tu clave una sola vez. Las apps nunca la ven: piden el modelo a Looma One como <span className="font-mono">proveedor/modelo</span> y solo pueden hacerlo si activas «Permitir nube» para esa app. Lo que le pidan a un proveedor en la nube sale de tu equipo y necesita internet; sin conexión, usa el modelo local.
      </p>
      {providersError && (
        <p role="alert" className="mt-3 text-[12px] leading-snug text-looma-rose">
          {providersError}
        </p>
      )}
      <ul className="mt-4 grid gap-3">
        {providers.map((p) => (
          <ProviderCard key={p.id} p={p} />
        ))}
      </ul>
      {providersLoaded && providers.length === 0 && <p className="mt-3 text-[13px] text-looma-muted">Disponible en la aplicación de escritorio.</p>}

          <McpSection />
        </div>
      </div>
    </section>
  );
}
