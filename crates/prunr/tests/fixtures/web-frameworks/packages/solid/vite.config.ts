import { defineConfig } from "vite";
import { solid } from "@solidjs/vite-plugin";

export default defineConfig({
  plugins: [
    solid({
      ssr: true,
      start: { middleware: "src/middleware.ts" },
      serverFunctions: { configure: "src/server-functions.ts" },
    }),
  ],
});
