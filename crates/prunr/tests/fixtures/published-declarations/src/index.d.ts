export * from "./mixins";
export * from "../build/generated";
import { mix } from "./mixins";
import { connect as self } from "./index";
export declare function connect(): void;
export declare const again: typeof self & typeof mix;
