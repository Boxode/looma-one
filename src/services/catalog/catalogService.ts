import { invoke } from '@tauri-apps/api/core';
import { CATALOG_URL, SUITE_APP_IDS, type SuiteAppId } from '@/config/app';
import { isTauri } from '@/services/platform/tauri';
import type { Catalog, CatalogResponse, InstalledInfo } from '@/types/catalog';
import { parseCatalog } from './catalogParser';

export interface LoadedCatalog {
  catalog: Catalog;
  source: 'network' | 'cache';
  /** Milisegundos Unix de la descarga. */
  fetchedAt: number;
  networkError: string | null;
}

export class CatalogError extends Error {}

/** Descarga el catálogo (o la copia guardada si no hay conexión). En el navegador de desarrollo se intenta directo. */
export async function loadCatalog(): Promise<LoadedCatalog> {
  let res: CatalogResponse;
  if (isTauri()) {
    try {
      res = await invoke<CatalogResponse>('fetch_catalog');
    } catch (e) {
      throw new CatalogError(typeof e === 'string' ? e : 'No se pudo obtener el catálogo');
    }
  } else {
    try {
      const r = await fetch(CATALOG_URL, { cache: 'no-store', credentials: 'omit' });
      if (!r.ok) throw new Error();
      res = { source: 'network', fetchedAt: Math.floor(Date.now() / 1000), body: await r.text(), networkError: null };
    } catch {
      throw new CatalogError('No se pudo obtener el catálogo');
    }
  }
  const catalog = parseCatalog(res.body);
  if (!catalog) throw new CatalogError('El catálogo recibido no es válido');
  return { catalog, source: res.source === 'cache' ? 'cache' : 'network', fetchedAt: res.fetchedAt * 1000, networkError: res.networkError ?? null };
}

const NONE = Object.fromEntries(SUITE_APP_IDS.map((id) => [id, { installed: false, version: null }])) as Record<SuiteAppId, InstalledInfo>;

/** Qué apps de la suite hay instaladas. Fuera de la app de escritorio (o si falla) se asume que ninguna. */
export async function loadInstalled(): Promise<Record<SuiteAppId, InstalledInfo>> {
  if (!isTauri()) return NONE;
  try {
    const raw = await invoke<Record<string, { installed?: unknown; version?: unknown }>>('detect_installed');
    const out = { ...NONE };
    for (const id of SUITE_APP_IDS) {
      const r = raw?.[id];
      if (r && r.installed === true) out[id] = { installed: true, version: typeof r.version === 'string' ? r.version : null };
    }
    return out;
  } catch {
    return NONE;
  }
}
