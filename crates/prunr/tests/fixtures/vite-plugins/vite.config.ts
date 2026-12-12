import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import Pages from "vite-plugin-pages";
import Layouts from "vite-plugin-vue-layouts-next";
import { VitePWA } from "vite-plugin-pwa";
import Icons from "unplugin-icons/vite";
import VueI18nPlugin from "@intlify/unplugin-vue-i18n/vite";
import laravel from "laravel-vite-plugin";

export default defineConfig({
  plugins: [
    vue(),
    Pages({ dirs: [{ dir: "src/views", baseRoute: "" }] }),
    Layouts(),
    VitePWA({ strategies: "injectManifest", srcDir: "src/pwa", filename: "sw.ts" }),
    Icons({ compiler: "vue3" }),
    VueI18nPlugin({}),
    laravel({ input: ["resources/js/app.ts"], ssr: "resources/js/ssr.ts" }),
  ],
});
