import { defineConfig } from 'vitest/config';
import vue from '@vitejs/plugin-vue';
import { fileURLToPath } from 'node:url';

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/.tools/**', '**/artifacts/**', '**/.build-tmp/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    target: 'es2022',
    sourcemap: false,
    rolldownOptions: {
      input: {
        main: fileURLToPath(new URL('./index.html', import.meta.url)),
        capsule: fileURLToPath(new URL('./capsule.html', import.meta.url)),
        widgetLock: fileURLToPath(new URL('./widget-lock.html', import.meta.url)),
      },
    },
  },
  test: { environment: 'node', include: ['tests/**/*.test.ts'], clearMocks: true },
});
