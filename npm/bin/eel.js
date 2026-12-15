#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const bin = path.join(__dirname, process.platform === "win32" ? "eel.exe" : "eel");
const r = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
if (r.error) { console.error(`eel: could not run ${bin}: ${r.error.message}`); process.exit(1); }
process.exit(r.status ?? 1);
