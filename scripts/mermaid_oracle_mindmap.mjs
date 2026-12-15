// Dumps what Mermaid 13's own parser makes of every mindmap case, as the expected side of
// the mindmap conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_mindmap.mjs [out=tests/corpus/mindmap.json]
// Cases: Mermaid's conformance corpus (mindmap-*.json), its e2e fixtures, dev-diagrams and the
// docs' ```mermaid blocks (kept only when Mermaid detects a mindmap). With SOURCES_JSON (a
// JSON array of strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type}. `model` is `prepare(src).parse.model` with
// the AST ids (`ast`), `warnings` and the source `range`s of callbacks removed: they are offsets
// into the UTF-16 text, which a renderer has no use for.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

const KIND = new Set(['mindmap']);
const corpus = path.join(repo, 'packages/conformance/corpus');
const cases = []; // {id, source, always}
const walk = (dir, ext, out = []) => {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name === 'node_modules' || e.name.startsWith('.')) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, ext, out); else if (p.endsWith(ext)) out.push(p);
  }
  return out.sort();
};
if (process.env.SOURCES_JSON) {
  JSON.parse(fs.readFileSync(process.env.SOURCES_JSON, 'utf8')).forEach((source, i) => cases.push({ id: 'fuzz/' + i, source, always: true }));
} else {
  for (const f of ['mindmap-cases.json', 'mindmap-v12-specs.json'])
    for (const c of JSON.parse(fs.readFileSync(path.join(corpus, f), 'utf8'))) cases.push({ id: c.id, source: c.source, always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams/mindmap'), '.mmd'))
    cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams/mindmap'), f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/mindmap/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const f of walk(path.join(repo, 'dev-diagrams'), '.mmd'))
    cases.push({ id: 'dev/' + path.relative(path.join(repo, 'dev-diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const root of ['docs', 'packages/docs', 'v13/docs'])
    if (fs.existsSync(path.join(repo, root)))
      for (const f of walk(path.join(repo, root), '.md')) {
        const text = fs.readFileSync(f, 'utf8');
        let n = 0;
        for (const m of text.matchAll(/```mermaid[^\n]*\n([\s\S]*?)```/g))
          cases.push({ id: `doc/${path.relative(repo, f)}#${n++}`, source: m[1] });
      }
}

if (!process.env.SOURCES_JSON) {
  // Mermaid's default limits: 10,000 nodes, 100 levels, 50,000 characters of text
  const lim = [
    ['nodes 10000', 'mindmap\nr\n' + Array.from({ length: 9999 }, (_, i) => ` n${i}\n`).join('')],
    ['nodes 10001', 'mindmap\nr\n' + Array.from({ length: 10000 }, (_, i) => ` n${i}\n`).join('')],
    ['depth 100', 'mindmap\n' + Array.from({ length: 101 }, (_, i) => ' '.repeat(i) + 'n\n').join('')],
    ['depth 101', 'mindmap\n' + Array.from({ length: 102 }, (_, i) => ' '.repeat(i) + 'n\n').join('')],
    ['text 49999', 'mindmap\n r\n  ' + 'a'.repeat(49980)],
    ['text 50001', 'mindmap\n r\n  ' + 'a'.repeat(49990)],
  ];
  for (const [id, source] of lim) cases.push({ id: 'extra/limits ' + id, source, always: true });
}
const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'ast' || k === 'warnings' || k === 'range' ? undefined : v instanceof Map ? [...v] : v)));
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source)) continue;
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (KIND.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a mindmap: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (!c.always && !/^\s*(%%.*\n|\s)*mindmap/.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/mindmap.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
