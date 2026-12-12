export default {
  extends: ["stylelint-config-standard"],
  plugins: ["stylelint-order"],
  overrides: [{ files: ["**/*.scss"], customSyntax: "postcss-scss", plugins: ["stylelint-scss"] }],
};
