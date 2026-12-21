import type { SuiteAppId } from '@/config/app';

export interface InstallerFile {
  /** Clave de plataforma del catálogo: win-x64, win-x64-exe, mac-universal, linux-x64-appimage… */
  slot: string;
  fileName: string;
  /** Ruta relativa al CDN (se usa solo si la app no se publica en GitHub Releases). */
  path: string;
  installerType: string;
  sizeBytes: number;
  sha256: string;
  requirements: string;
}

export type AppStatus = 'available' | 'coming_soon';

export interface CatalogApp {
  id: SuiteAppId;
  name: string;
  description: string;
  descriptionEs: string;
  version: string;
  status: AppStatus;
  accent: string;
  /** «owner/repo» de GitHub. */
  repo: string | null;
  /** Etiqueta de la versión publicada (p. ej. v0.1.0). */
  tag: string | null;
  platforms: Record<string, InstallerFile>;
}

export interface CatalogLauncher {
  version: string;
  status: AppStatus;
  repo: string | null;
  platforms: Record<string, InstallerFile>;
}

export interface Catalog {
  schemaVersion: number;
  cdnBaseUrl: string;
  updatedAt: string | null;
  launcher: CatalogLauncher | null;
  apps: CatalogApp[];
}

/** Respuesta de la orden `fetch_catalog` de Rust. */
export interface CatalogResponse {
  source: 'network' | 'cache';
  fetchedAt: number;
  body: string;
  networkError: string | null;
}

export interface InstalledInfo {
  installed: boolean;
  version: string | null;
}
