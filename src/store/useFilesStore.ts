import { create } from 'zustand';
import * as svc from '@/services/files/filesService';
import type { RecentFile } from '@/services/files/filesService';

interface FilesStore {
  recent: RecentFile[];
  loaded: boolean;
  error: string | null;
  refresh: () => Promise<void>;
  open: (f: RecentFile) => Promise<void>;
  reveal: (f: RecentFile) => Promise<void>;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);

export const useFilesStore = create<FilesStore>((set) => ({
  recent: [],
  loaded: false,
  error: null,
  refresh: async () => {
    try {
      set({ recent: await svc.listRecent(), loaded: true });
    } catch {
      set({ recent: [], loaded: true });
    }
  },
  open: async (f) => {
    set({ error: null });
    try {
      await svc.openRecent(f);
    } catch (e) {
      set({ error: msg(e, 'No se pudo abrir el documento') });
    }
  },
  reveal: async (f) => {
    set({ error: null });
    try {
      await svc.revealRecent(f);
    } catch (e) {
      set({ error: msg(e, 'No se pudo mostrar el archivo') });
    }
  },
}));
