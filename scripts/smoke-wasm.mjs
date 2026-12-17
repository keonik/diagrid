// Smoke test for the wasm package: node scripts/smoke-wasm.mjs [pkg-dir]
import { createRequire } from "node:module";
import assert from "node:assert/strict";
import path from "node:path";
const require = createRequire(import.meta.url);
const eel = require(path.resolve(process.argv[2] ?? "pkg", "eel.js"));

const flow = "flowchart LR\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Done]\n";
const er = "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  CUSTOMER { int id PK }\n";

for (const [name, src] of [["flowchart", flow], ["er", er]]) {
  const svg = eel.render_svg(src, "paper");
  assert.match(svg, /^<svg/, `${name}: svg`);
  assert.match(eel.render_svg(src, "dark"), /^<svg/);
  assert.match(eel.to_excalidraw(src), /"elements"/, `${name}: excalidraw`);
  assert.match(eel.to_excalidraw_svg(src, ""), /^<svg/, `${name}: excalidraw.svg`);
}
assert.throws(() => eel.render_svg("erDiagram\n A ||--o{ B\n ???", ""), /line|parse|expected/i);
assert.throws(() => eel.render_svg(flow, "nope"), /unknown theme/);
console.log("wasm smoke test ok");
