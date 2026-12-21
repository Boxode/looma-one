import { beforeEach, describe, expect, it, vi } from 'vitest';
import { deepLinkLabel, parseSelfProgress } from '@/services/settings/settingsService';

describe('parseSelfProgress', () => {
  it('solo acepta el progreso de Looma One con una fase conocida', () => {
    expect(parseSelfProgress({ appId: 'looma-one', phase: 'downloading', received: 5, total: 10 })).toEqual({ phase: 'downloading', received: 5, total: 10 });
    expect(parseSelfProgress({ appId: 'looma-docs', phase: 'downloading' })).toBeNull();
    expect(parseSelfProgress({ appId: 'looma-one', phase: 'raro' })).toBeNull();
    expect(parseSelfProgress({ appId: 'looma-one', phase: 'done', received: -1, total: 'x' })).toEqual({ phase: 'done', received: 0, total: 0 });
    expect(parseSelfProgress(null)).toBeNull();
  });
  it('describe el estado de looma://', () => {
    expect(deepLinkLabel('registered')).toMatch(/Registrado/);
    expect(deepLinkLabel('not-registered')).toMatch(/No registrado/);
    expect(deepLinkLabel('lo-que-sea')).toMatch(/No se pudo comprobar/);
  });
});

const svc = vi.hoisted(() => ({ getDiagnostics: vi.fn(), getDeepLinkStatus: vi.fn(), setDeepLinkRegistered: vi.fn(), openFolder: vi.fn(), clearInstallerCache: vi.fn(), selfUpdate: vi.fn(), subscribeSelfProgress: vi.fn() }));
vi.mock('@/services/settings/settingsService', async (orig) => ({ ...(await orig<typeof import('@/services/settings/settingsService')>()), ...svc }));
import { useSettingsStore } from '@/store/useSettingsStore';
import { useSuiteStore } from '@/store/useSuiteStore';

const file = (slot: string) => ({ slot, fileName: 'Looma-One-Setup-0.2.0.exe', installerType: '.exe', sizeBytes: 1, sha256: 'a'.repeat(64), path: 'x', requirements: '' });

describe('useSettingsStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    svc.subscribeSelfProgress.mockResolvedValue(() => {});
    useSettingsStore.setState({ diag: null, deepLink: null, error: null, notice: null, busy: false, update: { status: 'idle', progress: null, message: null } });
    useSuiteStore.setState({ catalog: { schemaVersion: 1, cdnBaseUrl: '', updatedAt: null, apps: [], launcher: { version: '0.2.0', status: 'available', repo: null, platforms: { 'win-x64-exe': file('win-x64-exe') } } } as never, info: { version: '0.1.0', os: 'windows', arch: 'x86_64' } as never });
  });

  it('actualiza Looma One con el instalador elegido del catálogo', async () => {
    svc.selfUpdate.mockResolvedValue('0.2.0');
    await useSettingsStore.getState().startSelfUpdate();
    expect(svc.selfUpdate).toHaveBeenCalledWith('win-x64-exe');
    expect(useSettingsStore.getState().update.status).toBe('done');
  });

  it('muestra el error y permite reintentar', async () => {
    svc.selfUpdate.mockRejectedValue(new Error('El catálogo aún no tiene un hash verificable para este instalador'));
    await useSettingsStore.getState().startSelfUpdate();
    expect(useSettingsStore.getState().update).toMatchObject({ status: 'error', message: expect.stringContaining('hash verificable') });
  });

  it('sin instalador para este sistema no llama a Rust', async () => {
    useSuiteStore.setState({ info: { version: '0.1.0', os: 'linux', arch: 'x86_64' } as never });
    await useSettingsStore.getState().startSelfUpdate();
    expect(svc.selfUpdate).not.toHaveBeenCalled();
    expect(useSettingsStore.getState().update.status).toBe('error');
  });

  it('registrar looma:// actualiza el estado y los errores se muestran', async () => {
    svc.setDeepLinkRegistered.mockResolvedValueOnce({ state: 'registered', canChange: true });
    svc.getDiagnostics.mockResolvedValue(null);
    svc.getDeepLinkStatus.mockResolvedValue({ state: 'registered', canChange: true });
    await useSettingsStore.getState().setDeepLink(true);
    expect(useSettingsStore.getState().deepLink?.state).toBe('registered');
    svc.setDeepLinkRegistered.mockRejectedValueOnce(new Error('sin permiso'));
    await useSettingsStore.getState().setDeepLink(false);
    expect(useSettingsStore.getState().error).toBe('sin permiso');
  });

  it('vaciar la caché avisa del resultado', async () => {
    svc.clearInstallerCache.mockResolvedValue(1000);
    svc.getDiagnostics.mockResolvedValue(null);
    svc.getDeepLinkStatus.mockResolvedValue(null);
    await useSettingsStore.getState().clearCache();
    expect(useSettingsStore.getState().notice).toMatch(/vaciada/);
  });
});
