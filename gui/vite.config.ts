import { defineConfig } from "vite";

// The Tauri app embeds gui/dist (tauri.conf.json `build.frontendDist`); `npm run build` produces it.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022", sourcemap: false },
});
