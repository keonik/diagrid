// Dumps what Mermaid 13's own parser makes of every Wardley map case, as the expected side of
// the wardley conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_wardley.mjs [out=tests/corpus/wardley.json]
// Cases: Mermaid's conformance corpus (wardley-cases.json, wardley-v12-specs.json and the
// recovery set wardley-recovery.json), its e2e fixtures, dev-diagrams and the docs' ```mermaid
// blocks (kept only when Mermaid detects a Wardley map). With SOURCES_JSON (a JSON array of
// strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, warnings, type}. `model` is
// `prepare(src).parse.model` with the AST ids (`astId`, `titleAstId`), `warnings` and the source
// `range`s removed. `warnings` is the list of warning codes, in order. A rejected case also has
// `diagnostics`: [code, 1-based line] of every error Mermaid reports (it recovers and reports
// them all); the recovery set adds `keeps` (node ids that must survive recovery).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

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
  for (const f of ['wardley-cases.json', 'wardley-v12-specs.json', 'wardley-recovery.json'])
    for (const c of JSON.parse(fs.readFileSync(path.join(corpus, f), 'utf8'))) cases.push({ id: c.id, source: c.source, always: true, keeps: c.keeps, errors: c.errors });
  if (fs.existsSync(path.join(repo, 'e2e/diagrams')))
    for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
      cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8'), always: /wardley/i.test(f) });
  if (fs.existsSync(path.join(repo, 'dev-diagrams')))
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

const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'astId' || k === 'titleAstId' || k === 'ast' || k === 'astIds' || k === 'warnings' || k === 'range' ? undefined : v instanceof Map ? [...v] : v)));
// 1-based line of a UTF-16 offset: \r\n, \n and \r each end a line
const lineOf = (src, at) => {
  let line = 1;
  for (let i = 0; i < Math.min(at, src.length); i++) {
    const c = src.charCodeAt(i);
    if (c === 13 && src.charCodeAt(i + 1) === 10) { if (i + 1 < at) { i++; line++; } } else if (c === 10 || c === 13) line++;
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
    if (p.diagramType === 'wardley') r = { ok: true, type: p.diagramType, model: strip(p.parse.model), warnings: (p.parse.model.warnings || []).map((w) => w.code) };
    else if (c.always) r = { ok: false, error: 'not a wardley diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    // the errors of another diagram's parser (`pieline` is a pie chart) say nothing about ours
    let type; try { type = mermaid.detectType(c.source); } catch { type = undefined; }
    if (type === 'wardley' && Array.isArray(e && e.diagnostics)) r.diagnostics = e.diagnostics.filter((d) => d.severity === 'error').map((d) => [d.code, lineOf(c.source, d.range.start)]);
    if (!c.always && !/^\s*(%%.*\n|\s)*wardley-beta/i.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  const rec = { id: c.id, source: c.source, ...r };
  if (c.keeps) rec.keeps = c.keeps;
  if (c.errors) rec.expected_errors = c.errors;
  out.push(rec);
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/wardley.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
