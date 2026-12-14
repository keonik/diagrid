// Times Mermaid 13's own flowchart parse (`prepare()`: preprocess, lex, parse, build the model)
// on the texts `cargo run --release --example bench_flowchart -- --write DIR` saves.
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node scripts/bench_flowchart_mermaid.mjs DIR
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const dir = process.argv[2];
if (!nodeDir || !dir) { console.error('usage: MERMAID_NODE_DIR=… node scripts/bench_flowchart_mermaid.mjs DIR'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
// the generated texts are over Mermaid's default limits (50,000 characters, 5,000 edges)
mermaid.initialize({ maxTextSize: 1e9, maxEdges: 1e7 });

const files = fs.readdirSync(dir).filter((f) => f.endsWith('.mmd')).sort((a, b) => a.length - b.length || a.localeCompare(b));
console.log(`${'file'.padStart(14)} ${'bytes'.padStart(10)} ${'vertices'.padStart(9)} ${'edges'.padStart(9)} ${'reps'.padStart(6)} ${'mean prepare'.padStart(14)}`);
for (const f of files) {
  const src = fs.readFileSync(path.join(dir, f), 'utf8');
  let model;
  // a comment line that changes each time, so a cached result cannot answer
  const run = (i) => mermaid.prepare(src + `\n%% run ${i}`);
  for (let i = 0; i < 3; i++) model = (await run(-i - 1)).parse.model;
  const t0 = performance.now();
  let reps = 0;
  while (performance.now() - t0 < 3000 && reps < 2000) { await run(reps); reps++; }
  const mean = (performance.now() - t0) / reps;
  console.log(`${f.padStart(14)} ${String(src.length).padStart(10)} ${String(model.vertices.length).padStart(9)} ${String(model.edges.length).padStart(9)} ${String(reps).padStart(6)} ${(mean < 1 ? (mean * 1000).toFixed(1) + ' us' : mean.toFixed(2) + ' ms').padStart(14)}`);
}
