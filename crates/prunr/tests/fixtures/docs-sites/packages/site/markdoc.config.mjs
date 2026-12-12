import { defineMarkdocConfig, component } from "@astrojs/markdoc/config";

export default defineMarkdocConfig({
  tags: { aside: { render: component("./src/components/Aside.astro") } },
});
