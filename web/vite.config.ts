import { defineConfig } from 'vite';
import { viteSingleFile } from 'vite-plugin-singlefile';

export default defineConfig({
  root: __dirname,
  build: {
    outDir: '../build-web',
    emptyOutDir: true,
    assetsInlineLimit: 100 * 1024 * 1024,
    chunkSizeWarningLimit: 4096,
    target: 'es2020',
  },
  worker: { format: 'es' },
  plugins: [viteSingleFile({ useRecommendedBuildConfig: true })],
});
