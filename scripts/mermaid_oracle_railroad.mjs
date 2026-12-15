// Dumps what Mermaid 13's own parsers make of every railroad diagram case (the four notations:
// railroad-beta, railroad-ebnf-beta, railroad-abnf-beta, railroad-peg-beta), as the expected side
// of the railroad conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_railroad.mjs [out=tests/corpus/railroad.json]
// Cases: Mermaid's conformance corpus (railroad-cases.json, railroad-v12-specs.json and the
// recovery set railroad-recovery.json), its e2e fixtures, dev-diagrams and the docs' ```mermaid
// blocks (kept only when Mermaid detects a railroad diagram). With SOURCES_JSON (a JSON array of
// strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type, errors, keeps?}. `model` is
// `prepare(src).parse.model` without the source `range`s and the `warnings`. A rejected text has
// `errors`: [code, line] of every error diagnostic Mermaid's recovering parser reports, in order.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

const TYPES = new Set(['railroad', 'railroadEbnf', 'railroadAbnf', 'railroadPeg']);
const corpus = path.join(repo, 'packages/conformance/corpus');
const cases = []; // {id, source, always, keeps}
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
  for (const f of ['railroad-cases.json', 'railroad-v12-specs.json', 'railroad-recovery.json'])
    for (const c of JSON.parse(fs.readFileSync(path.join(corpus, f), 'utf8'))) cases.push({ id: c.id, source: c.source, always: true, keeps: c.keeps });
  for (const f of walk(path.join(repo, 'e2e/diagrams/railroad'), '.mmd'))
    cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/railroad/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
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

const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'ast' || k === 'warnings' || k === 'range' ? undefined : v instanceof Map ? [...v] : v)));
// 1-based line of a source offset, as the parser kit's LineIndex counts: LF, CRLF and CR end a line
const lineOf = (src, at) => {
  let line = 1;
  for (let i = 0; i < src.length && i < at; i++) {
    const c = src.charCodeAt(i);
    if (c === 13 && src.charCodeAt(i + 1) === 10) { if (i + 1 < at) { line++; i++; } else break; }
    else if (c === 10 || c === 13) line++;
  }
  return line;
};
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source)) continue;
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (TYPES.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a railroad diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (Array.isArray(e && e.diagnostics))
      r.errors = e.diagnostics.filter((d) => d.severity === 'error').map((d) => [d.code, lineOf(c.source, d.range.start)]);
    else if (e && e.code) r.errors = [[String(e.code), 0]];
    if (!c.always && !/^(?:\s|%%[^\n]*\n)*railroad-/i.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r, ...(c.keeps ? { keeps: c.keeps } : {}) });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/railroad.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
