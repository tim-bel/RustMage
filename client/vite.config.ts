import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  envPrefix: ['VITE_', 'TAURI_'],
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      '/api': {
        target: 'http://localhost:2060',
        changeOrigin: true,
      },
      '/ws': {
        target: 'ws://localhost:2060',
        ws: true,
      },
      '/bridge': {
        target: 'http://localhost:2061',
        changeOrigin: true,
        ws: true,
        rewrite: (p) => p.replace(/^\/bridge/, ''),
      },
    },
  },
  build: {
    target: 'esnext',
    outDir: 'dist',
    sourcemap: true,
  },
});
