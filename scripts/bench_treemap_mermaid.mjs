// One cold node process: Mermaid 13 renders a treemap to SVG.
//   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> node bench_treemap_mermaid.mjs in.mmd out.svg
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const [, , input, output] = process.argv;
const req = createRequire(path.join(process.env.MERMAID_NODE_DIR, 'package.json'));
const mermaid = (await import(req.resolve('mermaid13'))).default;
mermaid.initialize({ deterministicIds: true, maxTextSize: 900000, htmlLabels: false });
const { svg } = await mermaid.render('x', fs.readFileSync(input, 'utf8'));
fs.writeFileSync(output, svg);
