import { create } from 'zustand';
import * as svc from '@/services/ai/localAiService';
import { LocalAiCancelled, type LocalAiProgress, type LocalAiStatus } from '@/services/ai/localAiService';

interface LocalAiStore {
  gateway: svc.GatewayInfo | null;
  refreshGateway: () => Promise<void>;
  revokeApp: (appId: string) => Promise<void>;
  adoptDocs: () => Promise<void>;
  status: LocalAiStatus | null;
  progress: LocalAiProgress | null;
  /** Modelo sobre el que se está actuando (instalar/encender). */
  workingOn: string | null;
  error: string | null;
  testReply: string | null;
  testing: boolean;
  refresh: () => Promise<void>;
  start: (modelId: string) => Promise<void>;
  stop: () => Promise<void>;
  cancel: () => Promise<void>;
  remove: (modelId: string) => Promise<void>;
  test: (prompt: string) => Promise<void>;
  setProgress: (p: LocalAiProgress | null) => void;
  clearError: () => void;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);

export const useLocalAiStore = create<LocalAiStore>((set, get) => ({
  gateway: null,
  refreshGateway: async () => {
    try {
      set({ gateway: await svc.getGateway() });
    } catch {
      set({ gateway: null });
    }
  },
  revokeApp: async (appId) => {
    set({ error: null });
    try {
      set({ gateway: await svc.revokeApp(appId) });
    } catch (e) {
      set({ error: msg(e, 'No se pudo revocar el acceso') });
    }
  },
  adoptDocs: async () => {
    set({ error: null });
    try {
      set({ status: await svc.adoptDocsModels() });
    } catch (e) {
      set({ error: msg(e, 'No se pudieron reutilizar los modelos') });
    }
  },
  status: null,
  progress: null,
  workingOn: null,
  error: null,
  testReply: null,
  testing: false,
  clearError: () => set({ error: null }),
  setProgress: (progress) => set({ progress }),

  refresh: async () => {
    try {
      set({ status: await svc.getLocalStatus() });
    } catch (e) {
      set({ error: msg(e, 'No se pudo leer el estado de la IA local') });
    }
  },

  start: async (modelId) => {
    if (get().workingOn) return;
    set({ workingOn: modelId, error: null, testReply: null });
    try {
      set({ status: await svc.installAndStart(modelId) });
    } catch (e) {
      if (!(e instanceof LocalAiCancelled)) set({ error: msg(e, 'No se pudo encender la IA local') });
      await get().refresh();
    } finally {
      set({ workingOn: null, progress: null });
    }
  },

  stop: async () => {
    try {
      set({ status: await svc.stopEngine(), testReply: null });
    } catch (e) {
      set({ error: msg(e, 'No se pudo apagar') });
    }
  },

  cancel: async () => {
    await svc.cancelInstall();
  },

  remove: async (modelId) => {
    set({ error: null });
    try {
      set({ status: await svc.deleteModel(modelId) });
    } catch (e) {
      set({ error: msg(e, 'No se pudo eliminar') });
    }
  },

  test: async (prompt) => {
    set({ testing: true, error: null, testReply: null });
    try {
      set({ testReply: await svc.testEngine(prompt) });
    } catch (e) {
      set({ error: msg(e, 'El motor no respondió') });
    } finally {
      set({ testing: false });
    }
  },
}));
