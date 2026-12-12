import { Config } from "@stencil/core";
import { sass } from "@stencil/sass";

export const config: Config = {
  namespace: "app",
  globalScript: "src/global/app.ts",
  plugins: [sass()],
  outputTargets: [{ type: "www" }],
};
