const { VitePlugin } = require("@electron-forge/plugin-vite");

module.exports = {
  makers: [{ name: "@electron-forge/maker-zip", config: {} }],
  plugins: [
    new VitePlugin({
      build: [
        { entry: "src/main.ts", config: "vite.main.config.mjs" },
        { entry: "src/preload.ts", config: "vite.preload.config.mjs" },
      ],
      renderer: [{ name: "main_window", config: "vite.renderer.config.mjs" }],
    }),
  ],
};
