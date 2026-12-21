import { create } from 'zustand';
import { pickInstaller } from '@/services/catalog/installers';
import * as svc from '@/services/settings/settingsService';
import type { DeepLinkStatus, Diagnostics, SelfUpdateProgress } from '@/services/settings/settingsService';
import { useSuiteStore } from './useSuiteStore';

interface SettingsStore {
  diag: Diagnostics | null;
  deepLink: DeepLinkStatus | null;
  error: string | null;
  notice: string | null;
  busy: boolean;
  update: { status: 'idle' | 'running' | 'done' | 'error'; progress: SelfUpdateProgress | null; message: string | null };
  refresh: () => Promise<void>;
  setDeepLink: (register: boolean) => Promise<void>;
  openFolder: (which: 'suite' | 'logs') => Promise<void>;
  clearCache: () => Promise<void>;
  startSelfUpdate: () => Promise<void>;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);

export const useSettingsStore = create<SettingsStore>((set, get) => ({
  diag: null,
  deepLink: null,
  error: null,
  notice: null,
  busy: false,
  update: { status: 'idle', progress: null, message: null },

  refresh: async () => {
    const [d, l] = await Promise.allSettled([svc.getDiagnostics(), svc.getDeepLinkStatus()]);
    set({ diag: d.status === 'fulfilled' ? d.value : null, deepLink: l.status === 'fulfilled' ? l.value : null });
  },

  setDeepLink: async (register) => {
    set({ busy: true, error: null, notice: null });
    try {
      set({ deepLink: await svc.setDeepLinkRegistered(register), busy: false });
      void get().refresh();
    } catch (e) {
      set({ busy: false, error: msg(e, 'No se pudo cambiar el registro de looma://') });
    }
  },

  openFolder: async (which) => {
    set({ error: null });
    try {
      await svc.openFolder(which);
    } catch (e) {
      set({ error: msg(e, 'No se pudo abrir la carpeta') });
    }
  },

  clearCache: async () => {
    set({ busy: true, error: null, notice: null });
    try {
      const freed = await svc.clearInstallerCache();
      set({ busy: false, notice: freed > 0 ? 'Caché de instaladores vaciada.' : 'La caché ya estaba vacía.' });
      void get().refresh();
    } catch (e) {
      set({ busy: false, error: msg(e, 'No se pudo vaciar la caché') });
    }
  },

  startSelfUpdate: async () => {
    if (get().update.status === 'running') return;
    const { catalog, info } = useSuiteStore.getState();
    const installer = catalog?.launcher && info ? pickInstaller(catalog.launcher.platforms, info.os) : null;
    if (!installer) return set({ update: { status: 'error', progress: null, message: 'No hay un instalador de Looma One disponible para tu sistema.' } });
    set({ update: { status: 'running', progress: null, message: null } });
    const stop = await svc.subscribeSelfProgress((progress) => set((s) => ({ update: { ...s.update, progress } })));
    try {
      await svc.selfUpdate(installer.slot);
      set({ update: { status: 'done', progress: null, message: 'Listo. Looma One se cerrará para terminar la actualización; ábrelo de nuevo en unos segundos.' } });
    } catch (e) {
      set({ update: { status: 'error', progress: null, message: msg(e, 'No se pudo actualizar Looma One') } });
    } finally {
      stop();
    }
  },
}));
