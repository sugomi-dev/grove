import * as lib from "./lib.js";
import "./registry.cjs";

console.log(lib.named);
register(lib);

function register(value) {
  return value;
}
