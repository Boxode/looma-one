import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { isSuiteAppId, type SuiteAppId } from '@/config/app';
import { isTauri } from '@/services/platform/tauri';

export type InstallPhase = 'downloading' | 'verifying' | 'installing' | 'done' | 'cancelled' | 'error';
const PHASES: readonly string[] = ['downloading', 'verifying', 'installing', 'done', 'cancelled', 'error'];

export interface InstallProgress {
  appId: SuiteAppId;
  phase: InstallPhase;
  received: number;
  total: number;
  message: string | null;
}

/** Los eventos vienen de Rust; aun así se vuelve a comprobar su forma. */
export function parseProgress(payload: unknown): InstallProgress | null {
  if (!payload || typeof payload !== 'object') return null;
  const p = payload as Record<string, unknown>;
  if (!isSuiteAppId(p.appId) || typeof p.phase !== 'string' || !PHASES.includes(p.phase)) return null;
  const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : 0);
  return { appId: p.appId, phase: p.phase as InstallPhase, received: num(p.received), total: num(p.total), message: typeof p.message === 'string' ? p.message.slice(0, 500) : null };
}

export class InstallError extends Error {
  constructor(
    message: string,
    public readonly cancelled = false,
  ) {
    super(message);
  }
}

function toError(e: unknown): InstallError {
  if (e === 'cancelled') return new InstallError('Instalación cancelada', true);
  return new InstallError(typeof e === 'string' && e ? e : 'No se pudo completar la operación');
}

const needDesktop = () => {
  if (!isTauri()) throw new InstallError('Instalar solo está disponible en la aplicación de escritorio');
};

/** Instala o actualiza. Devuelve la versión instalada según el catálogo. */
export async function startInstall(appId: SuiteAppId, slot: string): Promise<string> {
  needDesktop();
  try {
    return await invoke<string>('install_app', { appId, slot });
  } catch (e) {
    throw toError(e);
  }
}

export async function rollbackTo(appId: SuiteAppId, version: string): Promise<string> {
  needDesktop();
  try {
    return await invoke<string>('rollback_app', { appId, version });
  } catch (e) {
    throw toError(e);
  }
}

export async function cancelInstall(appId: SuiteAppId): Promise<void> {
  if (isTauri()) await invoke('cancel_install', { appId }).catch(() => {});
}

export async function cachedVersions(appId: SuiteAppId): Promise<string[]> {
  if (!isTauri()) return [];
  try {
    const v = await invoke<unknown>('cached_versions', { appId });
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

/** Abre una app de la suite ya instalada (Rust localiza el ejecutable; aquí solo va el id). */
export async function launchApp(appId: SuiteAppId): Promise<void> {
  needDesktop();
  try {
    await invoke('launch_app', { appId });
  } catch (e) {
    throw toError(e);
  }
}

export async function openWeb(page: 'desktop' | 'docs' | 'account' | 'signup' | 'forgot-password'): Promise<void> {
  if (isTauri()) await invoke('open_looma_web', { page }).catch(() => {});
}

export async function subscribeInstallProgress(onProgress: (p: InstallProgress) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<unknown>('looma-install-progress', (e) => {
    const p = parseProgress(e.payload);
    if (p) onProgress(p);
  });
}
