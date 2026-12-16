#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const bin = path.join(__dirname, process.platform === "win32" ? "eel.exe" : "eel");
// bunx, and npm with --ignore-scripts, skip the postinstall that downloads the binary, so the first run does it.
// Its output goes to stderr: stdout is for eel's own.
if (!fs.existsSync(bin)) {
  const i = spawnSync(process.execPath, [path.join(__dirname, "..", "install.js")], { stdio: ["ignore", 2, 2] });
  if (i.status !== 0) process.exit(i.status ?? 1);
}
const r = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
if (r.error) { console.error(`eel: could not run ${bin}: ${r.error.message}`); process.exit(1); }
process.exit(r.status ?? 1);
