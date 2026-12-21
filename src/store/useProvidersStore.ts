import { create } from 'zustand';
import { useLocalAiStore } from '@/store/useLocalAiStore';
import * as svc from '@/services/ai/providersService';
import type { ProviderInfo, ProviderPatch } from '@/services/ai/providersService';

interface ProvidersStore {
  providers: ProviderInfo[];
  loaded: boolean;
  /** Proveedor con una operación en curso (guardar/probar). */
  busyId: string | null;
  error: string | null;
  /** Resultado de la última prueba, por proveedor. */
  tests: Record<string, { ok: boolean; text: string }>;
  refresh: () => Promise<void>;
  saveKey: (id: string, key: string) => Promise<boolean>;
  removeKey: (id: string) => Promise<void>;
  update: (id: string, patch: ProviderPatch) => Promise<boolean>;
  test: (id: string) => Promise<void>;
  setAppCloud: (appId: string, allowed: boolean) => Promise<void>;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);

export const useProvidersStore = create<ProvidersStore>((set) => {
  /** Ejecuta una operación sobre un proveedor y deja el resultado (o el error) en el estado. */
  async function run(id: string, op: () => Promise<ProviderInfo[]>): Promise<boolean> {
    set({ busyId: id, error: null });
    try {
      set({ providers: await op(), busyId: null });
      return true;
    } catch (e) {
      set({ busyId: null, error: msg(e, 'No se pudo completar la operación') });
      return false;
    }
  }

  return {
    providers: [],
    loaded: false,
    busyId: null,
    error: null,
    tests: {},

    refresh: async () => {
      try {
        set({ providers: await svc.listProviders(), loaded: true });
      } catch {
        set({ providers: [], loaded: true });
      }
    },

    saveKey: (id, key) => run(id, () => svc.saveProviderKey(id, key)),
    removeKey: async (id) => {
      await run(id, () => svc.removeProviderKey(id));
      set((s) => {
        const { [id]: _gone, ...rest } = s.tests;
        return { tests: rest };
      });
    },
    update: (id, patch) => run(id, () => svc.updateProvider(id, patch)),

    test: async (id) => {
      set({ busyId: id, error: null });
      try {
        const text = await svc.testProvider(id);
        set((s) => ({ busyId: null, tests: { ...s.tests, [id]: { ok: true, text } } }));
      } catch (e) {
        set((s) => ({ busyId: null, tests: { ...s.tests, [id]: { ok: false, text: msg(e, 'No se pudo probar') } } }));
      }
    },

    setAppCloud: async (appId, allowed) => {
      set({ error: null });
      try {
        useLocalAiStore.setState({ gateway: await svc.setAppCloud(appId, allowed) });
      } catch (e) {
        set({ error: msg(e, 'No se pudo cambiar el permiso') });
      }
    },
  };
});
