import { defineConfig } from 'vitest/config';
import path from 'path';
import fs from 'node:fs';

const appVersion: string = JSON.parse(fs.readFileSync(path.resolve(import.meta.dirname, './src-tauri/tauri.conf.json'), 'utf8')).version;

export default defineConfig({
  define: { __APP_VERSION__: JSON.stringify(appVersion) },
  resolve: { alias: { '@': path.resolve(import.meta.dirname, './src') } },
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts', 'tests/**/*.test.tsx'],
    testTimeout: 30_000,
    coverage: { provider: 'v8', include: ['src/services/**', 'src/store/**'], reporter: ['text-summary', 'lcov'] },
  },
});
