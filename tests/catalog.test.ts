import { describe, expect, it } from 'vitest';
import fixture from './fixtures/apps.json';
import { parseCatalog } from '@/services/catalog/catalogParser';
import { deriveAppState } from '@/services/catalog/appState';
import { downloadUrl, hasRealHash, pickInstaller } from '@/services/catalog/installers';
import { compareVersions, isNewer, parseVersion } from '@/services/catalog/versioning';
import { formatAge, formatBytes } from '@/services/format';
import type { CatalogApp } from '@/types/catalog';

const catalog = parseCatalog(fixture)!;
const docs = catalog.apps.find((a) => a.id === 'looma-docs')!;
const sheets = catalog.apps.find((a) => a.id === 'looma-sheets')!;

describe('parseCatalog con el catálogo real de la web', () => {
  it('lee las 4 apps y el lanzador', () => {
    expect(catalog.apps.map((a) => a.id)).toEqual(['looma-docs', 'looma-sheets', 'looma-slides', 'looma-pdf']);
    expect(catalog.launcher?.version).toBe('0.1.0');
    expect(docs.status).toBe('available');
    expect(sheets.status).toBe('coming_soon');
    expect(docs.repo).toBe('Boxode/looma-docs');
    expect(docs.tag).toBe('v0.1.0');
  });

  it('acepta el JSON como texto', () => {
    expect(parseCatalog(JSON.stringify(fixture))?.apps).toHaveLength(4);
  });

  it('rechaza lo que no tiene forma de catálogo', () => {
    for (const bad of [null, undefined, 3, 'x', '{', [], {}, { schemaVersion: 1 }, { schemaVersion: '1', apps: [] }]) expect(parseCatalog(bad)).toBeNull();
  });

  it('omite apps desconocidas o inválidas sin romper las demás', () => {
    const c = parseCatalog({
      schemaVersion: 1,
      apps: [{ ...docs }, { ...docs, id: 'evil-app' }, { ...docs, id: 'looma-pdf', version: 'build-42' }, { ...docs, id: 'looma-slides', name: '' }, 7, null],
    });
    expect(c?.apps.map((a) => a.id)).toEqual(['looma-docs']);
  });

  it('descarta instaladores con nombres peligrosos o tamaños absurdos', () => {
    const p = (fileName: unknown, sizeBytes: unknown = 10) => ({ fileName, sizeBytes, sha256: 'a'.repeat(64), path: 'x/y' });
    const c = parseCatalog({
      schemaVersion: 1,
      apps: [{ ...docs, platforms: { 'win-x64': p('ok.msi'), 'win-x64-exe': p('..\\evil.exe'), 'mac-universal': p('a/b.dmg'), 'linux-x64-deb': p('x.deb', -5), 'linux-x64-rpm': p('x.rpm', 'big'), 'Bad Slot': p('y.exe') } }],
    });
    expect(Object.keys(c!.apps[0].platforms)).toEqual(['win-x64']);
  });

  it('ignora repositorios y etiquetas con formato extraño', () => {
    const c = parseCatalog({ schemaVersion: 1, apps: [{ ...docs, repo: 'a/b/../c', tag: 'v1;rm -rf' }] });
    expect(c!.apps[0].repo).toBeNull();
    expect(c!.apps[0].tag).toBeNull();
  });
});

describe('versiones', () => {
  it('compara SemVer', () => {
    expect(isNewer('0.2.0', '0.1.9')).toBe(true);
    expect(isNewer('0.1.0', '0.1.0')).toBe(false);
    expect(isNewer('1.0.0', '1.0.0-rc.1')).toBe(true);
    expect(isNewer('build-3', '0.1.0')).toBe(false);
    expect(compareVersions(parseVersion('v1.2.3')!, parseVersion('1.2.3')!)).toBe(0);
  });
});

describe('selección de instalador', () => {
  it('prefiere .exe en Windows, dmg en macOS y AppImage en Linux (nunca portables)', () => {
    expect(pickInstaller(docs.platforms, 'windows')?.slot).toBe('win-x64-exe');
    expect(pickInstaller(docs.platforms, 'macos')?.slot).toBe('mac-universal');
    expect(pickInstaller(docs.platforms, 'linux')?.slot).toBe('linux-x64-appimage');
    expect(pickInstaller(docs.platforms, 'freebsd')).toBeNull();
    expect(pickInstaller({ 'win-x64-portable': docs.platforms['win-x64-portable'] }, 'windows')).toBeNull();
  });

  it('distingue hashes reales de los pendientes', () => {
    expect(hasRealHash(docs.platforms['win-x64-exe'])).toBe(true);
    expect(hasRealHash(sheets.platforms['win-x64']!)).toBe(false);
  });

  it('construye la URL de GitHub Releases o, sin repositorio, la del CDN', () => {
    const f = docs.platforms['win-x64-exe'];
    expect(downloadUrl(catalog, docs, f)).toBe('https://github.com/Boxode/looma-docs/releases/download/v0.1.0/Looma.Docs_0.1.0_x64-setup.exe');
    expect(downloadUrl(catalog, { repo: null, tag: null }, f)).toBe(`https://cdn.getlooma.one/${f.path}`);
    expect(downloadUrl({ ...catalog, cdnBaseUrl: 'http://x' }, { repo: null, tag: null }, f)).toBeNull();
  });
});

describe('estado de cada app', () => {
  const at = (v: string): CatalogApp => ({ ...docs, version: v });
  it('próximamente tiene prioridad', () => expect(deriveAppState(sheets, undefined, 'windows').kind).toBe('coming-soon'));
  it('sin instalar', () => expect(deriveAppState(docs, { installed: false, version: null }, 'windows').kind).toBe('not-installed'));
  it('sin instalador para el sistema', () => expect(deriveAppState(docs, undefined, 'freebsd').kind).toBe('unsupported'));
  it('sin hash verificable no se ofrece', () => {
    const noHash: CatalogApp = { ...docs, platforms: { 'win-x64-exe': { ...docs.platforms['win-x64-exe'], sha256: 'PENDING_RELEASE_BUILD_HASH' } } };
    expect(deriveAppState(noHash, undefined, 'windows').kind).toBe('pending-build');
  });
  it('actualización disponible y al día', () => {
    expect(deriveAppState(at('0.2.0'), { installed: true, version: '0.1.0' }, 'windows')).toEqual({ kind: 'update-available', installedVersion: '0.1.0' });
    expect(deriveAppState(at('0.1.0'), { installed: true, version: '0.1.0' }, 'windows').kind).toBe('up-to-date');
  });
  it('instalada con versión desconocida cuenta como al día', () => {
    expect(deriveAppState(at('0.2.0'), { installed: true, version: null }, 'windows')).toEqual({ kind: 'up-to-date', installedVersion: null });
  });
});

describe('formato', () => {
  it('tamaños', () => {
    expect(formatBytes(5_578_816)).toBe('5.6 MB');
    expect(formatBytes(400_000)).toBe('400 kB');
    expect(formatBytes(0)).toBe('—');
  });
  it('antigüedad', () => {
    const now = 1_000_000_000_000;
    expect(formatAge(now - 10_000, now)).toBe('hace un momento');
    expect(formatAge(now - 5 * 60_000, now)).toBe('hace 5 min');
    expect(formatAge(now - 3 * 3_600_000, now)).toBe('hace 3 h');
  });
});
