import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Tauri 会在构建前执行 `npm run build`，产物写入 dist/ 并嵌入 exe。
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    chunkSizeWarningLimit: 2500,
  },
});
