module.exports = { entry: "./src/bundle", module: { rules: [{ use: "swc-loader" }, { loader: "builtin:swc-loader" }] } };
