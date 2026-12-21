import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MAX_ATTEMPTS, fileNote, isStuck, nextRunnable, parseQueue, parseRecent, type QueueItem } from '@/services/files/filesService';

const item = (id: number, appId: QueueItem['appId'], attempts = 0): QueueItem => ({ id, appId, createdMs: 0, attempts, lastError: null });

describe('parseRecent / parseQueue', () => {
  it('descartan lo mal formado y apps desconocidas', () => {
    const r = parseRecent([{ appId: 'looma-docs', path: 'C:\\a.docx', title: 'A', updatedMs: 5, exists: true, sizeBytes: 10 }, { appId: 'evil', path: 'x', title: 'y' }, null, 'x', { appId: 'looma-pdf', title: 't' }]);
    expect(r).toHaveLength(1);
    expect(r[0]).toMatchObject({ appId: 'looma-docs', updatedMs: 5, sizeBytes: 10 });
    expect(parseRecent('no')).toEqual([]);
    expect(parseQueue([{ id: 1, appId: 'looma-docs' }, { id: 'x', appId: 'looma-docs' }, { id: 2, appId: 'otra' }])).toHaveLength(1);
  });
});

describe('orden de la cola', () => {
  it('toma el primero que no esté detenido y respeta el orden', () => {
    expect(nextRunnable([item(1, 'looma-docs', MAX_ATTEMPTS), item(2, 'looma-sheets'), item(3, 'looma-pdf')])?.id).toBe(2);
    expect(nextRunnable([item(1, 'looma-docs', MAX_ATTEMPTS)])).toBeNull();
    expect(nextRunnable([])).toBeNull();
    expect(isStuck(item(1, 'looma-docs', MAX_ATTEMPTS))).toBe(true);
  });
  it('describe el estado del archivo', () => {
    expect(fileNote({ exists: false, sizeBytes: null }, String)).toBe('No está en su ubicación');
    expect(fileNote({ exists: true, sizeBytes: 5 }, (n) => `${n} B`)).toBe('5 B');
  });
});

const svc = vi.hoisted(() => ({ listQueue: vi.fn(), addToQueue: vi.fn(), removeFromQueue: vi.fn(), failInQueue: vi.fn(), retryInQueue: vi.fn() }));
vi.mock('@/services/files/filesService', async (orig) => ({ ...(await orig<typeof import('@/services/files/filesService')>()), ...svc }));

const inst = vi.hoisted(() => ({ calls: [] as string[], outcome: {} as Record<string, { status: string; message?: string }>, running: false }));
vi.mock('@/store/useInstallStore', () => ({
  useInstallStore: {
    getState: () => ({
      anyRunning: () => inst.running,
      install: async (id: string) => {
        inst.calls.push(id);
      },
      tasks: new Proxy({}, { get: (_t, id: string) => ({ message: null, ...(inst.outcome[id] ?? { status: 'done' }) }) }),
    }),
  },
}));
import { useQueueStore } from '@/store/useQueueStore';

describe('useQueueStore.process', () => {
  let stored: QueueItem[];
  beforeEach(() => {
    vi.clearAllMocks();
    inst.calls = [];
    inst.outcome = {};
    inst.running = false;
    stored = [item(1, 'looma-docs'), item(2, 'looma-sheets'), item(3, 'looma-pdf')];
    svc.removeFromQueue.mockImplementation(async (id: number) => (stored = stored.filter((i) => i.id !== id)));
    svc.failInQueue.mockImplementation(async (id: number, e: string) => (stored = stored.map((i) => (i.id === id ? { ...i, attempts: i.attempts + 1, lastError: e } : i))));
    useQueueStore.setState({ items: stored, online: true, processing: false, error: null });
  });

  it('instala en orden y vacía la cola', async () => {
    await useQueueStore.getState().process();
    expect(inst.calls).toEqual(['looma-docs', 'looma-sheets', 'looma-pdf']);
    expect(useQueueStore.getState().items).toEqual([]);
  });

  it('si uno falla se detiene, anota el motivo y conserva el resto', async () => {
    inst.outcome['looma-sheets'] = { status: 'error', message: 'sin red' };
    await useQueueStore.getState().process();
    expect(inst.calls).toEqual(['looma-docs', 'looma-sheets']);
    const items = useQueueStore.getState().items;
    expect(items.map((i) => i.appId)).toEqual(['looma-sheets', 'looma-pdf']);
    expect(items[0]).toMatchObject({ attempts: 1, lastError: 'sin red' });
  });

  it('sin conexión o con otra instalación en curso no hace nada', async () => {
    useQueueStore.setState({ online: false });
    await useQueueStore.getState().process();
    useQueueStore.setState({ online: true });
    inst.running = true;
    await useQueueStore.getState().process();
    expect(inst.calls).toEqual([]);
    expect(useQueueStore.getState().items).toHaveLength(3);
  });

  it('al volver la conexión se atiende sola', async () => {
    useQueueStore.setState({ online: false });
    useQueueStore.getState().setOnline(true);
    await vi.waitFor(() => expect(inst.calls.length).toBe(3));
  });

  it('una instalación cancelada sale de la cola sin marcar fallo', async () => {
    inst.outcome['looma-docs'] = { status: 'cancelled' };
    await useQueueStore.getState().process();
    expect(svc.failInQueue).not.toHaveBeenCalled();
    expect(inst.calls).toHaveLength(3);
  });
});
