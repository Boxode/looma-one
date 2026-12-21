import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { isTauri } from '@/services/platform/tauri';

export interface Diagnostics {
  version: string;
  os: string;
  arch: string;
  portable: boolean;
  exePath: string;
  suiteDir: string;
  deepLink: string;
  gatewayPort: number | null;
  engineInstalled: boolean;
  modelsInstalled: number;
  providersWithKey: number;
  mcpServers: number;
  queuePending: number;
  recentFiles: number;
  installerCacheBytes: number;
  /** Texto listo para copiar y pegar en una consulta de soporte (sin claves ni tokens). */
  report: string;
}

export interface DeepLinkStatus {
  state: 'registered' | 'not-registered' | 'managed' | 'unknown';
  canChange: boolean;
}

export interface SelfUpdateProgress {
  phase: 'downloading' | 'verifying' | 'installing' | 'done' | 'cancelled' | 'error';
  received: number;
  total: number;
}

const need = () => {
  if (!isTauri()) throw new Error('Solo disponible en la aplicación de escritorio');
};
const fail = (e: unknown, fb: string): never => {
  throw new Error(typeof e === 'string' && e ? e : fb);
};

export async function getDiagnostics(): Promise<Diagnostics> {
  need();
  return invoke<Diagnostics>('diagnostics').catch((e) => fail(e, 'No se pudo generar el diagnóstico'));
}
export async function getDeepLinkStatus(): Promise<DeepLinkStatus> {
  need();
  return invoke<DeepLinkStatus>('deep_link_status');
}
export async function setDeepLinkRegistered(register: boolean): Promise<DeepLinkStatus> {
  need();
  return invoke<DeepLinkStatus>(register ? 'deep_link_register' : 'deep_link_unregister').catch((e) => fail(e, 'No se pudo cambiar el registro de looma://'));
}
export async function openFolder(which: 'suite' | 'logs'): Promise<void> {
  need();
  await invoke('open_folder', { which }).catch((e) => fail(e, 'No se pudo abrir la carpeta'));
}
export async function clearInstallerCache(): Promise<number> {
  need();
  return invoke<number>('clear_installer_cache').catch((e) => fail(e, 'No se pudo vaciar la caché'));
}
/** Descarga, verifica e inicia el instalador de Looma One; la aplicación se cierra sola al terminar. */
export async function selfUpdate(slot: string): Promise<string> {
  need();
  return invoke<string>('self_update', { slot }).catch((e) => fail(e, 'No se pudo actualizar Looma One'));
}

const PHASES = ['downloading', 'verifying', 'installing', 'done', 'cancelled', 'error'];

/** Progreso de la actualización de Looma One (el mismo evento que las instalaciones, con appId «looma-one»). */
export function parseSelfProgress(payload: unknown): SelfUpdateProgress | null {
  if (!payload || typeof payload !== 'object') return null;
  const p = payload as Record<string, unknown>;
  if (p.appId !== 'looma-one' || typeof p.phase !== 'string' || !PHASES.includes(p.phase)) return null;
  const n = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : 0);
  return { phase: p.phase as SelfUpdateProgress['phase'], received: n(p.received), total: n(p.total) };
}

export async function subscribeSelfProgress(cb: (p: SelfUpdateProgress) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<unknown>('looma-install-progress', (e) => {
    const p = parseSelfProgress(e.payload);
    if (p) cb(p);
  });
}

export function deepLinkLabel(s: DeepLinkStatus['state'] | string): string {
  switch (s) {
    case 'registered':
      return 'Registrado en este equipo';
    case 'not-registered':
      return 'No registrado: los botones «Abrir en Looma One» de la web no funcionarán';
    case 'managed':
      return 'Lo gestiona el sistema al instalar la app';
    default:
      return 'No se pudo comprobar';
  }
}
