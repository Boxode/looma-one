import { SUITE_APP_IDS, type SuiteAppId } from '@/config/app';
import { deriveAppState } from '@/services/catalog/appState';
import { useInstallStore } from '@/store/useInstallStore';
import { useShellStore } from '@/store/useShellStore';
import { useQueueStore } from '@/store/useQueueStore';
import { useSuiteStore } from '@/store/useSuiteStore';
import { SuiteAppCard } from './SuiteAppCard';
import { AppActions } from './AppActions';

export function AppsView() {
  const { catalog, installed, info, status } = useSuiteStore();
  const { tasks, install, cancel, rollback, launch, launchErrors } = useInstallStore();
  const { items: queue, online, enqueue } = useQueueStore();
  const request = useShellStore((s) => s.request);
  const os = info?.os ?? 'windows';
  const apps = catalog ? SUITE_APP_IDS.map((id) => catalog.apps.find((a) => a.id === id)).filter((a) => a !== undefined) : [];
  const running = Object.values(tasks).some((t) => t.status === 'running');

  return (
    <section className="w-full px-8 py-10 2xl:px-14">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <p className="font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase">Looma One · Aplicaciones</p>
          <h1 className="mt-2 font-serif text-5xl leading-none text-looma-text">Tu suite</h1>
          <p className="mt-3 max-w-xl text-[13px] leading-relaxed text-looma-muted-strong">
            Lo instalado brilla; lo demás espera en gris. Cada descarga se verifica con su huella sha256 antes de ejecutarse.
          </p>
        </div>
        <p className="font-mono text-[11px] tracking-wider text-looma-muted uppercase">
          {SUITE_APP_IDS.filter((id) => installed[id]?.installed).length} de {SUITE_APP_IDS.length} instaladas
        </p>
      </div>

      {!catalog && <p className="mt-8 text-[13px] text-looma-muted">{status === 'error' ? 'No hay catálogo disponible. Vuelve a Inicio y pulsa «Buscar novedades».' : 'Cargando el catálogo…'}</p>}

      <div className="mt-8 grid grid-cols-[repeat(auto-fit,minmax(250px,1fr))] gap-4">
        {apps.map((app) => {
          const state = deriveAppState(app, installed[app.id], os);
          return (
            <SuiteAppCard
              key={app.id}
              appId={app.id as SuiteAppId}
              task={tasks[app.id as SuiteAppId]}
              app={app}
              installed={installed[app.id]}
              os={os}
              highlight={request?.action === 'install' && request.appId === app.id}
              footer={
                <AppActions
                  app={app}
                  state={state}
                  task={tasks[app.id]}
                  busyElsewhere={running && tasks[app.id].status !== 'running'}
                  onInstall={() => void install(app.id)}
                  offline={!online}
                  queued={queue.some((q) => q.appId === app.id)}
                  onQueue={() => void enqueue(app.id)}
                  onCancel={() => void cancel(app.id)}
                  onRollback={(v) => void rollback(app.id, v)}
                  isInstalled={installed[app.id].installed}
                  launchError={launchErrors[app.id]}
                  onOpen={() => void launch(app.id)}
                />
              }
            />
          );
        })}
      </div>
    </section>
  );
}
