// Compares diagrid's gitGraph geometry with Mermaid 13's, element by element, on every accepted
// case of tests/corpus/gitgraph.json: the viewBox, every path `d`, circle and rect position, tag
// polygon and text position. Colours and class names are not compared.
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> [SOURCES_JSON=sources.json] node scripts/gitgraph_geometry_check.mjs [theme=default] [limit]
// With SOURCES_JSON, sources Mermaid rejects are counted as failed, not as differences.
// Needs `cargo build --release --example gitgraph_render`.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const nodeDir = process.env.MERMAID_NODE_DIR;
const req = createRequire(path.join(nodeDir, 'package.json'));
const m = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const theme = process.argv[2] || 'default';
const limit = Number(process.argv[3] || 1e9);
m.initialize({ theme, maxTextSize: 1e9, htmlLabels: false });
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gg-geo-'));
// SOURCES_JSON (a JSON array of sources) checks those instead of the corpus
const cases = (process.env.SOURCES_JSON
  ? JSON.parse(fs.readFileSync(process.env.SOURCES_JSON, 'utf8')).map((source, i) => ({ id: 'fuzz/' + i, source, ok: true }))
  : JSON.parse(fs.readFileSync(path.join(root, 'tests/corpus/gitgraph.json'), 'utf8')).filter((c) => c.ok)).slice(0, limit);

// the geometry of an SVG as a list of strings, in document order
const geom = (svg) => {
  const out = [];
  const vb = /viewBox="([^"]*)"/.exec(svg);
  out.push('viewBox ' + (vb ? vb[1] : ''));
  const re = /<(path|circle|rect|polygon|line|text|g)\b([^>]*)>/g;
  let t;
  while ((t = re.exec(svg))) {
    const tag = t[1];
    const a = t[2];
    const get = (k) => { const x = new RegExp('(?:^|\\s)' + k + '="([^"]*)"').exec(a); return x ? x[1] : undefined; };
    const num = (v) => (v === undefined ? '' : String(Math.round(parseFloat(v) * 100) / 100));
    if (tag === 'path' && get('d')) out.push('path ' + get('d').replace(/\s+/g, ''));
    else if (tag === 'circle') out.push(`circle ${num(get('cx'))} ${num(get('cy'))} ${num(get('r'))} ${get('transform') ?? ''}`);
    else if (tag === 'rect' && get('width') !== undefined && !/^100%$/.test(get('width')) && !(vb && `${num(get('x'))} ${num(get('y'))} ${num(get('width'))} ${num(get('height'))}` === vb[1].split(' ').map(num).join(' '))) out.push(`rect ${num(get('x'))} ${num(get('y'))} ${num(get('width'))} ${num(get('height'))}`);
    else if (tag === 'polygon') out.push(`polygon ${get('points')} ${get('transform') ?? ''}`);
    else if (tag === 'line') out.push(`line ${num(get('x1'))} ${num(get('y1'))} ${num(get('x2'))} ${num(get('y2'))}`);
    else if (tag === 'text') out.push(`text ${num(get('x'))} ${num(get('y'))} ${get('transform') ?? ''}`);
    else if (tag === 'g' && get('transform')) out.push('g ' + get('transform'));
  }
  return out;
};
const norm = (s) => s.replace(/(\d+\.\d+)/g, (x) => String(Math.round(parseFloat(x) * 100) / 100));
let same = 0, differ = 0, failed = 0;
const shown = [];
for (const [i, c] of cases.entries()) {
  let theirs;
  try { theirs = (await m.render('x' + i, c.source)).svg; } catch (e) { failed++; continue; }
  const src = path.join(tmp, 'in.mmd');
  fs.writeFileSync(src, c.source);
  let ours;
  try {
    execFileSync(path.join(root, 'target/release/examples/gitgraph_render'), [src, path.join(tmp, 'out.svg'), '--theme', theme], { stdio: 'pipe' });
    ours = fs.readFileSync(path.join(tmp, 'out.svg'), 'utf8');
  } catch (e) { differ++; shown.push(`${c.id}: we fail: ${String(e.stderr).split('\n')[0]}`); continue; }
  const a = geom(ours).map(norm);
  const b = geom(theirs).map(norm);
  let k = 0;
  while (k < a.length && k < b.length && a[k] === b[k]) k++;
  if (k === a.length && k === b.length) same++;
  else {
    differ++;
    shown.push(`${c.id}: first difference at element ${k} of ${b.length}\n   ours:    ${a[k] ?? '(end)'}\n   mermaid: ${b[k] ?? '(end)'}`);
  }
}
console.log(`${cases.length} cases: ${same} same geometry, ${differ} differ, ${failed} Mermaid could not draw`);
for (const s of shown.slice(0, Number(process.env.SHOW || 30))) console.log(s);
