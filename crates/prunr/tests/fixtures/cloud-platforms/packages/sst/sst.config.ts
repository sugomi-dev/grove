/// <reference path="./.sst/platform/config.d.ts" />
export default $config({
  app(input) {
    return { name: "app", home: "aws" };
  },
  async run() {
    await import("./infra/api");
    new sst.aws.Function("Hello", { handler: "src/hello.handler" });
  },
});
