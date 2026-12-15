#!/usr/bin/env python3
"""Cold-process time to draw info, json and zenuml diagrams: diagrid (examples/*_render) vs Mermaid 13
(node), SVG output. MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/misc_bench.py"""
import os, statistics, subprocess, sys, tempfile, time, json
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NODE_DIR = os.environ['MERMAID_NODE_DIR']
REPS = int(os.environ.get('REPS', '5'))
tmp = tempfile.mkdtemp(prefix='miscbench-')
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
def gen_json(n):
    return 'json\n' + json.dumps({f'k{i}': {'a': i, 'b': [1, 2, {'c': 'x'}], 'd': 'text'} for i in range(n)})
def gen_zen(n):
    ps = max(3, n // 10)
    return 'zenuml\n' + '\n'.join(f'P{i % ps}.m{i}(x) {{ P{(i + 1) % ps}.n{i}() }}' for i in range(n))
cases = [('info', 'info', 1), ('json', gen_json(3), 3), ('json', gen_json(40), 40), ('json', gen_json(400), 400), ('zenuml', gen_zen(5), 5), ('zenuml', gen_zen(50), 50), ('zenuml', gen_zen(400), 400)]
print(f'{"type":>8}{"size":>6}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
for kind, src, n in cases:
    if kind == 'info': src = 'info showInfo'
    f = f'{tmp}/in.mmd'; open(f, 'w').write(src)
    mod = {'info': 'info', 'json': 'jsondiagram', 'zenuml': 'zenuml'}[kind]
    a = med([f'{ROOT}/target/release/examples/{mod}_render', f, f'{tmp}/a.svg'], REPS)
    b = med(['node', MJS, f, f'{tmp}/b.svg', NODE_DIR], 3)
    print(f'{kind:>8}{n:>6}{(f"{a:.1f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{(f"{b/a:.0f}x" if a and b else ""):>9}')
