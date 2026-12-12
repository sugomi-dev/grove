module.exports = function (config) {
  config.set({
    basePath: "test",
    frameworks: ["jasmine"],
    files: ["karma/**/*.spec.js", { pattern: "karma/fixtures/*.js", included: false }],
    exclude: ["karma/skip/**"],
    plugins: ["karma-jasmine", "karma-chrome-launcher"],
  });
};
