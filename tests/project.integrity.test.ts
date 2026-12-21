import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { SUITE_APP_IDS } from '@/config/app';

const root = path.resolve(import.meta.dirname, '..');
const read = (p: string) => fs.readFileSync(path.join(root, p), 'utf8');

describe('coherencia del proyecto', () => {
  it('la versión es idéntica en tauri.conf.json, package.json y Cargo.toml', () => {
    const tauri = JSON.parse(read('src-tauri/tauri.conf.json')).version;
    const pkg = JSON.parse(read('package.json')).version;
    const cargo = /^version = "(.*)"$/m.exec(read('src-tauri/Cargo.toml'))?.[1];
    expect(pkg).toBe(tauri);
    expect(cargo).toBe(tauri);
  });

  it('la lista de apps de la suite coincide entre TypeScript y Rust', () => {
    const rust = /SUITE_APP_IDS: \[&str; \d+\] = \[([^\]]*)\]/.exec(read('src-tauri/src/commands/deep_link.rs'))?.[1] ?? '';
    const ids = [...rust.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
    expect(ids).toEqual([...SUITE_APP_IDS]);
  });

  it('el esquema looma:// está registrado en la configuración de Tauri', () => {
    const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
    expect(conf.plugins['deep-link'].desktop.schemes).toEqual(['looma']);
  });
});

describe('GitHub Actions workflows', () => {
  const release = read('.github/workflows/release.yml');
  const ci = read('.github/workflows/ci.yml');

  it('la compilación solo corre si pasan las pruebas', () => {
    expect(release).toMatch(/^\s{2}tests:/m);
    expect(release).toMatch(/uses:\s*\.\/\.github\/workflows\/ci\.yml/);
    expect(release).toMatch(/needs:\s*\[?[^\n]*tests/);
  });

  it('permisos mínimos y acciones fijadas a una versión mayor', () => {
    expect(release).toMatch(/permissions:\s*\n\s+contents:\s*write/);
    expect(ci).toMatch(/permissions:\s*\n\s+contents:\s*read/);
    for (const text of [release, ci]) {
      for (const m of text.matchAll(/uses:\s*([^\s@]+)@(\S+)/g)) expect(m[2], m[1]).toMatch(/^(v\d+|stable|[0-9a-f]{40})$/);
    }
  });

  it('el CI se puede llamar desde la publicación y corre en pull requests', () => {
    expect(ci).toMatch(/workflow_call:/);
    expect(ci).toMatch(/pull_request:/);
  });

  it('las etiquetas de versión deben coincidir con la versión de la app', () => {
    expect(release).toMatch(/tauri\.conf\.json/);
    expect(release).toMatch(/no coincide con la versión/);
  });

  it('solo se inyectan valores públicos (variables, no secretos) en la compilación', () => {
    expect(release).toMatch(/VITE_SUPABASE_URL:\s*\$\{\{\s*vars\.VITE_SUPABASE_URL\s*\}\}/);
    expect(release).toMatch(/VITE_SUPABASE_PUBLISHABLE_KEY:\s*\$\{\{\s*vars\.VITE_SUPABASE_PUBLISHABLE_KEY\s*\}\}/);
    expect(release).not.toMatch(/service_role/i);
  });

  it('cada script usado por los flujos existe', () => {
    for (const text of [release, ci]) {
      for (const m of text.matchAll(/node (?:\.\.\/)?(scripts\/[\w.-]+\.mjs)/g)) {
        expect(fs.existsSync(path.join(root, m[1])), m[1]).toBe(true);
      }
    }
  });

  it('cada archivo de pruebas nombrado en el CI existe', () => {
    for (const m of ci.matchAll(/tests\/[\w.-]+\.test\.ts/g)) {
      expect(fs.existsSync(path.join(root, m[0])), m[0]).toBe(true);
    }
  });

  it('hay notas escritas a mano para la versión actual', () => {
    const version = JSON.parse(read('src-tauri/tauri.conf.json')).version;
    expect(fs.existsSync(path.join(root, `.github/release-notes/v${version}.md`))).toBe(true);
  });
});

describe('seguridad estática', () => {
  const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
  const csp: string = conf.app.security.csp;

  it('la CSP no permite eval ni scripts remotos y limita la red', () => {
    expect(csp).not.toMatch(/unsafe-eval|wasm-unsafe-eval/);
    expect(csp).toMatch(/script-src 'self'(;|$)/);
    expect(csp).toContain("object-src 'none'");
    expect(csp).toContain("frame-ancestors 'none'");
    expect(csp).not.toMatch(/connect-src[^;]*\shttps:(\s|;|$)/); // nada de «https:» a secas
  });

  it('las capacidades no usan comodines', () => {
    const cap = JSON.parse(read('src-tauri/capabilities/default.json'));
    for (const p of cap.permissions as string[]) expect(p).not.toMatch(/\*|:allow-all$/);
    expect(cap.windows).toEqual(['main']);
  });

  it('no hay claves secretas en el repositorio', () => {
    for (const f of ['.env.example', 'src/config/app.ts']) {
      expect(read(f)).not.toMatch(/service_role\s*[:=]\s*\S{20,}|sk-[A-Za-z0-9]{20,}/);
    }
  });
});
