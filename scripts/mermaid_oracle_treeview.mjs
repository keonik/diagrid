// Dumps what Mermaid 13's own parser makes of every treeView-beta case, as the expected side of
// the treeView conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_treeview.mjs [out=tests/corpus/treeview.json]
// Cases: Mermaid's conformance corpus (treeView-cases, treeView-v12-specs, treeView-recovery),
// its e2e fixtures (e2e/diagrams/tree-view and every other .mmd Mermaid detects as a treeView),
// dev-diagrams and the docs' ```mermaid blocks. With SOURCES_JSON (a JSON array of strings) it
// dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type}. `model` is `prepare(src).parse.model` with
// the AST ids (`astId`, `titleAstId`), source `range`s, `warnings`, the flat `nodes` list (the same nodes as
// `roots`, depth first) and `glyphIcons` (which icons an icons extension would load) removed.
// A recovery case also carries `recovery: {errors, keeps}`: what Mermaid's recovering parser
// (not `prepare`, which rejects any error) reports; diagrid stops at the first error, so only
// the accept/reject decision is compared.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

const TYPE = new Set(['treeView']);
const corpus = path.join(repo, 'packages/conformance/corpus');
const cases = []; // {id, source, always, recovery}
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
  for (const f of ['treeView-cases.json', 'treeView-v12-specs.json', 'treeView-recovery.json'])
    for (const c of JSON.parse(fs.readFileSync(path.join(corpus, f), 'utf8')))
      cases.push({ id: c.id, source: c.source, always: true, recovery: c.errors ? { errors: c.errors, keeps: c.keeps } : undefined });
  const tv = path.join(repo, 'e2e/diagrams/tree-view');
  if (fs.existsSync(tv))
    for (const f of walk(tv, '.mmd')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/tree-view/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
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

const DROP = new Set(['astId', 'titleAstId', 'range', 'warnings', 'nodes', 'glyphIcons']);
const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (DROP.has(k) ? undefined : v instanceof Map ? [...v] : v)));
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source)) continue;
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (TYPE.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a treeView diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (!c.always && !/^\s*(%%.*\n|\s)*treeView-beta/.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r, ...(c.recovery ? { recovery: c.recovery } : {}) });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/treeview.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
