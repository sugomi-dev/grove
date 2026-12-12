import { defineConfig } from "astro/config";
import db from "@astrojs/db";
import markdoc from "@astrojs/markdoc";
import starlight from "@astrojs/starlight";

export default defineConfig({
  integrations: [
    db(),
    markdoc(),
    starlight({
      title: "Docs",
      customCss: ["@fontsource/inter", "./src/styles/custom.css"],
      components: { Head: "./src/components/Head.astro" },
    }),
  ],
});
