import type { CatalogApp, InstalledInfo } from '@/types/catalog';
import { hasRealHash, pickInstaller } from './installers';
import { isNewer } from './versioning';

export type AppStateKind =
  | 'coming-soon' // el catálogo la marca como próxima
  | 'unsupported' // no hay instalador para este sistema
  | 'pending-build' // publicada, pero sin hash verificable todavía: no se instala
  | 'not-installed'
  | 'update-available'
  | 'up-to-date';

export interface AppState {
  kind: AppStateKind;
  /** Versión instalada, si se pudo leer. */
  installedVersion: string | null;
}

export function deriveAppState(app: CatalogApp, installed: InstalledInfo | undefined, os: string): AppState {
  const installedVersion = installed?.installed ? installed.version : null;
  const done = (kind: AppStateKind): AppState => ({ kind, installedVersion });

  if (app.status !== 'available') return done('coming-soon');
  // Lo que ya está instalado se muestra aunque este catálogo no tenga instalador para el sistema.
  if (installed?.installed) {
    return done(installedVersion && isNewer(app.version, installedVersion) ? 'update-available' : 'up-to-date');
  }
  const installer = pickInstaller(app.platforms, os);
  if (!installer) return done('unsupported');
  if (!hasRealHash(installer)) return done('pending-build');
  return done('not-installed');
}

export const STATE_LABEL: Record<AppStateKind, string> = {
  'coming-soon': 'Próximamente',
  unsupported: 'No disponible para tu sistema',
  'pending-build': 'En preparación',
  'not-installed': 'Sin instalar',
  'update-available': 'Actualización disponible',
  'up-to-date': 'Al día',
};
