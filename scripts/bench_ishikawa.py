#!/usr/bin/env python3
"""Cold-process timings: diagrid's ishikawa renderer (examples/ishikawa_render) against node Mermaid 13.
   cargo build --release --example ishikawa_render
   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 scripts/bench_ishikawa.py <a.mmd> [b.mmd ...]
Each time is the median of 5 whole-process runs (start, read, parse, layout, SVG, write)."""
import os, statistics, subprocess, sys, tempfile, time
node_dir = os.environ['MERMAID_NODE_DIR']
exe = os.environ.get('ISHIKAWA_RENDER', 'target/release/examples/ishikawa_render')
runs = 5
cold = os.path.join(tempfile.mkdtemp(), 'cold.mjs')
open(cold, 'w').write("""
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
const req = createRequire(path.join(process.env.MERMAID_NODE_DIR, 'package.json'));
const mermaid = (await import(req.resolve('mermaid13'))).default;
mermaid.initialize({ deterministicIds: true, htmlLabels: false });
const { svg } = await mermaid.render('x', fs.readFileSync(process.argv[2], 'utf8'));
fs.writeFileSync(process.argv[3], svg);
""")
def timed(cmd):
    out = []
    for _ in range(runs):
        t = time.perf_counter(); subprocess.run(cmd, check=True, capture_output=True); out.append(time.perf_counter() - t)
    return statistics.median(out) * 1000
print(f"{'case':<14}{'diagrid ms':>12}{'mermaid ms':>12}{'speedup':>9}")
for f in sys.argv[1:]:
    out = os.path.join(tempfile.mkdtemp(), 'o.svg')
    d = timed([exe, f, out])
    m = timed(['node', cold, f, out])
    print(f"{os.path.basename(f):<14}{d:>12.1f}{m:>12.1f}{m / d:>8.0f}x")
