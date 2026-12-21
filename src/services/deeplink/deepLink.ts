import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isSuiteAppId, type SuiteAppId } from '@/config/app';
import { isTauri } from '@/services/platform/tauri';

export type DeepLinkRequest = { action: 'open' } | { action: 'install'; appId: SuiteAppId };

/** Los eventos vienen de Rust ya validados; aquí se vuelve a comprobar la forma antes de usarlos en la interfaz. */
export function parseDeepLinkPayload(payload: unknown): DeepLinkRequest | null {
  if (!payload || typeof payload !== 'object') return null;
  const p = payload as Record<string, unknown>;
  if (p.action === 'open') return { action: 'open' };
  if (p.action === 'install' && isSuiteAppId(p.appId)) return { action: 'install', appId: p.appId };
  return null;
}

/**
 * Escucha los enlaces `looma://` y entrega también el que llegó antes de que la interfaz estuviera lista.
 * Devuelve la función para dejar de escuchar.
 */
export async function subscribeDeepLinks(onRequest: (r: DeepLinkRequest) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  // Primero se escucha y después se recoge lo pendiente, para no perder un enlace que llegue entre medias.
  const unlisten: UnlistenFn = await listen<unknown>('looma-deep-link', (e) => {
    const r = parseDeepLinkPayload(e.payload);
    if (r) onRequest(r);
  });
  try {
    const pending = parseDeepLinkPayload(await invoke<unknown>('take_pending_deep_link'));
    if (pending) onRequest(pending);
  } catch {
    /* sin enlace pendiente */
  }
  return unlisten;
}
