#!/usr/bin/env node

import { createRequire } from "node:module";
import { chmodSync } from "node:fs";
import { spawnSync } from "node:child_process";
import process from "node:process";

const platformPackages = {
  "darwin-arm64": "@diego22rct/tenets-darwin-arm64",
  "darwin-x64": "@diego22rct/tenets-darwin-x64",
  "linux-arm64": "@diego22rct/tenets-linux-arm64",
  "linux-x64": "@diego22rct/tenets-linux-x64",
  "win32-arm64": "@diego22rct/tenets-win32-arm64",
  "win32-x64": "@diego22rct/tenets-win32-x64",
};

const key = `${process.platform}-${process.arch}`;
const packageName = platformPackages[key];
if (!packageName) {
  console.error(`tenets: no native binary is published for ${key}`);
  process.exit(1);
}

const require = createRequire(import.meta.url);
let binaryPath;
try {
  binaryPath = require.resolve(`${packageName}/binary`);
} catch {
  console.error(
    `tenets: the native package ${packageName} is missing; reinstall @diego22rct/tenets for ${key}`,
  );
  process.exit(1);
}

if (process.platform !== "win32") {
  try {
    chmodSync(binaryPath, 0o755);
  } catch (error) {
    console.error(
      `tenets: could not make native binary executable: ${error.message}`,
    );
    process.exit(1);
  }
}

const result = spawnSync(binaryPath, process.argv.slice(2), {
  stdio: "inherit",
});
if (result.error) {
  console.error(
    `tenets: could not start native binary: ${result.error.message}`,
  );
  process.exit(1);
}
process.exit(result.status ?? 1);
