// Renders every accepted case of tests/corpus/treemap.json with Mermaid 13 and writes the boxes
// and texts it drew (rects of sections and leaves, their label/value texts with sizes and
// positions), for scripts/treemap_geometry.py to compare with diagrid's drawing.
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node scripts/treemap_geometry.mjs out.json
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const req = createRequire(path.join(process.env.MERMAID_NODE_DIR, 'package.json'));
const mermaid = (await import(req.resolve('mermaid13'))).default;
mermaid.initialize({ deterministicIds: true, maxTextSize: 900000, htmlLabels: false });
const corpus = JSON.parse(fs.readFileSync('tests/corpus/treemap.json', 'utf8'));
const out = {};
const attr = (s, k) => { const m = new RegExp(`\\b${k}="([^"]*)"`).exec(s); return m ? m[1] : null; };
for (const c of corpus) {
  if (!c.ok) continue;
  try {
    const { svg } = await mermaid.render('x' + Object.keys(out).length, c.source);
    const rects = [], texts = [];
    for (const m of svg.matchAll(/<rect ([^>]*)\/>/g)) {
      const cls = attr(m[1], 'class');
      if (cls && (cls.startsWith('treemapSection ') || cls === 'treemapLeaf'))
        rects.push([cls.startsWith('treemapSection') ? 'S' : 'L', ...['x', 'y', 'width', 'height'].map((k) => +attr(m[1], k))]);
    }
    for (const m of svg.matchAll(/<text ([^>]*)>(.*?)<\/text>/gs)) {
      const cls = attr(m[1], 'class');
      texts.push([cls, m[2].replace(/<[^>]+>/g, ' ').trim(), +attr(m[1], 'font-size'), +attr(m[1], 'x'), +attr(m[1], 'y')]);
    }
    out[c.id] = { rects, texts, viewBox: attr(svg.slice(0, 400), 'viewBox') };
  } catch (e) { out[c.id] = { error: String(e.message).slice(0, 100) }; }
}
fs.writeFileSync(process.argv[2], JSON.stringify(out));
console.error(Object.keys(out).length + ' rendered');
