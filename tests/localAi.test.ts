import { beforeEach, describe, expect, it, vi } from 'vitest';
import { lastSeenLabel, modelAction, modelWarnings, parseLocalProgress, type LocalAiStatus, type LocalModel } from '@/services/ai/localAiService';

const model = (o: Partial<LocalModel> = {}): LocalModel => ({
  id: 'm', name: 'M', description: '', tier: 'ligero', sizeMb: 500, minRamGb: 4, paramsB: 1, quality: 3,
  installed: false, active: false, recommended: false, fit: 'good', speed: 'normal', needsGb: 2, estTokensPerS: 8,
  lowRamNow: false, diskOk: true, role: '', ...o,
});

describe('parseLocalProgress', () => {
  it('acepta eventos bien formados y limita valores', () => {
    expect(parseLocalProgress({ stage: 'model', label: 'x', downloadedBytes: 5, totalBytes: 10, percent: 500 })).toEqual({ stage: 'model', label: 'x', downloadedBytes: 5, totalBytes: 10, percent: 100 });
  });
  it('descarta lo que no encaja', () => {
    for (const bad of [null, undefined, 5, 'x', {}, { stage: 'otra' }, { stage: 1 }]) expect(parseLocalProgress(bad)).toBeNull();
    expect(parseLocalProgress({ stage: 'engine', downloadedBytes: -3, totalBytes: NaN })).toMatchObject({ downloadedBytes: 0, totalBytes: 0 });
  });
});

describe('modelAction y avisos', () => {
  it('elige el botón según el estado', () => {
    expect(modelAction(model())).toBe('install');
    expect(modelAction(model({ installed: true }))).toBe('start');
    expect(modelAction(model({ installed: true, active: true }))).toBe('stop');
  });
  it('avisa de lo pesado, de la poca memoria y del disco, sin duplicar', () => {
    expect(modelWarnings(model())).toEqual([]);
    expect(modelWarnings(model({ fit: 'heavy', lowRamNow: true }))).toHaveLength(1);
    expect(modelWarnings(model({ lowRamNow: true }))[0]).toContain('memoria');
    expect(modelWarnings(model({ diskOk: false }))[0]).toContain('disco');
    expect(modelWarnings(model({ diskOk: false, installed: true }))).toEqual([]);
  });
});

const svc = vi.hoisted(() => ({ getGateway: vi.fn(), revokeApp: vi.fn(), adoptDocsModels: vi.fn(), getLocalStatus: vi.fn(), installAndStart: vi.fn(), stopEngine: vi.fn(), cancelInstall: vi.fn(), deleteModel: vi.fn(), testEngine: vi.fn() }));
describe('lastSeenLabel', () => {
  const now = 1_000_000_000;
  it('describe el último uso en lenguaje natural', () => {
    expect(lastSeenLabel(null, now)).toContain('Sin uso');
    expect(lastSeenLabel(now - 5_000, now)).toContain('segundos');
    expect(lastSeenLabel(now - 5 * 60_000, now)).toContain('5 min');
    expect(lastSeenLabel(now - 2 * 3_600_000, now)).toContain('2 h');
    expect(lastSeenLabel(now + 9_000, now)).toContain('segundos');
  });
});

vi.mock('@/services/ai/localAiService', async (orig) => ({ ...(await orig<typeof import('@/services/ai/localAiService')>()), ...svc }));

import { LocalAiCancelled } from '@/services/ai/localAiService';
import { useLocalAiStore } from '@/store/useLocalAiStore';

const status = (o: Partial<LocalAiStatus> = {}) => ({ models: [model()], supported: true, busy: false, ...o }) as LocalAiStatus;

describe('useLocalAiStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLocalAiStore.setState({ status: null, progress: null, workingOn: null, error: null, testReply: null, testing: false });
  });

  it('enciende un modelo y limpia el progreso', async () => {
    svc.installAndStart.mockResolvedValue(status({ runningModelId: 'm' }));
    useLocalAiStore.getState().setProgress({ stage: 'model', label: 'x', downloadedBytes: 1, totalBytes: 2, percent: 50 });
    await useLocalAiStore.getState().start('m');
    expect(useLocalAiStore.getState()).toMatchObject({ workingOn: null, progress: null, error: null, status: { runningModelId: 'm' } });
  });

  it('un fallo muestra el mensaje y vuelve a leer el estado real', async () => {
    svc.installAndStart.mockRejectedValue(new Error('No hay espacio'));
    svc.getLocalStatus.mockResolvedValue(status());
    await useLocalAiStore.getState().start('m');
    expect(useLocalAiStore.getState()).toMatchObject({ error: 'No hay espacio', workingOn: null });
    expect(svc.getLocalStatus).toHaveBeenCalled();
  });

  it('cancelar no es un error', async () => {
    svc.installAndStart.mockRejectedValue(new LocalAiCancelled('x'));
    svc.getLocalStatus.mockResolvedValue(status());
    await useLocalAiStore.getState().start('m');
    expect(useLocalAiStore.getState().error).toBeNull();
  });

  it('no lanza dos instalaciones a la vez', async () => {
    useLocalAiStore.setState({ workingOn: 'otro' });
    await useLocalAiStore.getState().start('m');
    expect(svc.installAndStart).not.toHaveBeenCalled();
  });

  it('la prueba muestra la respuesta o el error', async () => {
    svc.testEngine.mockResolvedValueOnce('Hola');
    await useLocalAiStore.getState().test('hi');
    expect(useLocalAiStore.getState()).toMatchObject({ testReply: 'Hola', testing: false });
    svc.testEngine.mockRejectedValueOnce(new Error('El motor no está encendido.'));
    await useLocalAiStore.getState().test('hi');
    expect(useLocalAiStore.getState()).toMatchObject({ testReply: null, error: 'El motor no está encendido.' });
  });

  it('revocar un acceso actualiza la lista; un fallo muestra el error', async () => {
    const gw = { port: 11430, endpointUrl: 'http://127.0.0.1:11430/v1', idleMinutes: 15, apps: [{ appId: 'looma-docs', lastSeenMs: null }] };
    svc.revokeApp.mockResolvedValueOnce(gw);
    await useLocalAiStore.getState().revokeApp('looma-docs');
    expect(useLocalAiStore.getState().gateway).toEqual(gw);
    svc.revokeApp.mockRejectedValueOnce(new Error('No se pudo guardar el token'));
    await useLocalAiStore.getState().revokeApp('looma-docs');
    expect(useLocalAiStore.getState().error).toBe('No se pudo guardar el token');
  });

  it('sin gateway (navegador) no rompe', async () => {
    svc.getGateway.mockRejectedValue(new Error('x'));
    await useLocalAiStore.getState().refreshGateway();
    expect(useLocalAiStore.getState().gateway).toBeNull();
  });

  it('reutilizar los modelos de Docs actualiza el estado', async () => {
    svc.adoptDocsModels.mockResolvedValue(status({ docsModelsAvailable: 0 }));
    await useLocalAiStore.getState().adoptDocs();
    expect(useLocalAiStore.getState().status?.docsModelsAvailable).toBe(0);
  });
});
