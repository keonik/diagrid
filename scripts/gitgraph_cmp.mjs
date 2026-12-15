// Side-by-side check of a gitGraph against Mermaid 13: renders `in.mmd` with Mermaid (via
// the flattened SVG the other comparison scripts use) and with diagrid's gitGraph renderer, and
// writes <out>.mermaid.png, <out>.diagrid.png and <out>.diagrid.svg.
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13 and flatten.mjs> \
//     node scripts/gitgraph_cmp.mjs in.mmd out-base [theme=default]
// Needs `cargo build --release --example gitgraph_render`.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { pathToFileURL, fileURLToPath } from 'node:url';

const nodeDir = process.env.MERMAID_NODE_DIR;
if (!nodeDir) { console.error('set MERMAID_NODE_DIR'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const m = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
const { Resvg } = await import(req.resolve('@resvg/resvg-js'));
const { flattenSvg } = await import(pathToFileURL(path.join(nodeDir, 'flatten.mjs')).href);
const [, , src, outBase, theme = 'default'] = process.argv;
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const font = { fontFiles: [path.join(root, 'assets/Arimo.ttf')], loadSystemFonts: false, defaultFontFamily: 'Arimo' };
const text = fs.readFileSync(src, 'utf8');
m.initialize({ theme, maxTextSize: 1e9, htmlLabels: false });
try {
  const r = await m.render('x', text);
  const flat = flattenSvg(r.svg);
  fs.writeFileSync(outBase + '.mermaid.svg', flat.svg ?? flat);
  fs.writeFileSync(outBase + '.mermaid.png', new Resvg(flat.svg ?? flat, { fitTo: { mode: 'zoom', value: 1.3 }, font }).render().asPng());
} catch (e) { console.error('mermaid failed:', String(e.message).split('\n')[0]); }
execFileSync(path.join(root, 'target/release/examples/gitgraph_render'), [src, outBase + '.diagrid.svg', '--theme', theme], { stdio: 'inherit' });
fs.writeFileSync(outBase + '.diagrid.png', new Resvg(fs.readFileSync(outBase + '.diagrid.svg', 'utf8'), { fitTo: { mode: 'zoom', value: 1.3 }, font }).render().asPng());
