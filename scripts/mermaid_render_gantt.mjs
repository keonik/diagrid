// Renders every gantt case of tests/corpus/gantt.json that Mermaid 13 parses, with Mermaid 13, at a
// fixed instant and in UTC, and keeps the SVG (or the error): the expected side of
// tests/render_gantt_diff.rs, which compares geometry, not colours. Needs a Mermaid 13 install:
//   TZ=UTC MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node scripts/mermaid_render_gantt.mjs [in=tests/corpus/gantt.json] [out=tests/corpus/gantt-render.json]
// With SOURCES_JSON (a JSON array of strings) it renders just those (differential fuzzing).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

if (new Date(2024, 0, 1).getTimezoneOffset() !== 0) { console.error('run with TZ=UTC'); process.exit(2); }
const req = createRequire(path.join(process.env.MERMAID_NODE_DIR, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
export const NOW = Date.UTC(2024, 5, 15, 12, 0, 0);
const cases = process.env.SOURCES_JSON
  ? JSON.parse(fs.readFileSync(process.env.SOURCES_JSON, 'utf8')).map((source, i) => ({ id: 'fuzz/' + i, source, ok: true }))
  : JSON.parse(fs.readFileSync(process.argv[2] || 'tests/corpus/gantt.json', 'utf8'));
const out = [];
for (const c of cases) {
  if (!c.ok) continue;
  let r;
  try {
    const res = await mermaid.render('x', c.source, { now: NOW });
    r = { svg: res.svg };
  } catch (e) {
    r = { error: String((e && e.message) || e).split('\n')[0].slice(0, 200) };
  }
  out.push({ id: c.id, source: c.source, ...r });
}
fs.writeFileSync(process.argv[3] || 'tests/corpus/gantt-render.json', JSON.stringify(out));
console.error(`${out.length} rendered: ${out.filter((x) => x.svg).length} drawn, ${out.filter((x) => x.error).length} errors`);
