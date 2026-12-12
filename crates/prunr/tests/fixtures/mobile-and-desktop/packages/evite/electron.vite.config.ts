import { defineConfig } from "electron-vite";

export default defineConfig({
  main: { build: { rollupOptions: { input: { index: "src/main/app.ts" } } } },
  preload: {},
  renderer: {},
});
