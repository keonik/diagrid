// Cold-process timing of diagrid's treeView renderer against node Mermaid 13, at several sizes.
//   cargo build --release --example treeview_render
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node scripts/treeview_bench.mjs [sizes=10,200,2000,8000] [runs=7]
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const nodeDir = process.env.MERMAID_NODE_DIR;
const sizes = (process.argv[2] ?? '10,200,2000,8000').split(',').map(Number);
const runs = Number(process.argv[3] ?? 7);
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'tvbench-'));
const mermaidScript = path.join(tmp, 'm.mjs');
fs.writeFileSync(mermaidScript, `import fs from 'node:fs'; import { createRequire } from 'node:module';
const req = createRequire(${JSON.stringify(path.join(nodeDir, 'package.json'))});
const mermaid = (await import(req.resolve('mermaid13'))).default;
mermaid.initialize({ htmlLabels: false, maxTextSize: 9e7, deterministicIds: true });
const { svg } = await mermaid.render('d', fs.readFileSync(process.argv[2], 'utf8'));
fs.writeFileSync(process.argv[3], svg);
`);
const median = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
const time = (cmd, args) => {
  const t = process.hrtime.bigint();
  const r = spawnSync(cmd, args, { stdio: 'ignore' });
  if (r.status !== 0) return NaN;
  return Number(process.hrtime.bigint() - t) / 1e6;
};
function gen(n) {
  // a directory tree: dirs of 8 entries, 3 levels, with some annotations
  const lines = ['treeView-beta'];
  let k = 0;
  const walk = (depth) => {
    for (let i = 0; i < 8 && k < n; i++) {
      const dir = depth < 3 && i % 3 === 0;
      lines.push('  '.repeat(depth + 1) + (dir ? `dir${k}/` : `file${k}.ts${i === 5 ? ' :::highlight' : ''}${i === 4 ? ' ## note' : ''}`));
      k++;
      if (dir) walk(depth + 1);
    }
  };
  while (k < n) walk(0);
  return lines.join('\n') + '\n';
}
console.log('nodes | diagrid cold ms | mermaid 13 cold ms | speedup');
for (const n of sizes) {
  const f = path.join(tmp, `t${n}.mmd`);
  fs.writeFileSync(f, gen(n));
  const d = [], m = [];
  for (let i = 0; i < runs; i++) d.push(time(path.join(root, 'target/release/examples/treeview_render'), [f, path.join(tmp, 'd.svg')]));
  for (let i = 0; i < Math.min(runs, n > 2000 ? 3 : runs); i++) m.push(time('node', [mermaidScript, f, path.join(tmp, 'm.svg')]));
  console.log(`${n} | ${median(d).toFixed(1)} | ${median(m).toFixed(0)} | ${(median(m) / median(d)).toFixed(0)}x`);
}
