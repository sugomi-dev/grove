#!/usr/bin/env node
// Runs the prunr binary of this platform, from the package of the platform among the optional
// dependencies: @prunr/<platform> for @prunr/prunr, @sugomi-js/prunr-<platform> for
// @sugomi-js/prunr.
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");

const platform = `${process.platform}-${process.arch}`;
const executable = process.platform === "win32" ? "prunr.exe" : "prunr";

function fail(message) {
  console.error(`prunr: ${message}`);
  process.exit(2);
}

const { optionalDependencies } = require("../package.json");
const platformPackage = Object.keys(optionalDependencies).find(
  (name) => name.endsWith(`/${platform}`) || name.endsWith(`-${platform}`),
);

let binary;
try {
  binary = require.resolve(`${platformPackage}/${executable}`);
} catch {
  fail(
    `no binary for ${platform}. Supported: linux-x64, linux-arm64, darwin-x64, darwin-arm64, ` +
      "win32-x64. If yours is one of them, reinstall without --omit=optional.",
  );
}

try {
  fs.accessSync(binary, fs.constants.X_OK);
} catch {
  fs.chmodSync(binary, 0o755);
}

const result = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  fail(result.error.message);
}
process.exit(result.status ?? 1);
