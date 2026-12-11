#!/usr/bin/env node
// Launcher for the hippo binary installed by npm as an optional dependency
// (@thalius/hippo-<os>-<cpu>). No install scripts, no network, no dependencies.
"use strict";

const { spawnSync } = require("node:child_process");
const path = require("node:path");

const supported = ["darwin-arm64", "darwin-x64", "linux-x64", "linux-arm64"];
const platform = `${process.platform}-${process.arch}`;

if (!supported.includes(platform)) {
  console.error(`hippo: ${platform} is not supported yet (macOS and Linux on x64 or arm64).`);
  process.exit(1);
}

let binary;
try {
  const pkg = require.resolve(`@thalius/hippo-${platform}/package.json`);
  binary = path.join(path.dirname(pkg), "bin", "hippo");
} catch {
  console.error(
    `hippo: the package @thalius/hippo-${platform} is missing.\n` +
      "Reinstall without --no-optional / --omit=optional: npm install -g @thalius/hippo"
  );
  process.exit(1);
}

const result = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(`hippo: could not start ${binary}: ${result.error.message}`);
  process.exit(1);
}
if (result.signal) {
  process.kill(process.pid, result.signal);
}
process.exit(result.status ?? 1);
