// Dumps what Mermaid 13's own parser makes of every journey / timeline / kanban case, as the
// expected side of the conformance tests. Needs a Mermaid 13 install:
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_<journey|timeline|kanban>.mjs [out=tests/corpus/<name>.json]
// Cases: Mermaid's conformance corpus (<name>-*.json), its e2e fixtures, dev-diagrams and the
// docs' ```mermaid blocks (kept only when Mermaid detects that diagram type). With SOURCES_JSON
// (a JSON array of strings) it dumps just those (differential fuzzing).
// Each record: {id, source, ok, error | model, type}. `model` is `prepare(src).parse.model` with
// the AST ids (`ast`, `mentions`), `warnings` and source `range`s removed.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

export async function run(name) {
  const nodeDir = process.env.MERMAID_NODE_DIR;
  const repo = process.env.MERMAID_REPO;
  if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
  const req = createRequire(path.join(nodeDir, 'package.json'));
  const mermaid = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
  const corpus = path.join(repo, 'packages/conformance/corpus');
  const cases = [];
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
    for (const f of [`${name}-cases.json`, `${name}-v12-specs.json`])
      for (const c of JSON.parse(fs.readFileSync(path.join(corpus, f), 'utf8'))) cases.push({ id: c.id, source: c.source, always: true });
    const own = path.join(repo, 'e2e/diagrams', name);
    if (fs.existsSync(own)) for (const f of walk(own, '.mmd'))
      cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8'), always: true });
    for (const f of walk(path.join(repo, 'e2e/diagrams'), '.mmd'))
      if (!f.startsWith(own + '/')) cases.push({ id: 'e2e/' + path.relative(path.join(repo, 'e2e/diagrams'), f), source: fs.readFileSync(f, 'utf8') });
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
    // the limits: 10,000 sections/tasks/periods/events/items, and 50,000 characters of text
    const rep = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('\n');
    const unit = { journey: (i) => `a${i % 9}:1`, timeline: (i) => `${i % 9}`, kanban: (i) => (i === 0 ? ' k' : '  c') }[name];
    for (const n of [9999, 10000, 10001]) cases.push({ id: `limit/nodes-${n}`, source: `${name}\n` + rep(n, unit), always: true });
    cases.push({ id: 'limit/text-50001', source: `${name}\n` + 'x'.repeat(49994) + '\n', always: true });
    cases.push({ id: 'limit/text-50000', source: `${name}\n` + 'x'.repeat(49992) + '\n', always: true });
  }
  const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'ast' || k === 'mentions' || k === 'warnings' || k === 'range' ? undefined : v instanceof Map ? [...v] : v)));
  const seen = new Set();
  const out = [];
  for (const c of cases) {
    if (seen.has(c.source)) continue;
    seen.add(c.source);
    let r;
    try {
      const p = await mermaid.prepare(c.source);
      if (p.diagramType === name) r = { ok: true, type: p.diagramType, model: strip(p.parse.model) };
      else if (c.always) r = { ok: false, error: `not a ${name} diagram: ` + p.diagramType };
      else continue;
    } catch (e) {
      r = { ok: false, error: String((e && e.message) || e).split('\n')[0].slice(0, 160) };
      if (!c.always && !new RegExp(`^\\s*(%%.*\\n|\\s)*${name}`).test(c.source.replace(/^---[\s\S]*?\n---\s*\n/, ''))) continue;
    }
    out.push({ id: c.id, source: c.source, ...r });
  }
  fs.writeFileSync(process.argv[2] || `tests/corpus/${name}.json`, JSON.stringify(out));
  const ok = out.filter((x) => x.ok).length;
  console.error(`${name}: ${out.length} unique cases (${cases.length} total): ${ok} accepted, ${out.length - ok} rejected`);
}
