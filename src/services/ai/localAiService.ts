import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { isTauri } from '@/services/platform/tauri';

export type Fit = 'smooth' | 'good' | 'tight' | 'heavy';
export type Speed = 'fast' | 'normal' | 'slow' | 'veryslow';
export type Stage = 'engine' | 'model' | 'starting';

export interface LocalModel {
  id: string;
  name: string;
  description: string;
  tier: string;
  sizeMb: number;
  minRamGb: number;
  paramsB: number;
  quality: number;
  installed: boolean;
  active: boolean;
  recommended: boolean;
  fit: Fit;
  speed: Speed;
  needsGb: number;
  estTokensPerS: number;
  lowRamNow: boolean;
  diskOk: boolean;
  role: '' | 'lighter' | 'stronger';
}

export interface LocalAiProgress {
  stage: Stage;
  label: string;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
}

export interface LocalAiStatus {
  systemRamGb: number;
  availableRamGb: number;
  freeDiskGb: number | null;
  cpuCores: number;
  safeThreads: number;
  os: string;
  supported: boolean;
  recommendedModelId: string;
  engineInstalled: boolean;
  engineVersion: string | null;
  runningModelId: string | null;
  endpointUrl: string | null;
  busy: boolean;
  progress: LocalAiProgress | null;
  models: LocalModel[];
  catalogVersion: number;
  catalogUpdated: string;
  docsModelsAvailable: number;
}

export interface GatewayApp {
  appId: string;
  lastSeenMs: number | null;
  /** La persona permitió a esta app usar proveedores en la nube con sus claves. */
  cloudAllowed: boolean;
}

export interface GatewayInfo {
  port: number;
  endpointUrl: string;
  idleMinutes: number;
  apps: GatewayApp[];
}

const STAGES: readonly string[] = ['engine', 'model', 'starting'];

/** El evento viene de Rust; aun así se vuelve a comprobar su forma. */
export function parseLocalProgress(payload: unknown): LocalAiProgress | null {
  if (!payload || typeof payload !== 'object') return null;
  const p = payload as Record<string, unknown>;
  if (typeof p.stage !== 'string' || !STAGES.includes(p.stage)) return null;
  const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : 0);
  return {
    stage: p.stage as Stage,
    label: typeof p.label === 'string' ? p.label.slice(0, 200) : '',
    downloadedBytes: num(p.downloadedBytes),
    totalBytes: num(p.totalBytes),
    percent: Math.min(100, num(p.percent)),
  };
}

export const FIT_LABEL: Record<Fit, string> = { smooth: 'Va sobrado', good: 'Va bien', tight: 'Va justo', heavy: 'Demasiado pesado' };
export const SPEED_LABEL: Record<Speed, string> = { fast: 'Rápido', normal: 'Normal', slow: 'Lento', veryslow: 'Muy lento' };
export const ROLE_LABEL = { lighter: 'Más rápido', stronger: 'Más potente', '': '' } as const;

export type ModelAction = 'install' | 'start' | 'stop' | 'none';

/** Qué botón principal corresponde a un modelo. */
export function modelAction(m: Pick<LocalModel, 'active' | 'installed'>): ModelAction {
  if (m.active) return 'stop';
  return m.installed ? 'start' : 'install';
}

/** Avisos que conviene mostrar antes de instalar (no bloquean: la persona decide). */
export function modelWarnings(m: LocalModel): string[] {
  const out: string[] = [];
  if (m.fit === 'heavy') out.push('Es demasiado pesado para este equipo: irá muy lento o puede no cargar.');
  if (m.lowRamNow && m.fit !== 'heavy') out.push('Ahora mismo hay poca memoria libre; cierra programas para que cargue bien.');
  if (!m.installed && !m.diskOk) out.push('No hay espacio libre suficiente en el disco para descargarlo.');
  return out;
}

const needDesktop = () => {
  if (!isTauri()) throw new Error('La IA local solo está disponible en la aplicación de escritorio');
};
const toMessage = (e: unknown, fallback: string) => (typeof e === 'string' && e ? e : fallback);

export class LocalAiCancelled extends Error {}

export async function getLocalStatus(): Promise<LocalAiStatus> {
  needDesktop();
  return invoke<LocalAiStatus>('local_ai_get_status');
}

export async function installAndStart(modelId: string): Promise<LocalAiStatus> {
  needDesktop();
  try {
    return await invoke<LocalAiStatus>('local_ai_install_and_start', { modelId });
  } catch (e) {
    if (e === 'cancelled') throw new LocalAiCancelled('Instalación cancelada');
    throw new Error(toMessage(e, 'No se pudo encender la IA local'));
  }
}

export async function stopEngine(): Promise<LocalAiStatus> {
  needDesktop();
  return invoke<LocalAiStatus>('local_ai_stop');
}

export async function cancelInstall(): Promise<void> {
  if (isTauri()) await invoke('local_ai_cancel').catch(() => {});
}

export async function deleteModel(modelId: string): Promise<LocalAiStatus> {
  needDesktop();
  try {
    return await invoke<LocalAiStatus>('local_ai_delete_model', { modelId });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo eliminar el modelo'));
  }
}

export async function testEngine(prompt: string): Promise<string> {
  needDesktop();
  try {
    return await invoke<string>('local_ai_test', { prompt });
  } catch (e) {
    throw new Error(toMessage(e, 'El motor no respondió'));
  }
}

export async function adoptDocsModels(): Promise<LocalAiStatus> {
  needDesktop();
  try {
    return await invoke<LocalAiStatus>('local_ai_adopt_docs_models');
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudieron reutilizar los modelos de Docs'));
  }
}

export async function getGateway(): Promise<GatewayInfo> {
  needDesktop();
  return invoke<GatewayInfo>('gateway_info');
}

export async function revokeApp(appId: string): Promise<GatewayInfo> {
  needDesktop();
  try {
    return await invoke<GatewayInfo>('gateway_revoke', { appId });
  } catch (e) {
    throw new Error(toMessage(e, 'No se pudo revocar el acceso'));
  }
}

/** «Usó la IA hace 3 min». */
export function lastSeenLabel(ms: number | null, now: number = Date.now()): string {
  if (ms == null) return 'Sin uso en esta sesión';
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 60) return 'Usó la IA hace unos segundos';
  if (s < 3600) return `Usó la IA hace ${Math.round(s / 60)} min`;
  return `Usó la IA hace ${Math.round(s / 3600)} h`;
}

export async function subscribeLocalProgress(cb: (p: LocalAiProgress | null) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<unknown>('local-ai-progress', (e) => cb(parseLocalProgress(e.payload)));
}
