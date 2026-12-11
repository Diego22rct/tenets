#!/usr/bin/env node

import {
  chmod,
  cp,
  copyFile,
  mkdir,
  readFile,
  writeFile,
} from "node:fs/promises";
import { resolve, join } from "node:path";
import process from "node:process";

const targets = {
  "darwin-arm64": { os: "darwin", cpu: "arm64", binary: "tenets" },
  "darwin-x64": { os: "darwin", cpu: "x64", binary: "tenets" },
  "linux-arm64": { os: "linux", cpu: "arm64", binary: "tenets" },
  "linux-x64": { os: "linux", cpu: "x64", binary: "tenets" },
  "win32-arm64": { os: "win32", cpu: "arm64", binary: "tenets.exe" },
  "win32-x64": { os: "win32", cpu: "x64", binary: "tenets.exe" },
};

function argumentsFrom(argv) {
  const result = {};
  for (let i = 0; i < argv.length; i += 2) {
    result[argv[i]?.replace(/^--/, "")] = argv[i + 1];
  }
  return result;
}

const args = argumentsFrom(process.argv.slice(2));
const version = args.version?.replace(/^v/, "");
if (!version || !args.artifacts || !args.out) {
  throw new Error(
    "usage: stage-rust-npm-release.mjs --version <version> --artifacts <dir> --out <dir>",
  );
}

const repo = resolve(import.meta.dirname, "..");
const artifacts = resolve(args.artifacts);
const out = resolve(args.out);
const rootOut = join(out, "root");
const platformsOut = join(out, "platforms");
await mkdir(rootOut, { recursive: true });
await mkdir(platformsOut, { recursive: true });

for (const [target, metadata] of Object.entries(targets)) {
  const packageName = `@diego22rct/tenets-${target}`;
  const sourceBinary = join(artifacts, target, metadata.binary);
  const packageDir = join(platformsOut, target);
  await mkdir(packageDir, { recursive: true });
  const stagedBinary = join(packageDir, metadata.binary);
  await copyFile(sourceBinary, stagedBinary);
  if (metadata.os !== "win32") await chmod(stagedBinary, 0o755);
  await writeFile(
    join(packageDir, "package.json"),
    `${JSON.stringify(
      {
        name: packageName,
        version,
        description: `Native tenets CLI binary for ${target}`,
        license: "MIT",
        repository: {
          type: "git",
          url: "git+https://github.com/Diego22rct/tenets.git",
        },
        os: [metadata.os],
        cpu: [metadata.cpu],
        files: [metadata.binary],
        exports: { "./binary": `./${metadata.binary}` },
      },
      null,
      2,
    )}\n`,
  );
}

const sourceManifest = JSON.parse(
  await readFile(join(repo, "package.json"), "utf8"),
);
const optionalDependencies = Object.fromEntries(
  Object.keys(targets).map((target) => [
    `@diego22rct/tenets-${target}`,
    version,
  ]),
);
const rootManifest = {
  ...sourceManifest,
  version,
  description:
    "Polyglot static analysis CLI for TypeScript, JavaScript, Python, and Go",
  bin: { tenets: "bin/tenets.js" },
  files: ["bin/tenets.js", "dist", "README.md", "LICENSE"],
  optionalDependencies,
};
delete rootManifest.scripts;
delete rootManifest.devDependencies;
delete rootManifest.private;
await writeFile(
  join(rootOut, "package.json"),
  `${JSON.stringify(rootManifest, null, 2)}\n`,
);
await mkdir(join(rootOut, "bin"), { recursive: true });
await copyFile(join(repo, "bin/tenets.js"), join(rootOut, "bin/tenets.js"));
await cp(join(repo, "dist"), join(rootOut, "dist"), { recursive: true });
await copyFile(join(repo, "README.md"), join(rootOut, "README.md"));
await copyFile(join(repo, "LICENSE"), join(rootOut, "LICENSE"));
