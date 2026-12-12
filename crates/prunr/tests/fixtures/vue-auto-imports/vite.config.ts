import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import VueRouter from "unplugin-vue-router/vite";
import AutoImport from "unplugin-auto-import/vite";
import Components from "unplugin-vue-components/vite";
import Markdown from "unplugin-vue-markdown/vite";

export default defineConfig({
  plugins: [
    VueRouter({ extensions: [".vue", ".md"] }),
    vue({ include: [/\.vue$/, /\.md$/] }),
    Markdown({}),
    AutoImport({ imports: ["vue"], dirs: ["src/composables"], dts: true }),
    Components({ dts: true }),
  ],
});
