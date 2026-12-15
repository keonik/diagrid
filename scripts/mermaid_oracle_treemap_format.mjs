// Dumps what d3-format makes of every specifier x value of Mermaid's treemap value-format table,
// with the rule Mermaid 13's treemap applies on top (`$0,0` is `$` and `,`; `$x` is `$` and d3's
// `x`; a specifier d3 rejects is `,`), as the expected side of tests/treemap_value_format.rs:
//   MERMAID_NODE_DIR=<dir with node_modules/d3-format> MERMAID_REPO=<mermaid checkout> \
//     node scripts/mermaid_oracle_treemap_format.mjs [out=tests/corpus/treemap-value-format.json]
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const nodeDir = process.env.MERMAID_NODE_DIR;
const repo = process.env.MERMAID_REPO;
if (!nodeDir || !repo) { console.error('set MERMAID_NODE_DIR and MERMAID_REPO'); process.exit(2); }
const req = createRequire(path.join(nodeDir, 'package.json'));
const d3 = await import(req.resolve('d3-format'));
const table = JSON.parse(fs.readFileSync(path.join(repo, 'packages/conformance/corpus/treemap-value-format.json'), 'utf8'));
const values = table.values.map(Number);
const comma = d3.format(',');
const oracle = (specifier) => {
  if (typeof specifier !== 'string' || specifier === '') return comma;
  if (specifier === '$0,0') return (v) => '$' + comma(v);
  const raw = specifier.startsWith('$') ? specifier.slice(1) : specifier;
  try { const inner = d3.format(raw); return specifier.startsWith('$') ? (v) => '$' + inner(v) : inner; } catch { return comma; }
};
const expected = {};
for (const s of table.specifiers) expected[s] = values.map((v) => oracle(s)(v));
fs.writeFileSync(process.argv[2] || 'tests/corpus/treemap-value-format.json', JSON.stringify({ ...table, expected }));
console.error(`${table.specifiers.length} specifiers x ${values.length} values`);
