import { beforeEach, describe, expect, it, vi } from 'vitest';
import { authStatus, validMcpUrl, type McpServer } from '@/services/ai/mcpService';

const srv = (o: Partial<McpServer> = {}): McpServer => ({ id: 'git', name: 'Git', url: 'https://x.com/mcp', headerName: 'Authorization', enabled: true, hasAuth: false, authHint: null, apps: [], ...o });

describe('validMcpUrl', () => {
  it('https en cualquier sitio, http solo en este equipo', () => {
    for (const ok of ['https://mcp.example.com/mcp', 'http://127.0.0.1:8080/mcp', 'http://localhost:3000/']) expect(validMcpUrl(ok)).toBe(true);
    for (const bad of ['', 'http://example.com/mcp', 'http://127.0.0.1.evil.com/', 'https://u:p@x.com/mcp', 'https://x.com/mcp?key=1', 'https://x.com/mcp#a', 'file:///C:/x', 'javascript:alert(1)', 'nada']) expect(validMcpUrl(bad)).toBe(false);
  });
});

describe('authStatus', () => {
  it('no revela más que los últimos 4', () => {
    expect(authStatus(srv())).toBe('Sin autenticación');
    expect(authStatus(srv({ hasAuth: true, authHint: '5555' }))).toBe('Cabecera Authorization guardada (termina en 5555)');
  });
});

const svc = vi.hoisted(() => ({ listMcp: vi.fn(), addMcp: vi.fn(), updateMcp: vi.fn(), setMcpSecret: vi.fn(), clearMcpSecret: vi.fn(), removeMcp: vi.fn(), setMcpApp: vi.fn(), testMcp: vi.fn() }));
vi.mock('@/services/ai/mcpService', async (orig) => ({ ...(await orig<typeof import('@/services/ai/mcpService')>()), ...svc }));
import { useMcpStore } from '@/store/useMcpStore';

describe('useMcpStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useMcpStore.setState({ servers: [], loaded: false, busyId: null, error: null, tests: {} });
  });

  it('añade un servidor sin conservar el secreto en el estado', async () => {
    svc.addMcp.mockResolvedValue([srv({ hasAuth: true, authHint: '5555' })]);
    expect(await useMcpStore.getState().add({ name: 'Git', url: 'https://x.com/mcp', secret: 'Bearer secreto-5555' })).toBe(true);
    expect(JSON.stringify(useMcpStore.getState())).not.toContain('secreto');
    expect(useMcpStore.getState().servers).toHaveLength(1);
  });

  it('un error se muestra y no cambia la lista', async () => {
    useMcpStore.setState({ servers: [srv()] });
    svc.updateMcp.mockRejectedValue(new Error('La URL no es válida'));
    expect(await useMcpStore.getState().update('git', { url: 'http://evil.com' })).toBe(false);
    expect(useMcpStore.getState()).toMatchObject({ error: 'La URL no es válida', busyId: null });
    expect(useMcpStore.getState().servers).toHaveLength(1);
  });

  it('autorizar una app actualiza los permisos', async () => {
    svc.setMcpApp.mockResolvedValue([srv({ apps: ['looma-docs'] })]);
    await useMcpStore.getState().setApp('git', 'looma-docs', true);
    expect(useMcpStore.getState().servers[0].apps).toEqual(['looma-docs']);
  });

  it('la prueba guarda el resultado, y eliminar lo borra', async () => {
    svc.testMcp.mockResolvedValueOnce('demo 1.0');
    await useMcpStore.getState().test('git');
    expect(useMcpStore.getState().tests.git).toEqual({ ok: true, text: 'Conectado: demo 1.0' });
    svc.testMcp.mockRejectedValueOnce(new Error('El servidor rechazó la autenticación.'));
    await useMcpStore.getState().test('git');
    expect(useMcpStore.getState().tests.git.ok).toBe(false);
    svc.removeMcp.mockResolvedValue([]);
    await useMcpStore.getState().remove('git');
    expect(useMcpStore.getState().tests).toEqual({});
  });

  it('fuera de escritorio la lista queda vacía sin romper', async () => {
    svc.listMcp.mockRejectedValue(new Error('solo escritorio'));
    await useMcpStore.getState().refresh();
    expect(useMcpStore.getState()).toMatchObject({ servers: [], loaded: true });
  });
});
