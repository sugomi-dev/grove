import { defineConfig } from "vite";
import filesystemRouting from "filesystem-routing/vite";

export default defineConfig({
  plugins: [filesystemRouting({ dir: "src/views", extensions: ["tsx"] })],
});
