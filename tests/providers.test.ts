import { beforeEach, describe, expect, it, vi } from 'vitest';
import { keyStatus, looksLikeKey, providerReady, type ProviderInfo } from '@/services/ai/providersService';

const prov = (o: Partial<ProviderInfo> = {}): ProviderInfo => ({
  id: 'openai', name: 'OpenAI', model: 'gpt-4o-mini', baseUrl: 'https://api.openai.com/v1', editableBase: false, enabled: true, hasKey: false, keyHint: null, ...o,
});

describe('looksLikeKey', () => {
  it('acepta claves plausibles y rechaza lo demás (misma regla que Rust)', () => {
    expect(looksLikeKey('  sk-abcdefgh1234  ')).toBe(true);
    for (const bad of ['', 'corta', 'con espacio dentro 123', 'tab\tkey12345', 'a'.repeat(513)]) expect(looksLikeKey(bad)).toBe(false);
  });
});

describe('estado de un proveedor', () => {
  it('describe la clave sin revelar más que los últimos 4', () => {
    expect(keyStatus(prov())).toBe('Sin clave');
    expect(keyStatus(prov({ hasKey: true, keyHint: '1234' }))).toBe('Clave guardada (termina en 1234)');
    expect(keyStatus(prov({ hasKey: true }))).toBe('Clave guardada');
  });
  it('solo está listo con clave, activado y modelo', () => {
    expect(providerReady(prov({ hasKey: true }))).toBe(true);
    expect(providerReady(prov())).toBe(false);
    expect(providerReady(prov({ hasKey: true, enabled: false }))).toBe(false);
    expect(providerReady(prov({ hasKey: true, model: '  ' }))).toBe(false);
  });
});

const svc = vi.hoisted(() => ({ listProviders: vi.fn(), saveProviderKey: vi.fn(), removeProviderKey: vi.fn(), updateProvider: vi.fn(), testProvider: vi.fn(), setAppCloud: vi.fn() }));
vi.mock('@/services/ai/providersService', async (orig) => ({ ...(await orig<typeof import('@/services/ai/providersService')>()), ...svc }));

import { useLocalAiStore } from '@/store/useLocalAiStore';
import { useProvidersStore } from '@/store/useProvidersStore';

describe('useProvidersStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useProvidersStore.setState({ providers: [], loaded: false, busyId: null, error: null, tests: {} });
  });

  it('guarda una clave y actualiza la lista (sin conservar la clave en el estado)', async () => {
    svc.saveProviderKey.mockResolvedValue([prov({ hasKey: true, keyHint: '1234' })]);
    expect(await useProvidersStore.getState().saveKey('openai', 'sk-secreta-abcdefgh1234')).toBe(true);
    const s = useProvidersStore.getState();
    expect(s.providers[0]).toMatchObject({ hasKey: true, keyHint: '1234' });
    expect(JSON.stringify(s)).not.toContain('sk-secreta');
    expect(s.busyId).toBeNull();
  });

  it('un error de Rust se muestra y no cambia la lista', async () => {
    useProvidersStore.setState({ providers: [prov()] });
    svc.saveProviderKey.mockRejectedValue(new Error('La clave no parece válida'));
    expect(await useProvidersStore.getState().saveKey('openai', 'x')).toBe(false);
    expect(useProvidersStore.getState()).toMatchObject({ error: 'La clave no parece válida', busyId: null });
    expect(useProvidersStore.getState().providers).toHaveLength(1);
  });

  it('quitar la clave borra también el resultado de la última prueba', async () => {
    useProvidersStore.setState({ tests: { openai: { ok: true, text: 'ok' }, grok: { ok: true, text: 'ok' } } });
    svc.removeProviderKey.mockResolvedValue([prov()]);
    await useProvidersStore.getState().removeKey('openai');
    expect(Object.keys(useProvidersStore.getState().tests)).toEqual(['grok']);
  });

  it('la prueba guarda el resultado por proveedor, bueno o malo', async () => {
    svc.testProvider.mockResolvedValueOnce('gpt respondió');
    await useProvidersStore.getState().test('openai');
    svc.testProvider.mockRejectedValueOnce(new Error('El proveedor rechazó la clave.'));
    await useProvidersStore.getState().test('grok');
    expect(useProvidersStore.getState().tests).toEqual({ openai: { ok: true, text: 'gpt respondió' }, grok: { ok: false, text: 'El proveedor rechazó la clave.' } });
  });

  it('sin la app de escritorio la lista queda vacía sin romper', async () => {
    svc.listProviders.mockRejectedValue(new Error('solo escritorio'));
    await useProvidersStore.getState().refresh();
    expect(useProvidersStore.getState()).toMatchObject({ providers: [], loaded: true });
  });

  it('el permiso de nube de una app actualiza el gateway', async () => {
    const gw = { port: 1, endpointUrl: 'x', idleMinutes: 15, apps: [{ appId: 'looma-docs', lastSeenMs: null, cloudAllowed: true }] };
    svc.setAppCloud.mockResolvedValue(gw);
    await useProvidersStore.getState().setAppCloud('looma-docs', true);
    expect(useLocalAiStore.getState().gateway).toEqual(gw);
    svc.setAppCloud.mockRejectedValue(new Error('App desconocida'));
    await useProvidersStore.getState().setAppCloud('x', true);
    expect(useProvidersStore.getState().error).toBe('App desconocida');
  });
});
