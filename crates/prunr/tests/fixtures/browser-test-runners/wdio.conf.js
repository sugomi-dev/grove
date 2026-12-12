exports.config = {
  specs: ["./test/specs/**/*.js"],
  framework: "mocha",
  reporters: ["spec", ["allure", { outputDir: "allure" }]],
  services: ["chromedriver"],
};
