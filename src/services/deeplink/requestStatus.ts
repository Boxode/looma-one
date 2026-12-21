import { SUITE_APP_NAMES } from '@/config/app';
import type { AppState } from '@/services/catalog/appState';
import type { DeepLinkRequest } from './deepLink';
import type { CatalogApp } from '@/types/catalog';

export interface RequestInfo {
  text: string;
  /** La app ya está instalada: se puede ofrecer «Abrir». */
  canOpen: boolean;
}

/** Qué decirle a la persona cuando otra app pide instalar/actualizar algo, según lo que realmente hay en el equipo. */
export function describeRequest(request: DeepLinkRequest, app: CatalogApp | undefined, state: AppState | undefined): RequestInfo | null {
  if (request.action !== 'install') return null;
  const name = SUITE_APP_NAMES[request.appId];
  if (!app || !state) return { text: `Una app de la suite pide instalar o actualizar ${name}. Cargando el catálogo…`, canOpen: false };
  const have = state.installedVersion ? ` (tienes ${state.installedVersion})` : '';
  switch (state.kind) {
    case 'not-installed':
      return { text: `Una app de la suite pide instalar ${name} ${app.version}. Pulsa «Instalar» en su tarjeta para continuar.`, canOpen: false };
    case 'update-available':
      return { text: `Una app de la suite pide actualizar ${name} a ${app.version}${have}. Pulsa «Actualizar» en su tarjeta para continuar.`, canOpen: true };
    case 'up-to-date':
      return { text: `${name} ya está al día${state.installedVersion ? ` (${state.installedVersion})` : ''}. No hace falta instalar nada.`, canOpen: true };
    case 'coming-soon':
      return { text: `${name} todavía no está disponible.`, canOpen: false };
    default:
      return { text: `${name} no se puede instalar en este equipo por ahora.`, canOpen: false };
  }
}
