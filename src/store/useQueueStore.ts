import { create } from 'zustand';
import type { SuiteAppId } from '@/config/app';
import * as svc from '@/services/files/filesService';
import type { QueueItem } from '@/services/files/filesService';
import { useInstallStore } from './useInstallStore';

interface QueueStore {
  items: QueueItem[];
  online: boolean;
  /** Se está atendiendo la cola (una a la vez, en orden). */
  processing: boolean;
  error: string | null;
  refresh: () => Promise<void>;
  enqueue: (appId: SuiteAppId) => Promise<void>;
  remove: (id: number) => Promise<void>;
  retry: (id: number) => Promise<void>;
  setOnline: (online: boolean) => void;
  /** Atiende la cola si hay conexión y no hay otra instalación en curso. */
  process: () => Promise<void>;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);
const initialOnline = () => (typeof navigator === 'undefined' ? true : navigator.onLine);

export const useQueueStore = create<QueueStore>((set, get) => ({
  items: [],
  online: initialOnline(),
  processing: false,
  error: null,

  refresh: async () => {
    try {
      set({ items: await svc.listQueue() });
    } catch {
      set({ items: [] });
    }
  },

  enqueue: async (appId) => {
    set({ error: null });
    try {
      set({ items: await svc.addToQueue(appId) });
    } catch (e) {
      set({ error: msg(e, 'No se pudo poner en cola') });
    }
  },

  remove: async (id) => {
    try {
      set({ items: await svc.removeFromQueue(id) });
    } catch (e) {
      set({ error: msg(e, 'No se pudo quitar de la cola') });
    }
  },

  retry: async (id) => {
    try {
      set({ items: await svc.retryInQueue(id) });
    } catch (e) {
      set({ error: msg(e, 'No se pudo reintentar') });
      return;
    }
    void get().process();
  },

  setOnline: (online) => {
    set({ online });
    if (online) void get().process();
  },

  process: async () => {
    if (get().processing || !get().online) return;
    set({ processing: true, error: null });
    try {
      // En orden: si uno falla se detiene (los siguientes pueden depender de la misma causa, p. ej. la red).
      for (;;) {
        const install = useInstallStore.getState();
        if (!get().online || install.anyRunning()) break;
        const item = svc.nextRunnable(get().items);
        if (!item) break;
        await install.install(item.appId);
        const task = useInstallStore.getState().tasks[item.appId];
        if (task.status === 'done') {
          set({ items: await svc.removeFromQueue(item.id) });
        } else if (task.status === 'cancelled') {
          set({ items: await svc.removeFromQueue(item.id) });
        } else {
          set({ items: await svc.failInQueue(item.id, task.message ?? 'No se pudo completar la instalación') });
          break;
        }
      }
    } catch (e) {
      set({ error: msg(e, 'No se pudo atender la cola') });
    } finally {
      set({ processing: false });
    }
  },
}));
