#!/usr/bin/env python3
"""Cold-process time to draw generated flowcharts: diagrid vs Mermaid 13 (node), SVG output.
   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/flow_bench.py [sizes=50,200,1000] [kinds=dag,layers,clusters]
   Both are measured the same way: a fresh process per run, wall clock, median of REPS."""
import json, os, statistics, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get('DIAGRID', f'{ROOT}/target/release/diagrid')
NODE_DIR = os.environ.get('MERMAID_NODE_DIR', '')
sizes = [int(x) for x in (sys.argv[1] if len(sys.argv) > 1 else '50,200,1000').split(',')]
kinds = (sys.argv[2] if len(sys.argv) > 2 else 'dag,layers,clusters').split(',')
REPS = int(os.environ.get('REPS', '5'))
tmp = tempfile.mkdtemp(prefix='flowbench-')
MJS = f'{NODE_DIR}/flowbench-run.mjs' if NODE_DIR else f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import m from 'mermaid13'; import fs from 'node:fs';
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose' });
const src = fs.readFileSync(process.argv[2], 'utf8');
const r = await m.render('x', src); fs.writeFileSync(process.argv[3], r.svg);
""")
def run(cmd, cwd=None):
    t = time.perf_counter(); r = subprocess.run(cmd, capture_output=True, cwd=cwd); return (time.perf_counter() - t) * 1000, r.returncode
def med(cmd, cwd=None):
    ts = []
    for _ in range(REPS):
        ms, rc = run(cmd, cwd)
        if rc: return None
        ts.append(ms)
    return statistics.median(ts)
print(f'{"kind":9}{"nodes":>7}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
for kind in kinds:
    for n in sizes:
        src = f'{tmp}/{kind}{n}.mmd'
        open(src, 'w').write(subprocess.run([sys.executable, f'{ROOT}/scripts/gen_flowcharts.py', kind, str(n)], capture_output=True, text=True).stdout)
        a = med([BIN, src, '-o', f'{tmp}/a.svg'])
        b = med(['node', MJS, src, f'{tmp}/b.svg'], cwd=NODE_DIR) if NODE_DIR and n <= 2000 else None
        sp = f'{b / a:.1f}x' if a and b else ''
        print(f'{kind:9}{n:>7}{(f"{a:.0f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{sp:>9}')
