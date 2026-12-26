import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";

// Two entry points: the main window and the floating wheel window. Tauri uses ui/dist as frontendDist.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5177, strictPort: true, fs: { allow: [".."] } }, // the mock in lib/mock.ts imports ../docs/examples
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, "index.html"),
        halo: resolve(import.meta.dirname, "halo.html"),
      },
    },
  },
});
