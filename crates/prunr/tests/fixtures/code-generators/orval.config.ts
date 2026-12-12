import { defineConfig } from "orval";

export default defineConfig({
  petstore: {
    input: { target: "./petstore.yaml", override: { transformer: "./src/api/transformer.js" } },
    output: {
      target: "./src/gen/petstore.ts",
      override: { mutator: { path: "./src/api/mutator.ts", name: "customInstance" } },
    },
  },
});
