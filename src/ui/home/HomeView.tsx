import { APP_VERSION, SUITE_APP_IDS } from '@/config/app';
import { deriveAppState } from '@/services/catalog/appState';
import { isNewer } from '@/services/catalog/versioning';
import { formatAge } from '@/services/format';
import { openWeb } from '@/services/install/installService';
import { useShellStore } from '@/store/useShellStore';
import { useSuiteStore } from '@/store/useSuiteStore';
import { AppCard } from './AppCard';

const label = 'font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase';

export function HomeView() {
  const { status, catalog, source, fetchedAt, networkError, error, installed, info, refresh } = useSuiteStore();
  const os = info?.os ?? 'windows';
  const loading = status === 'loading' || status === 'idle';

  const apps = catalog ? SUITE_APP_IDS.map((id) => catalog.apps.find((a) => a.id === id)).filter((a) => a !== undefined) : [];
  const states = apps.map((a) => deriveAppState(a, installed[a.id], os));
  const installedCount = states.filter((s) => s.kind === 'up-to-date' || s.kind === 'update-available').length;
  const updates = states.filter((s) => s.kind === 'update-available').length;
  const selfUpdate = catalog?.launcher && catalog.launcher.status === 'available' && isNewer(catalog.launcher.version, APP_VERSION) ? catalog.launcher.version : null;

  return (
    <section className="w-full px-8 py-10 2xl:px-14">
      <div className="flex items-end justify-between gap-6">
        <div>
          <p className={label}>Looma One · Inicio</p>
          <h1 className="mt-2 font-serif text-4xl text-looma-text">Tu suite</h1>
        </div>
        <button
          type="button"
          onClick={() => void refresh()}
          disabled={status === 'loading'}
          className="border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50"
        >
          {status === 'loading' ? 'Buscando…' : 'Buscar novedades'}
        </button>
      </div>

      {selfUpdate && (
        <p role="status" className="mt-6 border border-[var(--looma-hairline-star)] bg-[var(--looma-star-soft)] px-4 py-2.5 text-[13px]">
          Hay una versión nueva de Looma One: <strong>{selfUpdate}</strong> (tienes {APP_VERSION}).{' '}
          <button type="button" onClick={() => useShellStore.getState().go('settings')} className="underline underline-offset-2 hover:text-looma-text">
            Actualizar desde Ajustes
          </button>{' '}
          <button type="button" onClick={() => void openWeb('desktop')} className="underline underline-offset-2 hover:text-looma-text">
            o abrir la página de descarga
          </button>
        </p>
      )}

      {source === 'cache' && fetchedAt && (
        <p role="status" className="mt-6 border border-looma-amber/40 px-4 py-2.5 text-[13px] text-looma-amber">
          Sin conexión con getlooma.one: se muestra el catálogo guardado {formatAge(fetchedAt)}.
        </p>
      )}

      {status === 'error' && (
        <div role="alert" className="mt-8 border border-looma-rose/50 p-5">
          <p className="text-[14px] text-looma-text">No se pudo cargar el catálogo de la suite.</p>
          <p className="mt-1 text-[13px] text-looma-muted-strong">{error} Revisa tu conexión e inténtalo de nuevo; la primera vez se necesita internet para descargarlo.</p>
        </div>
      )}

      {loading && !catalog && <p className="mt-8 text-[13px] text-looma-muted">Cargando el catálogo…</p>}

      {catalog && (
        <>
          <dl className="mt-8 grid grid-cols-3 border border-looma-hairline bg-looma-surface">
            {[
              ['En la suite', String(apps.length)],
              ['Instaladas', String(installedCount)],
              ['Actualizaciones', String(updates)],
            ].map(([k, v]) => (
              <div key={k} className="border-r border-looma-hairline px-6 py-5 last:border-r-0">
                <dt className={`${label} leading-snug`}>{k}</dt>
                <dd className="mt-1.5 font-serif text-4xl text-looma-text">{v}</dd>
              </div>
            ))}
          </dl>

          <div className="mt-6 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
            {apps.map((app) => (
              <AppCard key={app.id} app={app} installed={installed[app.id]} os={os} />
            ))}
          </div>

          <p className="mt-6 font-mono text-[11px] text-looma-muted">
            {source === 'network' && fetchedAt ? `Catálogo actualizado ${formatAge(fetchedAt)}` : ''}
            {networkError && source !== 'cache' ? ` · ${networkError}` : ''}
          </p>
        </>
      )}
    </section>
  );
}
