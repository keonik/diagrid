// Renders every sankey case Mermaid 13 accepts (tests/corpus/sankey.json) with Mermaid itself and
// records where it put each node and link, for tests/layout_sankey.rs: node [x, y, width, height]
// and link [y0, y1, stroke-width] in model order, as the SVG writes them (two decimals).
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node scripts/mermaid_layout_sankey.mjs [out=tests/corpus/sankey-layout.json]
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
if (!nodeDir) { console.error('set MERMAID_NODE_DIR'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
mermaid.initialize({ deterministicIds: true, htmlLabels: false, logLevel: 'fatal', maxTextSize: 9e7 });
// with SOURCES_JSON (a JSON array of strings) it lays out just those (random graphs, see scripts/fuzz_layout_sankey.sh)
const corpus = process.env.SOURCES_JSON
  ? JSON.parse(fs.readFileSync(process.env.SOURCES_JSON, 'utf8')).map((source, i) => ({ id: 'rand/' + i, source, ok: true, model: { nodes: null, links: null } }))
  : JSON.parse(fs.readFileSync('tests/corpus/sankey.json', 'utf8'));
const out = [];
let n = 0;
for (const c of corpus) {
  if (!c.ok) continue;
  let svg;
  try { svg = (await mermaid.render('s' + n++, c.source)).svg; } catch (e) { continue; }
  const nodes = [...svg.matchAll(/<g class="node"[^>]*transform="translate\(([-\d.e]+),([-\d.e]+)\)"><rect width="([-\d.e]+)" height="([-\d.e]+)"/g)].map((m) => m.slice(1, 5).map(Number));
  const links = [...svg.matchAll(/<path d="M([-\d.e]+),([-\d.e]+)C[-\d.e]+,[-\d.e]+ [-\d.e]+,([-\d.e]+) ([-\d.e]+),[-\d.e]+"[^>]*stroke-width="([-\d.e]+)"/g)].map((m) => [Number(m[2]), Number(m[3]), Number(m[5])]);
  if (c.model.nodes && (nodes.length !== c.model.nodes.length || links.length !== c.model.links.length)) continue;
  out.push({ id: c.id, source: c.source, nodes, links });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/sankey-layout.json', JSON.stringify(out));
console.error(`${out.length} laid-out cases`);
