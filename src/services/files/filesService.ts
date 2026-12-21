import { invoke } from '@tauri-apps/api/core';
import { isSuiteAppId, type SuiteAppId } from '@/config/app';
import { isTauri } from '@/services/platform/tauri';

/** Documento reciente de cualquier app de la suite (la lista la escribe cada app; Looma One la valida). */
export interface RecentFile {
  appId: SuiteAppId;
  path: string;
  title: string;
  updatedMs: number;
  exists: boolean;
  sizeBytes: number | null;
}

export interface QueueItem {
  id: number;
  appId: SuiteAppId;
  createdMs: number;
  attempts: number;
  lastError: string | null;
}

export const MAX_ATTEMPTS = 5;

/** Rust ya valida todo, pero lo que cruza la frontera se vuelve a comprobar. */
export function parseRecent(payload: unknown): RecentFile[] {
  if (!Array.isArray(payload)) return [];
  return payload.flatMap((p): RecentFile[] => {
    if (!p || typeof p !== 'object') return [];
    const o = p as Record<string, unknown>;
    if (!isSuiteAppId(o.appId) || typeof o.path !== 'string' || typeof o.title !== 'string') return [];
    return [{ appId: o.appId, path: o.path, title: o.title, updatedMs: typeof o.updatedMs === 'number' ? o.updatedMs : 0, exists: o.exists !== false, sizeBytes: typeof o.sizeBytes === 'number' ? o.sizeBytes : null }];
  });
}

export function parseQueue(payload: unknown): QueueItem[] {
  if (!Array.isArray(payload)) return [];
  return payload.flatMap((p): QueueItem[] => {
    if (!p || typeof p !== 'object') return [];
    const o = p as Record<string, unknown>;
    if (!isSuiteAppId(o.appId) || typeof o.id !== 'number') return [];
    return [{ id: o.id, appId: o.appId, createdMs: typeof o.createdMs === 'number' ? o.createdMs : 0, attempts: typeof o.attempts === 'number' ? o.attempts : 0, lastError: typeof o.lastError === 'string' ? o.lastError : null }];
  });
}

/** Un elemento de la cola que ya agotó sus intentos espera a que la persona decida (reintentar o quitar). */
export const isStuck = (i: Pick<QueueItem, 'attempts'>): boolean => i.attempts >= MAX_ATTEMPTS;

/** El siguiente que se puede intentar, respetando el orden en que se pidieron. */
export function nextRunnable(items: QueueItem[]): QueueItem | null {
  return items.find((i) => !isStuck(i)) ?? null;
}

const need = () => {
  if (!isTauri()) throw new Error('Solo disponible en la aplicación de escritorio');
};
const fail = (e: unknown, fb: string): never => {
  throw new Error(typeof e === 'string' && e ? e : fb);
};

export async function listRecent(): Promise<RecentFile[]> {
  need();
  return parseRecent(await invoke('files_recent'));
}
export async function openRecent(f: Pick<RecentFile, 'appId' | 'path'>): Promise<void> {
  need();
  await invoke('files_open', { appId: f.appId, path: f.path }).catch((e) => fail(e, 'No se pudo abrir el documento'));
}
export async function revealRecent(f: Pick<RecentFile, 'appId' | 'path'>): Promise<void> {
  need();
  await invoke('files_reveal', { appId: f.appId, path: f.path }).catch((e) => fail(e, 'No se pudo mostrar el archivo'));
}

export async function listQueue(): Promise<QueueItem[]> {
  need();
  return parseQueue(await invoke('queue_list'));
}
export async function addToQueue(appId: SuiteAppId): Promise<QueueItem[]> {
  need();
  return parseQueue(await invoke('queue_add', { appId }).catch((e) => fail(e, 'No se pudo poner en cola')));
}
export async function removeFromQueue(id: number): Promise<QueueItem[]> {
  need();
  return parseQueue(await invoke('queue_remove', { id }).catch((e) => fail(e, 'No se pudo quitar de la cola')));
}
export async function failInQueue(id: number, error: string): Promise<QueueItem[]> {
  need();
  return parseQueue(await invoke('queue_fail', { id, error }).catch((e) => fail(e, 'No se pudo anotar el fallo')));
}
export async function retryInQueue(id: number): Promise<QueueItem[]> {
  need();
  return parseQueue(await invoke('queue_retry', { id }).catch((e) => fail(e, 'No se pudo reintentar')));
}

/** Etiqueta corta de un documento por tamaño/estado. */
export function fileNote(f: Pick<RecentFile, 'exists' | 'sizeBytes'>, fmt: (n: number) => string): string {
  if (!f.exists) return 'No está en su ubicación';
  return f.sizeBytes != null ? fmt(f.sizeBytes) : '';
}
