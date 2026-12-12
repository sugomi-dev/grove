// Built by a function at runtime: the setup file is named through its package.
export function suites() {
  return [{ test: { setupFiles: ["@app/kit/setup.ts"] } }];
}
