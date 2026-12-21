import { create } from 'zustand';
import { SUITE_APP_IDS, type SuiteAppId } from '@/config/app';
import { CatalogError, loadCatalog, loadInstalled } from '@/services/catalog/catalogService';
import { getAppInfo, type AppInfo } from '@/services/platform/tauri';
import type { Catalog, InstalledInfo } from '@/types/catalog';

interface SuiteStore {
  status: 'idle' | 'loading' | 'ready' | 'error';
  catalog: Catalog | null;
  /** «cache»: se muestra la copia guardada (sin conexión). */
  source: 'network' | 'cache' | null;
  fetchedAt: number | null;
  networkError: string | null;
  error: string | null;
  installed: Record<SuiteAppId, InstalledInfo>;
  info: AppInfo | null;
  refresh: () => Promise<void>;
  /** Solo vuelve a leer lo instalado (local y barato): lo usa la ventana al recuperar el foco y tras instalar. */
  refreshInstalled: () => Promise<void>;
}

const NOTHING = Object.fromEntries(SUITE_APP_IDS.map((id) => [id, { installed: false, version: null }])) as Record<SuiteAppId, InstalledInfo>;

let inFlight: Promise<void> | null = null;

export const useSuiteStore = create<SuiteStore>((set, get) => ({
  status: 'idle',
  catalog: null,
  source: null,
  fetchedAt: null,
  networkError: null,
  error: null,
  installed: NOTHING,
  info: null,

  refreshInstalled: async () => {
    const [installed, info] = await Promise.allSettled([loadInstalled(), getAppInfo()]);
    set({ installed: installed.status === 'fulfilled' ? installed.value : get().installed, info: info.status === 'fulfilled' ? info.value ?? get().info : get().info });
  },

  refresh: () => {
    // Una sola actualización a la vez: varios clics seguidos reutilizan la que está en curso.
    if (inFlight) return inFlight;
    set({ status: get().catalog ? 'ready' : 'loading', error: null });
    inFlight = (async () => {
      const [cat, installed, info] = await Promise.allSettled([loadCatalog(), loadInstalled(), getAppInfo()]);
      set({
        installed: installed.status === 'fulfilled' ? installed.value : NOTHING,
        info: info.status === 'fulfilled' ? info.value : null,
      });
      if (cat.status === 'fulfilled') {
        const { catalog, source, fetchedAt, networkError } = cat.value;
        set({ status: 'ready', catalog, source, fetchedAt, networkError, error: null });
      } else {
        const message = cat.reason instanceof CatalogError ? cat.reason.message : 'No se pudo obtener el catálogo';
        // Si ya había un catálogo, se conserva y solo se avisa del fallo.
        set(get().catalog ? { status: 'ready', networkError: message } : { status: 'error', error: message });
      }
    })().finally(() => {
      inFlight = null;
    });
    return inFlight;
  },
}));
