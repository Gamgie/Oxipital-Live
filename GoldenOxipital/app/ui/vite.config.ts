import { svelte } from '@sveltejs/vite-plugin-svelte';
import { env } from 'node:process';
import { defineConfig } from 'vite';

// The Rust build (golden_codegen_support::ui_bundle) passes GC_UI_OUT_DIR
export default defineConfig({
	base: './',
	plugins: [svelte()],
	build: { outDir: env.GC_UI_OUT_DIR ?? 'build', emptyOutDir: true, chunkSizeWarningLimit: 8000 },
	server: { fs: { allow: ['../..'] } }
});
