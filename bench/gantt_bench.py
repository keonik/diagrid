#!/usr/bin/env python3
"""Cold-process time to draw generated gantt charts: diagrid (examples/gantt_render) vs Mermaid 13 (node), SVG output.
   cargo build --release --example gantt_render
   TZ=UTC MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/gantt_bench.py [sizes=10,200,2000]
A fresh process per run, wall clock, median of REPS (5 by default; Mermaid REPS_MERMAID, 3). Mermaid's size limits are lifted."""
import os, statistics, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get('GANTT_RENDER', f'{ROOT}/target/release/examples/gantt_render')
NODE_DIR = os.environ.get('MERMAID_NODE_DIR', '')
sizes = [int(x) for x in (sys.argv[1] if len(sys.argv) > 1 else '10,200,2000').split(',')]
REPS = int(os.environ.get('REPS', '5')); REPS_M = int(os.environ.get('REPS_MERMAID', '3'))
tmp = tempfile.mkdtemp(prefix='ganttbench-')
MJS = f'{NODE_DIR}/ganttbench-run.mjs' if NODE_DIR else f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import m from 'mermaid13'; import fs from 'node:fs';
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose', limits: { maxOutputLength: Infinity, maxNodes: Infinity, maxEdges: Infinity, maxLayoutWork: Infinity } });
const src = fs.readFileSync(process.argv[2], 'utf8');
const r = await m.render('x', src, { now: Date.UTC(2024, 5, 15) }); fs.writeFileSync(process.argv[3], r.svg);
""")
def run(cmd, cwd=None):
    t = time.perf_counter(); r = subprocess.run(cmd, capture_output=True, cwd=cwd); return (time.perf_counter() - t) * 1000, r.returncode
def med(cmd, reps, cwd=None):
    ts = []
    for _ in range(reps):
        ms, rc = run(cmd, cwd)
        if rc: return None
        ts.append(ms)
    return statistics.median(ts)
print(f'{"tasks":>7}{"bytes":>9}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
for n in sizes:
    src = f'{tmp}/g{n}.mmd'
    text = subprocess.run([sys.executable, f'{ROOT}/scripts/gen_gantt.py', str(n)], capture_output=True, text=True).stdout
    open(src, 'w').write(text)
    a = med([BIN, src, f'{tmp}/a.svg', '--now', '1718452800000'], REPS)
    b = med(['node', MJS, src, f'{tmp}/b.svg'], REPS_M, cwd=NODE_DIR) if NODE_DIR else None
    print(f'{n:>7}{len(text):>9}{(f"{a:.0f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{(f"{b / a:.0f}x" if a and b else ""):>9}')
