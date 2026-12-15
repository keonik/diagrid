// Downloads the eel binary for this platform from the GitHub release that matches this package's version.
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const https = require("node:https");
const path = require("node:path");
const { version } = require("./package.json");

const targets = {
  "linux-x64": "linux-x64", "linux-arm64": "linux-arm64",
  "darwin-arm64": "macos-arm64", "darwin-x64": "macos-x64", "win32-x64": "windows-x64",
};
const name = targets[`${process.platform}-${process.arch}`];
if (!name) {
  console.error(`eel: no prebuilt binary for ${process.platform}-${process.arch}; build from source with cargo install eel`);
  process.exit(1);
}
const url = `https://github.com/keonik/eel/releases/download/v${version}/eel-v${version}-${name}.tar.gz`;
const dir = path.join(__dirname, "bin");
const tmp = path.join(dir, "eel.tar.gz");

function get(u, done, hops = 0) {
  https.get(u, { headers: { "user-agent": "eel-npm-install" } }, (res) => {
    if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && hops < 5) return get(res.headers.location, done, hops + 1);
    if (res.statusCode !== 200) { console.error(`eel: download failed (${res.statusCode}) ${u}`); process.exit(1); }
    res.pipe(fs.createWriteStream(tmp)).on("finish", done);
  }).on("error", (e) => { console.error(`eel: ${e.message}`); process.exit(1); });
}

fs.mkdirSync(dir, { recursive: true });
get(url, () => {
  execFileSync("tar", ["xzf", tmp, "-C", dir, process.platform === "win32" ? "eel.exe" : "eel"]);
  fs.unlinkSync(tmp);
  if (process.platform !== "win32") fs.chmodSync(path.join(dir, "eel"), 0o755);
});
