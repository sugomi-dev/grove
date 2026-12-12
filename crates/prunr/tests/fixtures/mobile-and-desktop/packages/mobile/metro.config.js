const { getDefaultConfig } = require("expo/metro-config");

const config = getDefaultConfig(__dirname);

module.exports = {
  ...config,
  transformer: { babelTransformerPath: require.resolve("react-native-svg-transformer") },
};
