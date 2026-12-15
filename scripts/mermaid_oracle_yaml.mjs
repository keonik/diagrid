// Dumps what Mermaid 13's own parser makes of every yaml diagram case, as the expected side of
// the yaml diagram conformance test. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_yaml.mjs [out=tests/corpus/yaml.json]
// Cases: the e2e fixtures of the yaml diagram, every other e2e fixture, dev-diagram and docs
// ```mermaid block that Mermaid detects as a yaml diagram, the fixtures of packages/diagram-json
// and the source-text literals of its spec files (kept only when Mermaid detects a yaml diagram).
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

const TYPES = new Set(['yaml']);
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
  const e2e = path.join(repo, 'e2e/diagrams/yaml');
  for (const f of walk(e2e, '.mmd')) cases.push({ id: 'e2e/yaml/' + path.relative(e2e, f), source: fs.readFileSync(f, 'utf8'), always: true });
  for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
    if (!f.includes('/yaml/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  for (const f of walk(path.join(repo, 'dev-diagrams'), '.mmd'))
    cases.push({ id: 'dev/' + path.relative(path.join(repo, 'dev-diagrams'), f), source: fs.readFileSync(f, 'utf8') });
  const pkg = path.join(repo, 'packages/diagram-json');
  const fixtureDirs = [path.join(pkg, 'src'), path.join(pkg, 'grammar'), path.join(repo, 'packages/conformance/src/yaml')];
  for (const d of fixtureDirs) for (const f of walk(d, '.mmd')) cases.push({ id: 'fixture/' + path.relative(repo, f), source: fs.readFileSync(f, 'utf8') });
  // the string literals of the spec files that read like a diagram, or like a YAML body (then
  // wrapped in a header, with and without a `---` separator)
  const specs = [...walk(path.join(pkg, 'src'), '.spec.ts'), ...walk(path.join(repo, 'packages/conformance/src/yaml'), '.spec.ts'),
    ...walk(path.join(repo, 'packages/core/src/preprocess'), '.spec.ts'), ...walk(path.join(repo, 'packages/core/src/parser-kit'), '.spec.ts')];
  const header = /^\s*(%%.*\n|---[\s\S]*?\n---\s*\n|\s)*yaml/;
  for (const f of specs) {
    const text = fs.readFileSync(f, 'utf8');
    let n = 0;
    for (const m of text.matchAll(/`((?:[^`\\$]|\\[\s\S]|\$(?!\{))*)`|'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"/g)) {
      let v;
      try { v = new Function('return ' + m[0])(); } catch { continue; }
      if (typeof v !== 'string' || v.length > 4000) continue;
      const id = `spec/${path.basename(f)}#${n++}`;
      if (header.test(v)) cases.push({ id, source: v });
      else if (/[:\n\[{-]/.test(v) && /yaml|preprocess|anchors/.test(f)) {
        cases.push({ id: id + 'w', source: 'yaml\n' + v });
        cases.push({ id: id + 's', source: 'yaml\n---\n' + v });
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

const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'warnings' || k === 'range' || k === 'keyRange' ? undefined : v instanceof Map ? [...v] : typeof v === 'string' ? v.toWellFormed() : v)));
const seen = new Set();
const out = [];
for (const c of cases) {
  if (seen.has(c.source) || !c.source.isWellFormed()) continue; // a lone surrogate cannot be written as UTF-8
  seen.add(c.source);
  let r;
  try {
    const p = await mermaid.prepare(c.source);
    if (TYPES.has(p.diagramType)) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
    else if (c.always) r = { ok: false, error: 'not a yaml diagram: ' + p.diagramType };
    else continue;
  } catch (e) {
    r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
    if (!c.always && !/^\s*(%%.*\n|\s)*yaml/.test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
  }
  out.push({ id: c.id, source: c.source, ...r });
}
fs.writeFileSync(process.argv[2] || 'tests/corpus/yaml.json', JSON.stringify(out));
const ok = out.filter((x) => x.ok).length;
console.error(`${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
