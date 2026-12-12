const { themes } = require("prism-react-renderer");

module.exports = {
  title: "Site",
  presets: [["classic", { docs: { sidebarPath: "./sidebars.js" } }]],
  plugins: ["sass", "./src/plugins/analytics"],
  themeConfig: { prism: { theme: themes.github } },
};
