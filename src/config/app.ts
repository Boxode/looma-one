/** Versión instalada (se toma de src-tauri/tauri.conf.json al compilar). */
export const APP_VERSION: string = typeof __APP_VERSION__ === 'string' ? __APP_VERSION__ : '0.0.0';

/** Repositorio que publica Looma One. */
export const APP_REPO = 'Boxode/looma-one';

/** Web oficial. */
export const WEB_URL = 'https://getlooma.one';
/** Catálogo público de la suite (fuente de verdad para instalar y actualizar; se usa desde la sección 2). */
export const CATALOG_URL = `${WEB_URL}/cdn/catalog/apps.json`;

/**
 * Apps de la suite que Looma One puede instalar. Lista CERRADA: debe coincidir con `SUITE_APP_IDS`
 * de src-tauri/src/commands/deep_link.rs y con los `id` del catálogo (lo comprueba tests/).
 */
export const SUITE_APP_IDS = ['looma-docs', 'looma-sheets', 'looma-slides', 'looma-pdf'] as const;
export type SuiteAppId = (typeof SUITE_APP_IDS)[number];

export function isSuiteAppId(value: unknown): value is SuiteAppId {
  return typeof value === 'string' && (SUITE_APP_IDS as readonly string[]).includes(value);
}

export const SUITE_APP_NAMES: Record<SuiteAppId, string> = {
  'looma-docs': 'Looma Docs',
  'looma-sheets': 'Looma Sheets',
  'looma-slides': 'Looma Slides',
  'looma-pdf': 'Looma PDF',
};
