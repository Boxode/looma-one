import { invoke } from '@tauri-apps/api/core';
import { isTauri } from '@/services/platform/tauri';

/** Servidor MCP compartido. El secreto NUNCA llega a la interfaz: solo «hay autenticación» y sus últimos 4. */
export interface McpServer {
  id: string;
  name: string;
  url: string;
  headerName: string;
  enabled: boolean;
  hasAuth: boolean;
  authHint: string | null;
  apps: string[];
}

export interface NewMcpServer {
  name: string;
  url: string;
  headerName?: string;
  secret?: string;
}

const needDesktop = () => {
  if (!isTauri()) throw new Error('Los servidores MCP solo se gestionan en la aplicación de escritorio');
};
const fail = (e: unknown, fb: string): never => {
  throw new Error(typeof e === 'string' && e ? e : fb);
};

export async function listMcp(): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_list');
}
export async function addMcp(s: NewMcpServer): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_add', { name: s.name, url: s.url, headerName: s.headerName?.trim() || null, secret: s.secret?.trim() || null }).catch((e) => fail(e, 'No se pudo añadir el servidor'));
}
export async function updateMcp(id: string, patch: { name?: string; url?: string; headerName?: string; enabled?: boolean }): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_update', { id, name: patch.name ?? null, url: patch.url ?? null, headerName: patch.headerName ?? null, enabled: patch.enabled ?? null }).catch((e) => fail(e, 'No se pudo guardar el cambio'));
}
export async function setMcpSecret(id: string, value: string): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_set_secret', { id, value }).catch((e) => fail(e, 'No se pudo guardar el valor'));
}
export async function clearMcpSecret(id: string): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_clear_secret', { id }).catch((e) => fail(e, 'No se pudo quitar el valor'));
}
export async function removeMcp(id: string): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_remove', { id }).catch((e) => fail(e, 'No se pudo eliminar el servidor'));
}
export async function setMcpApp(id: string, appId: string, allowed: boolean): Promise<McpServer[]> {
  needDesktop();
  return invoke<McpServer[]>('mcp_set_app', { id, appId, allowed }).catch((e) => fail(e, 'No se pudo cambiar el permiso'));
}
export async function testMcp(id: string): Promise<string> {
  needDesktop();
  return invoke<string>('mcp_test', { id }).catch((e) => fail(e, 'No se pudo probar el servidor'));
}

/** Misma regla que Rust: https en cualquier sitio, o http solo hacia este equipo; sin usuario, «?» ni «#». */
export function validMcpUrl(raw: string): boolean {
  try {
    const u = new URL(raw.trim());
    const loop = ['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname);
    const schemeOk = u.protocol === 'https:' || (u.protocol === 'http:' && loop);
    return schemeOk && !u.username && !u.password && !u.search && !u.hash && raw.trim().length <= 300;
  } catch {
    return false;
  }
}

export function authStatus(s: Pick<McpServer, 'hasAuth' | 'authHint' | 'headerName'>): string {
  if (!s.hasAuth) return 'Sin autenticación';
  return `Cabecera ${s.headerName} guardada${s.authHint ? ` (termina en ${s.authHint})` : ''}`;
}

export const APP_LABELS: Record<string, string> = { 'looma-docs': 'Docs', 'looma-sheets': 'Sheets', 'looma-slides': 'Slides', 'looma-pdf': 'PDF' };
export const MCP_APP_IDS = Object.keys(APP_LABELS);
