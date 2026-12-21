import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import path from 'path';
import fs from 'node:fs';

// La versión de la app se toma de src-tauri/tauri.conf.json (única fuente de verdad).
const appVersion: string = JSON.parse(fs.readFileSync(path.resolve(import.meta.dirname, './src-tauri/tauri.conf.json'), 'utf8')).version;

// https://vitejs.dev/config/
export default defineConfig({
  base: './',
  plugins: [react(), tailwindcss()],
  define: { __APP_VERSION__: JSON.stringify(appVersion) },
  resolve: { alias: { '@': path.resolve(import.meta.dirname, './src') } },
  build: {
    // App de escritorio: los archivos se cargan desde disco, no por red.
    chunkSizeWarningLimit: 1000,
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: 'vendor-react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/, priority: 30 },
            { name: 'vendor-tauri', test: /node_modules[\\/]@tauri-apps[\\/]/, priority: 15 },
            { name: 'vendor', test: /node_modules[\\/]/, priority: 5 },
          ],
        },
      },
    },
  },
  clearScreen: false,
  server: {
    port: 5174,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
});
