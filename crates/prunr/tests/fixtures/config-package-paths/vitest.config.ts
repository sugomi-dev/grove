import { defineConfig } from "vitest/config";
import { suites } from "./vitest.suites";

export default defineConfig(() => ({ test: { projects: suites() } }));
