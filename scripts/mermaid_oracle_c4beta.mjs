// Dumps what Mermaid 13's own parser makes of every c4-beta diagram case, as the expected side of
// the c4-beta conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_c4beta.mjs [out=tests/corpus/c4beta.json]
// Cases: the c4beta cases and e2e fixtures, every other e2e fixture, dev diagram and docs
// ```mermaid block that Mermaid detects as c4beta, the grammar samples, and the source-text
// literals of the spec files of diagram-c4/src/beta and conformance/src/c4beta (a literal that
// does not start with the header is also tried under `c4-beta` and `c4-beta container`).
// With SOURCES_JSON (a JSON array of strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type}. `model` is `prepare(src).parse.model` minus
// the AST ids (`ast`), the warnings and the source `range`s (offsets into the UTF-16 text).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;

const TYPES = new Set(['c4beta']);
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
  const e2e = path.join(repo, 'e2e/diagrams/c4beta');
  for (const f of walk(e2e, '.mmd')) cases.push({ id: 'e2e/c4beta/' + path.relative(e2e, f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/c4beta/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const f of walk(path.join(repo, 'dev-diagrams'), '.mmd'))
    cases.push({ id: 'dev/' + path.relative(path.join(repo, 'dev-diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const d of ['packages/conformance/src/c4beta', 'packages/diagram-c4/src', 'packages/diagram-c4/grammar'])
    for (const f of walk(path.join(repo, d), '.mmd')) cases.push({ id: 'fixture/' + path.relative(repo, f), source: fs.readFileSync(f, 'utf8'), always: /c4beta/.test(f) });
  const specs = [...walk(path.join(repo, 'packages/diagram-c4/src/beta'), '.ts'), ...walk(path.join(repo, 'packages/conformance/src/c4beta'), '.ts'),
    path.join(repo, 'packages/diagram-c4/src/language.spec.ts'), path.join(repo, 'packages/diagram-c4/src/generated.spec.ts')].filter((f) => fs.existsSync(f));
  const header = /^\s*(%%.*\n|---[\s\S]*?\n---\s*\n|\s)*c4-beta/;
  for (const f of specs) {
    const text = fs.readFileSync(f, 'utf8');
    let n = 0;
    for (const m of text.matchAll(/`((?:[^`\\$]|\\[\s\S]|\$(?!\{))*)`|'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"/g)) {
      let v;
      try { v = new Function('return ' + m[0])(); } catch { continue; }
      if (typeof v !== 'string' || v.length > 4000 || v.length < 2) continue;
      const id = `spec/${path.basename(f)}#${n++}`;
      if (header.test(v)) cases.push({ id, source: v });
      else if (/[\n"]|-->|<--|---|\{/.test(v)) {
        cases.push({ id: id + 'w', source: 'c4-beta\n' + v });
        cases.push({ id: id + 'c', source: 'c4-beta container\n' + v });
      }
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

const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'ast' || k === 'warnings' || k === 'range' ? undefined : v instanceof Map ? [...v] : typeof v === 'string' ? v.toWellFormed() : v)));
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source) || !c.source.isWellFormed()) continue; // a lone surrogate cannot be written as UTF-8
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (TYPES.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a c4beta diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (!c.always && !/^\s*(%%.*\n|\s)*c4-beta/.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/c4beta.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
