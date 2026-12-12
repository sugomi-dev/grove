export default {
  include: ["tests/**/*.test.ts"],
  testEnvironment: "jsdom",
  setupFiles: ["./tests/setup.ts"],
  coverage: { provider: "v8" },
  resolve: { alias: { "@": "./src" } },
};
