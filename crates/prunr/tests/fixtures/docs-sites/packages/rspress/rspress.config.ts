import { defineConfig } from "@rspress/core";

export default defineConfig({
  root: "site",
  globalUIComponents: ["./src/Banner.tsx"],
  markdown: { globalComponents: ["./src/Tip.tsx"] },
});
