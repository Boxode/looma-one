import { beforeEach, describe, expect, it, vi } from 'vitest';
import fixture from './fixtures/apps.json';
import { parseCatalog } from '@/services/catalog/catalogParser';
import { deriveAppState } from '@/services/catalog/appState';
import { describeRequest } from '@/services/deeplink/requestStatus';
import type { CatalogApp } from '@/types/catalog';

const mocks = vi.hoisted(() => ({ startInstall: vi.fn(), launchApp: vi.fn(), cachedVersions: vi.fn() }));
vi.mock('@/services/install/installService', async (orig) => ({ ...(await orig<typeof import('@/services/install/installService')>()), ...mocks }));
vi.mock('@/services/platform/tauri', () => ({ isTauri: () => false, getAppInfo: vi.fn() }));

import { InstallError } from '@/services/install/installService';
import { useInstallStore } from '@/store/useInstallStore';
import { useShellStore } from '@/store/useShellStore';
import { useSuiteStore } from '@/store/useSuiteStore';

const catalog = parseCatalog(fixture)!;
const docs = catalog.apps.find((a) => a.id === 'looma-docs')!;
const sheets = catalog.apps.find((a) => a.id === 'looma-sheets')!;
const req = { action: 'install', appId: 'looma-docs' } as const;
const state = (app: CatalogApp, inst: { installed: boolean; version: string | null }) => deriveAppState(app, inst, 'windows');

describe('describeRequest según lo que hay en el equipo', () => {
  it('open no genera aviso', () => expect(describeRequest({ action: 'open' }, docs, undefined)).toBeNull());
  it('sin catálogo todavía', () => expect(describeRequest(req, undefined, undefined)?.text).toContain('Cargando'));
  it('sin instalar: pide instalar', () => {
    const v = describeRequest(req, docs, state(docs, { installed: false, version: null }))!;
    expect(v.text).toContain('instalar Looma Docs 0.1.0');
    expect(v.canOpen).toBe(false);
  });
  it('desactualizada: muestra de qué versión a cuál y permite abrir', () => {
    const v = describeRequest(req, docs, state(docs, { installed: true, version: '0.0.9' }))!;
    expect(v.text).toMatch(/actualizar Looma Docs a 0\.1\.0 \(tienes 0\.0\.9\)/);
    expect(v.canOpen).toBe(true);
  });
  it('al día: no pide nada', () => {
    const v = describeRequest(req, docs, state(docs, { installed: true, version: '0.1.0' }))!;
    expect(v.text).toContain('ya está al día');
    expect(v.canOpen).toBe(true);
  });
  it('próximamente', () => {
    const v = describeRequest({ action: 'install', appId: 'looma-sheets' }, sheets, state(sheets, { installed: false, version: null }))!;
    expect(v.text).toContain('todavía no está disponible');
  });
});

describe('petición looma:// y operaciones', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useShellStore.setState({ request: null, section: 'home' });
    useInstallStore.setState({ tasks: useInstallStore.getInitialState().tasks, launchErrors: useInstallStore.getInitialState().launchErrors });
    useSuiteStore.setState({ catalog, info: { version: '0.1.0', os: 'windows', arch: 'x86_64' }, refreshInstalled: vi.fn(async () => {}) });
    mocks.cachedVersions.mockResolvedValue([]);
  });

  it('instalar la app pedida da por atendida la petición', async () => {
    useShellStore.getState().receive(req);
    mocks.startInstall.mockResolvedValue('0.1.0');
    await useInstallStore.getState().install('looma-docs');
    expect(useShellStore.getState().request).toBeNull();
  });

  it('instalar OTRA app no descarta la petición pendiente', async () => {
    useShellStore.getState().receive(req);
    mocks.startInstall.mockResolvedValue('0.1.0');
    useSuiteStore.setState({ catalog: { ...catalog, apps: catalog.apps.map((a) => (a.id === 'looma-pdf' ? { ...a, status: 'available' as const, platforms: docs.platforms } : a)) } });
    await useInstallStore.getState().install('looma-pdf');
    expect(useShellStore.getState().request).toEqual(req);
  });

  it('un fallo no descarta la petición', async () => {
    useShellStore.getState().receive(req);
    mocks.startInstall.mockRejectedValue(new InstallError('x'));
    await useInstallStore.getState().install('looma-docs');
    expect(useShellStore.getState().request).toEqual(req);
  });

  it('abrir una app registra el error si no se encuentra', async () => {
    mocks.launchApp.mockRejectedValue(new InstallError('No se encontró Looma Docs en este equipo'));
    await useInstallStore.getState().launch('looma-docs');
    expect(useInstallStore.getState().launchErrors['looma-docs']).toContain('No se encontró');
    mocks.launchApp.mockResolvedValue(undefined);
    await useInstallStore.getState().launch('looma-docs');
    expect(useInstallStore.getState().launchErrors['looma-docs']).toBeNull();
  });
});
