import { create } from 'zustand';
import * as svc from '@/services/ai/mcpService';
import type { McpServer, NewMcpServer } from '@/services/ai/mcpService';

interface McpStore {
  servers: McpServer[];
  loaded: boolean;
  busyId: string | null;
  error: string | null;
  tests: Record<string, { ok: boolean; text: string }>;
  refresh: () => Promise<void>;
  add: (s: NewMcpServer) => Promise<boolean>;
  update: (id: string, patch: { name?: string; url?: string; headerName?: string; enabled?: boolean }) => Promise<boolean>;
  setSecret: (id: string, value: string) => Promise<boolean>;
  clearSecret: (id: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  setApp: (id: string, appId: string, allowed: boolean) => Promise<void>;
  test: (id: string) => Promise<void>;
}

const msg = (e: unknown, fb: string) => (e instanceof Error && e.message ? e.message : fb);

export const useMcpStore = create<McpStore>((set) => {
  async function run(id: string, op: () => Promise<McpServer[]>): Promise<boolean> {
    set({ busyId: id, error: null });
    try {
      set({ servers: await op(), busyId: null });
      return true;
    } catch (e) {
      set({ busyId: null, error: msg(e, 'No se pudo completar la operación') });
      return false;
    }
  }
  return {
    servers: [],
    loaded: false,
    busyId: null,
    error: null,
    tests: {},
    refresh: async () => {
      try {
        set({ servers: await svc.listMcp(), loaded: true });
      } catch {
        set({ servers: [], loaded: true });
      }
    },
    add: (s) => run('new', () => svc.addMcp(s)),
    update: (id, patch) => run(id, () => svc.updateMcp(id, patch)),
    setSecret: (id, value) => run(id, () => svc.setMcpSecret(id, value)),
    clearSecret: async (id) => {
      await run(id, () => svc.clearMcpSecret(id));
    },
    remove: async (id) => {
      await run(id, () => svc.removeMcp(id));
      set((s) => {
        const { [id]: _gone, ...rest } = s.tests;
        return { tests: rest };
      });
    },
    setApp: async (id, appId, allowed) => {
      await run(id, () => svc.setMcpApp(id, appId, allowed));
    },
    test: async (id) => {
      set({ busyId: id, error: null });
      try {
        const text = await svc.testMcp(id);
        set((s) => ({ busyId: null, tests: { ...s.tests, [id]: { ok: true, text: `Conectado: ${text}` } } }));
      } catch (e) {
        set((s) => ({ busyId: null, tests: { ...s.tests, [id]: { ok: false, text: msg(e, 'No se pudo probar') } } }));
      }
    },
  };
});
