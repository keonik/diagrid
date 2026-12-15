#!/usr/bin/env python3
"""Cold-process time to draw c4-beta diagrams: diagrid (examples/*_render) vs Mermaid 13
(node), SVG output. MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/misc_bench.py"""
import os, statistics, subprocess, sys, tempfile, time, json
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NODE_DIR = os.environ['MERMAID_NODE_DIR']
REPS = int(os.environ.get('REPS', '5'))
tmp = tempfile.mkdtemp(prefix='c4betabench-')
MJS = f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import {createRequire} from 'node:module'; import fs from 'node:fs';
const req = createRequire(process.argv[4] + '/package.json');
const m = (await import(req.resolve('mermaid13'))).default;
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose', limits: { maxOutputLength: Infinity, maxNodes: Infinity, maxEdges: Infinity, maxDepth: 1e6 } });
const r = await m.render('x', fs.readFileSync(process.argv[2], 'utf8')); fs.writeFileSync(process.argv[3], r.svg);
""")
def med(cmd, reps):
    ts = []
    for _ in range(reps):
        t = time.perf_counter(); r = subprocess.run(cmd, capture_output=True, timeout=900)
        if r.returncode: return None
        ts.append((time.perf_counter() - t) * 1000)
    return statistics.median(ts)
def gen(n):
    out = ['c4-beta container', 'title Bench']
    groups = max(1, n // 8)
    for g in range(groups):
        out.append(f'softwareSystem s{g} "System {g}" "A system that does thing {g}." {{')
        for k in range(8):
            i = g * 8 + k
            out.append(f'  container c{i} "Container {i}" "Does some work for {i}." "Go"')
        out.append('}')
    for i in range(1, n):
        out.append(f'c{i - 1} --> c{i} : "calls {i}" "HTTP"')
        if i % 5 == 0:
            out.append(f'c{i} --> c{i // 2} : "back"')
    return '\n'.join(out)
cases = [('c4beta', gen(8), 8), ('c4beta', gen(40), 40), ('c4beta', gen(152), 152), ('c4beta', gen(400), 400)]
print(f'{"type":>8}{"size":>6}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
for kind, src, n in cases:
    f = f'{tmp}/in.mmd'; open(f, 'w').write(src)
    mod = 'c4beta'
    a = med([f'{ROOT}/target/release/examples/{mod}_render', f, f'{tmp}/a.svg'], REPS)
    b = med(['node', MJS, f, f'{tmp}/b.svg', NODE_DIR], 3)
    print(f'{kind:>8}{n:>6}{(f"{a:.1f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{(f"{b/a:.0f}x" if a and b else ""):>9}')
