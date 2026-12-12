import { build } from "esbuild";

await build({ entryPoints: ["src/esbuild-entry.ts"], bundle: true, outdir: "dist" });
