import { beforeEach, describe, expect, it, vi } from 'vitest';
import fixture from './fixtures/apps.json';
import { parseCatalog } from '@/services/catalog/catalogParser';

const mocks = vi.hoisted(() => ({ loadCatalog: vi.fn(), loadInstalled: vi.fn(), getAppInfo: vi.fn() }));
vi.mock('@/services/catalog/catalogService', () => ({
  CatalogError: class CatalogError extends Error {},
  loadCatalog: mocks.loadCatalog,
  loadInstalled: mocks.loadInstalled,
}));
vi.mock('@/services/platform/tauri', () => ({ getAppInfo: mocks.getAppInfo, isTauri: () => false }));

import { useSuiteStore } from '@/store/useSuiteStore';

const catalog = parseCatalog(fixture)!;
const none = { 'looma-docs': { installed: false, version: null }, 'looma-sheets': { installed: false, version: null }, 'looma-slides': { installed: false, version: null }, 'looma-pdf': { installed: false, version: null } };

beforeEach(() => {
  vi.clearAllMocks();
  useSuiteStore.setState({ status: 'idle', catalog: null, source: null, fetchedAt: null, networkError: null, error: null });
  mocks.loadInstalled.mockResolvedValue(none);
  mocks.getAppInfo.mockResolvedValue({ version: '0.1.0', os: 'windows', arch: 'x86_64' });
});

describe('useSuiteStore.refresh', () => {
  it('carga catálogo, instaladas e información del sistema', async () => {
    mocks.loadCatalog.mockResolvedValue({ catalog, source: 'network', fetchedAt: 5, networkError: null });
    await useSuiteStore.getState().refresh();
    const s = useSuiteStore.getState();
    expect([s.status, s.source, s.info?.os]).toEqual(['ready', 'network', 'windows']);
    expect(s.catalog?.apps).toHaveLength(4);
  });

  it('sin catálogo y sin caché queda en error', async () => {
    mocks.loadCatalog.mockRejectedValue(new Error('x'));
    await useSuiteStore.getState().refresh();
    expect(useSuiteStore.getState()).toMatchObject({ status: 'error', error: 'No se pudo obtener el catálogo', catalog: null });
  });

  it('si ya había catálogo, un fallo posterior lo conserva', async () => {
    mocks.loadCatalog.mockResolvedValueOnce({ catalog, source: 'network', fetchedAt: 5, networkError: null });
    await useSuiteStore.getState().refresh();
    mocks.loadCatalog.mockRejectedValueOnce(new Error('x'));
    await useSuiteStore.getState().refresh();
    const s = useSuiteStore.getState();
    expect(s.status).toBe('ready');
    expect(s.catalog).not.toBeNull();
    expect(s.networkError).toBeTruthy();
  });

  it('varias llamadas a la vez comparten una sola descarga', async () => {
    mocks.loadCatalog.mockResolvedValue({ catalog, source: 'cache', fetchedAt: 5, networkError: 'Sin conexión' });
    await Promise.all([useSuiteStore.getState().refresh(), useSuiteStore.getState().refresh(), useSuiteStore.getState().refresh()]);
    expect(mocks.loadCatalog).toHaveBeenCalledTimes(1);
    expect(useSuiteStore.getState().source).toBe('cache');
  });
});
