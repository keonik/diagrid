// Dumps what Mermaid 13's own parser makes of every json diagram case, as the expected side of
// the json diagram conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_jsondiagram.mjs [out=tests/corpus/jsondiagram.json]
// Cases: the e2e fixtures of the json diagram, every other e2e fixture, dev-diagram and docs
// ```mermaid block that Mermaid detects as a json diagram, the fixtures of packages/diagram-json
// and the source-text literals of its spec files (kept only when Mermaid detects a json diagram).
// With SOURCES_JSON (a JSON array of strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type}. `model` is `prepare(src).parse.model` minus the
// source `range`s and `keyRange`s (offsets into the UTF-16 text), the warnings, with strings made
// well-formed (a lone surrogate from a `\ud800` escape cannot be written as UTF-8).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

const TYPES = new Set(['json']);
const walk = (dir, ext, out = []) => {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name === 'node_modules' || e.name.startsWith('.')) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, ext, out); else if (p.endsWith(ext)) out.push(p);
  }
  return out.sort();
};
const cases = []; // {id, source, always}
if (process.env.SOURCES_JSON) {
  JSON.parse(fs.readFileSync(process.env.SOURCES_JSON, 'utf8')).forEach((source, i) => cases.push({ id: 'fuzz/' + i, source, always: true }));
} else {
  const e2e = path.join(repo, 'e2e/diagrams/json');
  for (const f of walk(e2e, '.mmd')) cases.push({ id: 'e2e/json/' + path.relative(e2e, f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/json/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const f of walk(path.join(repo, 'dev-diagrams'), '.mmd'))
    cases.push({ id: 'dev/' + path.relative(path.join(repo, 'dev-diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  const pkg = path.join(repo, 'packages/diagram-json');
  for (const f of [...walk(path.join(pkg, 'src'), '.mmd'), ...walk(path.join(pkg, 'grammar'), '.mmd')])
    cases.push({ id: 'fixture/' + path.relative(pkg, f), source: fs.readFileSync(f, 'utf8') });
  // the string literals of the spec files that read like a diagram
  for (const f of walk(path.join(pkg, 'src'), '.spec.ts')) {
    const text = fs.readFileSync(f, 'utf8');
    let n = 0;
    for (const m of text.matchAll(/`((?:[^`\\$]|\\[\s\S]|\$(?!\{))*)`|'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"/g)) {
      const lit = m[0];
      if (!/json/.test(lit)) continue;
      try {
        const v = new Function('return ' + lit)();
        if (typeof v === 'string' && /^\s*(%%.*\n|---[\s\S]*?\n---\s*\n|\s)*json/.test(v)) cases.push({ id: `spec/${path.basename(f)}#${n++}`, source: v });
      } catch { /* not a plain literal */ }
    }
  }
  for (const root of ['docs', 'packages/docs', 'v13/docs'])
    if (fs.existsSync(path.join(repo, root)))
      for (const f of walk(path.join(repo, root), '.md')) {
        const text = fs.readFileSync(f, 'utf8');
        let n = 0;
        for (const m of text.matchAll(/```mermaid[^\n]*\n([\s\S]*?)```/g))
          cases.push({ id: `doc/${path.relative(repo, f)}#${n++}`, source: m[1] });
      }
}

const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'warnings' || k === 'range' || k === 'keyRange' ? undefined : v instanceof Map ? [...v] : typeof v === 'string' ? v.toWellFormed() : v)));
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source)) continue;
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (TYPES.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a json diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (!c.always && !/^\s*(%%.*\n|\s)*json/.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/jsondiagram.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
