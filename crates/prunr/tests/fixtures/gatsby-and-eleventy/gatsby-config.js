module.exports = {
  plugins: [
    "gatsby-plugin-image",
    { resolve: "gatsby-source-filesystem", options: { path: "./content" } },
    "local-plugin",
  ],
};
