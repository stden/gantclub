import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

const outDir = process.env.BUILD_OUT_DIR || 'build';

export default defineConfig({
  server: { proxy: { '/api/member/': 'http://127.0.0.1:3842' } },
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: outDir,
        assets: outDir,
        fallback: '404.html',
      }),
      inlineStyleThreshold: Infinity,
    }),
  ],
});
