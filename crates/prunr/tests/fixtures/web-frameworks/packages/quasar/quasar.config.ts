import { defineConfig } from "#q-app/wrappers";

export default defineConfig((ctx) => {
  return {
    boot: ["i18n", { path: "axios", server: false }],
    css: ["~@quasar/extras/roboto-font/roboto-font.css"],
    sourceFiles: { rootComponent: "src/Root.vue" },
  };
});
