import { create } from 'zustand';
import { SUITE_APP_IDS, type SuiteAppId } from '@/config/app';
import { pickInstaller } from '@/services/catalog/installers';
import { isNewer } from '@/services/catalog/versioning';
import { cachedVersions, cancelInstall, InstallError, launchApp, rollbackTo, startInstall, type InstallProgress } from '@/services/install/installService';
import { useShellStore } from './useShellStore';
import { useSuiteStore } from './useSuiteStore';

export interface Task {
  status: 'idle' | 'running' | 'done' | 'error' | 'cancelled';
  kind: 'install' | 'rollback';
  phase: InstallProgress['phase'] | null;
  received: number;
  total: number;
  message: string | null;
  /** Versiones anteriores guardadas a las que se puede volver. */
  rollbackVersions: string[];
}

const idle = (): Task => ({ status: 'idle', kind: 'install', phase: null, received: 0, total: 0, message: null, rollbackVersions: [] });

interface InstallStore {
  tasks: Record<SuiteAppId, Task>;
  /** Último error al abrir cada app (null si no hubo). */
  launchErrors: Record<SuiteAppId, string | null>;
  launch: (appId: SuiteAppId) => Promise<void>;
  install: (appId: SuiteAppId) => Promise<void>;
  rollback: (appId: SuiteAppId, version: string) => Promise<void>;
  cancel: (appId: SuiteAppId) => Promise<void>;
  onProgress: (p: InstallProgress) => void;
  anyRunning: () => boolean;
}

const initial = () => Object.fromEntries(SUITE_APP_IDS.map((id) => [id, idle()])) as Record<SuiteAppId, Task>;

export const useInstallStore = create<InstallStore>((set, get) => {
  const patch = (id: SuiteAppId, p: Partial<Task>) => set((s) => ({ tasks: { ...s.tasks, [id]: { ...s.tasks[id], ...p } } }));

  /** Tras cualquier operación se vuelve a LEER lo instalado: la app o su propio actualizador pueden haber cambiado cosas. */
  async function finish(id: SuiteAppId, expected: string | null, error: InstallError | null) {
    await useSuiteStore.getState().refreshInstalled();
    const versions = await cachedVersions(id);
    const installedVersion = useSuiteStore.getState().installed[id].version;
    const rollbackVersions = versions.filter((v) => (installedVersion ? isNewer(installedVersion, v) : v !== expected));
    if (error) {
      patch(id, error.cancelled ? { status: 'cancelled', message: null, rollbackVersions } : { status: 'error', message: error.message, rollbackVersions });
      return;
    }
    // Si la operación venía de una petición looma:// de esa misma app, ya está atendida.
    const req = useShellStore.getState().request;
    if (req?.action === 'install' && req.appId === id) useShellStore.getState().dismissRequest();
    const mismatch = expected && installedVersion && installedVersion !== expected;
    patch(id, {
      status: 'done',
      message: mismatch ? `Se instaló, pero el sistema informa la versión ${installedVersion} y se esperaba ${expected}. Reinicia la app e inténtalo de nuevo si no se actualiza.` : null,
      rollbackVersions,
    });
  }

  return {
    tasks: initial(),
    launchErrors: Object.fromEntries(SUITE_APP_IDS.map((id) => [id, null])) as Record<SuiteAppId, string | null>,

    launch: async (appId) => {
      set((s) => ({ launchErrors: { ...s.launchErrors, [appId]: null } }));
      try {
        await launchApp(appId);
      } catch (e) {
        set((s) => ({ launchErrors: { ...s.launchErrors, [appId]: e instanceof InstallError ? e.message : 'No se pudo abrir la app' } }));
      }
    },

    anyRunning: () => Object.values(get().tasks).some((t) => t.status === 'running'),

    onProgress: (p) => {
      if (get().tasks[p.appId].status !== 'running') return;
      patch(p.appId, { phase: p.phase, received: p.received, total: p.total || get().tasks[p.appId].total });
    },

    install: async (appId) => {
      const { catalog, info } = useSuiteStore.getState();
      const app = catalog?.apps.find((a) => a.id === appId);
      const installer = app && info ? pickInstaller(app.platforms, info.os) : null;
      if (!app || !installer) return patch(appId, { ...idle(), status: 'error', message: 'No hay un instalador disponible para tu sistema' });
      if (get().tasks[appId].status === 'running') return;
      patch(appId, { ...idle(), status: 'running', kind: 'install', phase: 'downloading', total: installer.sizeBytes });
      try {
        const version = await startInstall(appId, installer.slot);
        await finish(appId, version, null);
      } catch (e) {
        await finish(appId, app.version, e instanceof InstallError ? e : new InstallError('No se pudo completar la instalación'));
      }
    },

    rollback: async (appId, version) => {
      if (get().tasks[appId].status === 'running') return;
      patch(appId, { ...idle(), status: 'running', kind: 'rollback', phase: 'installing' });
      try {
        await rollbackTo(appId, version);
        await finish(appId, version, null);
      } catch (e) {
        await finish(appId, version, e instanceof InstallError ? e : new InstallError('No se pudo restaurar la versión'));
      }
    },

    cancel: async (appId) => {
      await cancelInstall(appId);
    },
  };
});
