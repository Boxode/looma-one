import { invoke } from '@tauri-apps/api/core';
import { isTauri } from '@/services/platform/tauri';
import type { GatewayInfo } from './localAiService';

/** Proveedor en la nube con clave propia (BYOK). La clave NUNCA llega a la interfaz: solo «hay clave» y sus últimos 4. */
export interface ProviderInfo {
  id: string;
  name: string;
  model: string;
  baseUrl: string;
  editableBase: boolean;
  enabled: boolean;
  hasKey: boolean;
  keyHint: string | null;
}

const needDesktop = () => {
  if (!isTauri()) throw new Error('Las claves solo se gestionan en la aplicación de escritorio');
};
const toMessage = (e: unknown, fallback: string) => (typeof e === 'string' && e ? e : fallback);

export async function listProviders(): Promise<ProviderInfo[]> {
  needDesktop();
  return invoke<ProviderInfo[]>('providers_list');
}

export async function saveProviderKey(id: string, key: string): Promise<ProviderInfo[]> {
  needDesktop();
  try {
    return await invoke<ProviderInfo[]>('provider_save_key', { id, key });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo guardar la clave'));
  }
}

export async function removeProviderKey(id: string): Promise<ProviderInfo[]> {
  needDesktop();
  try {
    return await invoke<ProviderInfo[]>('provider_remove_key', { id });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo quitar la clave'));
  }
}

export interface ProviderPatch {
  model?: string;
  baseUrl?: string;
  enabled?: boolean;
}

export async function updateProvider(id: string, patch: ProviderPatch): Promise<ProviderInfo[]> {
  needDesktop();
  try {
    return await invoke<ProviderInfo[]>('provider_update', { id, model: patch.model ?? null, baseUrl: patch.baseUrl ?? null, enabled: patch.enabled ?? null });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo guardar el cambio'));
  }
}

export async function testProvider(id: string): Promise<string> {
  needDesktop();
  try {
    return await invoke<string>('provider_test', { id });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo probar el proveedor'));
  }
}

export async function setAppCloud(appId: string, allowed: boolean): Promise<GatewayInfo> {
  needDesktop();
  try {
    return await invoke<GatewayInfo>('gateway_set_cloud', { appId, allowed });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo cambiar el permiso'));
  }
}

/** Un campo de clave solo se puede enviar si parece una clave (misma regla que Rust: 8–512 caracteres, sin espacios). */
export function looksLikeKey(v: string): boolean {
  const t = v.trim();
  return t.length >= 8 && t.length <= 512 && !/\s/.test(t);
}

/** Texto del estado de la clave, sin revelar nada más que los últimos 4. */
export function keyStatus(p: Pick<ProviderInfo, 'hasKey' | 'keyHint'>): string {
  if (!p.hasKey) return 'Sin clave';
  return p.keyHint ? `Clave guardada (termina en ${p.keyHint})` : 'Clave guardada';
}

export function providerReady(p: Pick<ProviderInfo, 'hasKey' | 'enabled' | 'model'>): boolean {
  return p.hasKey && p.enabled && p.model.trim().length > 0;
}
