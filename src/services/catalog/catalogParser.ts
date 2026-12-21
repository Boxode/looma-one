import { isSuiteAppId } from '@/config/app';
import type { AppStatus, Catalog, CatalogApp, CatalogLauncher, InstallerFile } from '@/types/catalog';
import { parseVersion } from './versioning';

const FILE_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,150}$/;
const REPO = /^[A-Za-z0-9_.-]{1,60}\/[A-Za-z0-9_.-]{1,100}$/;
const TAG = /^[A-Za-z0-9][A-Za-z0-9._-]{0,60}$/;
const SLOT = /^[a-z0-9][a-z0-9-]{0,40}$/;

const isObj = (v: unknown): v is Record<string, unknown> => Boolean(v) && typeof v === 'object' && !Array.isArray(v);
const str = (v: unknown, max = 600): string | null => (typeof v === 'string' && v.length <= max ? v : null);

function safeRelativePath(p: unknown): string | null {
  if (typeof p !== 'string' || p.length > 300 || p.startsWith('/') || p.includes('\\') || p.includes('?') || p.includes('#')) return null;
  return p.split('/').every((s) => s !== '' && s !== '.' && s !== '..' && /^[A-Za-z0-9._-]+$/.test(s)) ? p : null;
}

/** Un instalador solo es válido con nombre de archivo seguro y tamaño real; lo demás se descarta, no se arregla. */
function parseInstaller(slot: string, raw: unknown): InstallerFile | null {
  if (!SLOT.test(slot) || !isObj(raw)) return null;
  const fileName = str(raw.fileName, 160);
  const size = raw.sizeBytes;
  const sha = str(raw.sha256, 100);
  if (!fileName || !FILE_NAME.test(fileName) || typeof size !== 'number' || !Number.isFinite(size) || size <= 0 || !sha) return null;
  return {
    slot,
    fileName,
    path: safeRelativePath(raw.path) ?? '',
    installerType: str(raw.installerType, 40) ?? '',
    sizeBytes: size,
    sha256: sha,
    requirements: str(raw.requirements, 200) ?? '',
  };
}

function parsePlatforms(raw: unknown): Record<string, InstallerFile> {
  const out: Record<string, InstallerFile> = {};
  if (!isObj(raw)) return out;
  for (const [slot, value] of Object.entries(raw)) {
    const f = parseInstaller(slot, value);
    if (f) out[slot] = f;
  }
  return out;
}

const parseStatus = (v: unknown): AppStatus => (v === 'available' ? 'available' : 'coming_soon');
const parseRepo = (v: unknown): string | null => (typeof v === 'string' && REPO.test(v) ? v : null);

function parseApp(raw: unknown): CatalogApp | null {
  if (!isObj(raw) || !isSuiteAppId(raw.id)) return null;
  const name = str(raw.name, 80);
  const version = str(raw.version, 60);
  if (!name || !version || !parseVersion(version)) return null;
  const tag = typeof raw.tag === 'string' && TAG.test(raw.tag) ? raw.tag : null;
  return {
    id: raw.id,
    name,
    description: str(raw.description) ?? '',
    descriptionEs: str(raw.descriptionEs) ?? str(raw.description) ?? '',
    version,
    status: parseStatus(raw.status),
    accent: str(raw.accent, 30) ?? 'star',
    repo: parseRepo(raw.repo),
    tag,
    platforms: parsePlatforms(raw.platforms),
  };
}

function parseLauncher(raw: unknown): CatalogLauncher | null {
  if (!isObj(raw)) return null;
  const version = str(raw.version, 60);
  if (!version || !parseVersion(version)) return null;
  return { version, status: parseStatus(raw.status), repo: parseRepo(raw.repo), platforms: parsePlatforms(raw.platforms) };
}

/**
 * Interpreta el catálogo. Tolerante con lo opcional y estricto con lo que se usará para instalar:
 * una app con datos inválidos se omite (las demás siguen funcionando); un catálogo sin forma válida devuelve null.
 */
export function parseCatalog(input: unknown): Catalog | null {
  const raw = typeof input === 'string' ? safeJson(input) : input;
  if (!isObj(raw) || typeof raw.schemaVersion !== 'number' || !Array.isArray(raw.apps)) return null;
  const seen = new Set<string>();
  const apps: CatalogApp[] = [];
  for (const a of raw.apps.slice(0, 50)) {
    const app = parseApp(a);
    if (app && !seen.has(app.id)) {
      seen.add(app.id);
      apps.push(app);
    }
  }
  return {
    schemaVersion: raw.schemaVersion,
    cdnBaseUrl: str(raw.cdnBaseUrl, 200) ?? '',
    updatedAt: str(raw.updatedAt, 40),
    launcher: parseLauncher(raw.launcher),
    apps,
  };
}

function safeJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}
