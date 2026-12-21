import { beforeEach, describe, expect, it, vi } from 'vitest';
import fixture from './fixtures/apps.json';
import { parseCatalog } from '@/services/catalog/catalogParser';
import { pickInstaller } from '@/services/catalog/installers';

const mocks = vi.hoisted(() => ({ startInstall: vi.fn(), rollbackTo: vi.fn(), cancelInstall: vi.fn(), cachedVersions: vi.fn() }));
vi.mock('@/services/install/installService', async (orig) => ({ ...(await orig<typeof import('@/services/install/installService')>()), ...mocks }));
vi.mock('@/services/platform/tauri', () => ({ isTauri: () => false, getAppInfo: vi.fn() }));

import { InstallError, parseProgress } from '@/services/install/installService';
import { useInstallStore } from '@/store/useInstallStore';
import { useSuiteStore } from '@/store/useSuiteStore';

const catalog = parseCatalog(fixture)!;
const nothing = { 'looma-docs': { installed: false, version: null }, 'looma-sheets': { installed: false, version: null }, 'looma-slides': { installed: false, version: null }, 'looma-pdf': { installed: false, version: null } };

describe('parseProgress', () => {
  it('acepta eventos válidos', () => {
    expect(parseProgress({ appId: 'looma-docs', phase: 'downloading', received: 10, total: 100, message: null })).toEqual({ appId: 'looma-docs', phase: 'downloading', received: 10, total: 100, message: null });
  });
  it('rechaza apps o fases desconocidas y sanea números', () => {
    for (const bad of [null, 3, {}, { appId: 'x', phase: 'done' }, { appId: 'looma-docs', phase: 'hack' }]) expect(parseProgress(bad)).toBeNull();
    expect(parseProgress({ appId: 'looma-docs', phase: 'done', received: -5, total: 'x' })).toMatchObject({ received: 0, total: 0 });
  });
});

describe('Linux solo instala AppImage automáticamente', () => {
  it('sin AppImage no hay instalador aunque exista .deb', () => {
    expect(pickInstaller({ 'linux-x64-deb': catalog.apps[0].platforms['linux-x64-deb'] }, 'linux')).toBeNull();
  });
});

describe('useInstallStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useInstallStore.setState({ tasks: useInstallStore.getInitialState().tasks });
    useSuiteStore.setState({ catalog, info: { version: '0.1.0', os: 'windows', arch: 'x86_64' }, installed: nothing, refreshInstalled: vi.fn(async () => {}) });
    mocks.cachedVersions.mockResolvedValue([]);
  });

  it('instala con el archivo preferido del catálogo y termina «done»', async () => {
    mocks.startInstall.mockResolvedValue('0.1.0');
    await useInstallStore.getState().install('looma-docs');
    expect(mocks.startInstall).toHaveBeenCalledWith('looma-docs', 'win-x64-exe');
    expect(useInstallStore.getState().tasks['looma-docs']).toMatchObject({ status: 'done', message: null });
  });

  it('relee lo instalado al terminar y avisa si la versión no es la esperada', async () => {
    const refreshInstalled = vi.fn(async () => useSuiteStore.setState({ installed: { ...nothing, 'looma-docs': { installed: true, version: '0.0.9' } } }));
    useSuiteStore.setState({ refreshInstalled });
    mocks.startInstall.mockResolvedValue('0.1.0');
    await useInstallStore.getState().install('looma-docs');
    expect(refreshInstalled).toHaveBeenCalled();
    expect(useInstallStore.getState().tasks['looma-docs'].message).toContain('0.0.9');
  });

  it('un fallo deja el error y ofrece volver a una versión anterior guardada', async () => {
    useSuiteStore.setState({ installed: { ...nothing, 'looma-docs': { installed: true, version: '0.0.9' } } });
    mocks.startInstall.mockRejectedValue(new InstallError('El instalador terminó con el código 5'));
    mocks.cachedVersions.mockResolvedValue(['0.1.0', '0.0.9', '0.0.8']);
    await useInstallStore.getState().install('looma-docs');
    expect(useInstallStore.getState().tasks['looma-docs']).toMatchObject({ status: 'error', message: expect.stringContaining('código 5'), rollbackVersions: ['0.0.8'] });
  });

  it('cancelar no es un error', async () => {
    mocks.startInstall.mockRejectedValue(new InstallError('Instalación cancelada', true));
    await useInstallStore.getState().install('looma-docs');
    expect(useInstallStore.getState().tasks['looma-docs'].status).toBe('cancelled');
  });

  it('sin instalador para el sistema no intenta nada', async () => {
    useSuiteStore.setState({ info: { version: '0.1.0', os: 'freebsd', arch: 'x86_64' } });
    await useInstallStore.getState().install('looma-docs');
    expect(mocks.startInstall).not.toHaveBeenCalled();
    expect(useInstallStore.getState().tasks['looma-docs'].status).toBe('error');
  });

  it('el progreso solo cuenta mientras la tarea corre', async () => {
    useInstallStore.getState().onProgress({ appId: 'looma-docs', phase: 'downloading', received: 5, total: 10, message: null });
    expect(useInstallStore.getState().tasks['looma-docs'].received).toBe(0);
    let release!: () => void;
    mocks.startInstall.mockReturnValue(new Promise((r) => (release = () => r('0.1.0'))));
    const p = useInstallStore.getState().install('looma-docs');
    useInstallStore.getState().onProgress({ appId: 'looma-docs', phase: 'downloading', received: 5, total: 10, message: null });
    expect(useInstallStore.getState().tasks['looma-docs']).toMatchObject({ status: 'running', received: 5 });
    expect(useInstallStore.getState().anyRunning()).toBe(true);
    release();
    await p;
    expect(useInstallStore.getState().anyRunning()).toBe(false);
  });

  it('restaurar una versión llama a Rust y relee lo instalado', async () => {
    mocks.rollbackTo.mockResolvedValue('0.0.9');
    await useInstallStore.getState().rollback('looma-docs', '0.0.9');
    expect(mocks.rollbackTo).toHaveBeenCalledWith('looma-docs', '0.0.9');
    expect(useInstallStore.getState().tasks['looma-docs'].status).toBe('done');
  });
});
