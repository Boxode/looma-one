import type { Catalog, CatalogApp, InstallerFile } from '@/types/catalog';

/** Hash sha256 real (64 hex). El catálogo usa «PENDING_RELEASE_BUILD_HASH» mientras no existe la compilación. */
export const hasRealHash = (f: InstallerFile): boolean => /^[0-9a-f]{64}$/i.test(f.sha256);

/**
 * Instaladores (no portables) en orden de preferencia por sistema.
 * Windows: primero el .exe (NSIS, por usuario, sin permisos de administrador) y luego el .msi.
 * Linux: solo AppImage (instalable sin administrador).
 */
const PREFERENCE: Record<string, string[]> = {
  windows: ['win-x64-exe', 'win-x64'],
  macos: ['mac-universal'],
  linux: ['linux-x64-appimage'], // .deb y .rpm piden permisos de administrador: no se instalan automáticamente
};

export function installerSlots(os: string): string[] {
  return PREFERENCE[os] ?? [];
}

export function pickInstaller(platforms: Record<string, InstallerFile>, os: string): InstallerFile | null {
  for (const slot of installerSlots(os)) if (platforms[slot]) return platforms[slot];
  return null;
}

const ghUrl = (repo: string, tag: string, file: string) => `https://github.com/${repo}/releases/download/${tag}/${file}`;

/**
 * Dirección de descarga de un archivo: GitHub Releases si la app tiene repositorio y etiqueta (así lo publica la web),
 * y si no, el CDN. Los campos ya vienen validados por `parseCatalog`; devuelve null si falta algo.
 */
export function downloadUrl(catalog: Catalog, app: Pick<CatalogApp, 'repo' | 'tag'>, file: InstallerFile): string | null {
  if (app.repo && app.tag) return ghUrl(app.repo, app.tag, file.fileName);
  if (catalog.cdnBaseUrl.startsWith('https://') && file.path) return `${catalog.cdnBaseUrl.replace(/\/+$/, '')}/${file.path}`;
  return null;
}
