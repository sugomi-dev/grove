import { greeting } from "./messages";

self.addEventListener("install", () => console.log(greeting));
