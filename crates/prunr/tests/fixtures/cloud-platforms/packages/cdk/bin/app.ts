import { App } from "aws-cdk-lib";
import { ApiStack } from "../lib/api-stack";

new ApiStack(new App(), "Api");
