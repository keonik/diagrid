#!/usr/bin/env python3
"""Cold-process time to draw generated class diagrams: diagrid (examples/class_render) vs Mermaid 13
(node), SVG output.
   cargo build --release --example class_render
   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/class_bench.py [sizes=20,100,500,2000]
Both are measured the same way: a fresh process per run, wall clock, median of REPS (3 by default;
Mermaid runs only REPS_MERMAID times, default 1, above 500 classes, since it takes minutes there).
The Mermaid run lifts its size limits (maxTextSize, maxEdges) so the big diagrams are accepted."""
import os, statistics, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get('CLASS_RENDER', f'{ROOT}/target/release/examples/class_render')
NODE_DIR = os.environ.get('MERMAID_NODE_DIR', '')
sizes = [int(x) for x in (sys.argv[1] if len(sys.argv) > 1 else '20,100,500,2000').split(',')]
REPS = int(os.environ.get('REPS', '5'))
REPS_M = int(os.environ.get('REPS_MERMAID', '3'))
TIMEOUT = int(os.environ.get('TIMEOUT', '900'))
tmp = tempfile.mkdtemp(prefix='classbench-')
MJS = f'{NODE_DIR}/classbench-run.mjs' if NODE_DIR else f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import m from 'mermaid13'; import fs from 'node:fs';
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose', limits: { maxOutputLength: Infinity, maxNodes: Infinity, maxEdges: Infinity } });
const src = fs.readFileSync(process.argv[2], 'utf8');
const r = await m.render('x', src); fs.writeFileSync(process.argv[3], r.svg);
""")
def run(cmd, cwd=None):
    t = time.perf_counter()
    try:
        r = subprocess.run(cmd, capture_output=True, cwd=cwd, timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return None, 1
    return (time.perf_counter() - t) * 1000, r.returncode
def med(cmd, reps, cwd=None):
    ts = []
    for _ in range(reps):
        ms, rc = run(cmd, cwd)
        if rc or ms is None: return None
        ts.append(ms)
    return statistics.median(ts)
print(f'{"classes":>8}{"bytes":>9}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
for n in sizes:
    src = f'{tmp}/c{n}.mmd'
    text = subprocess.run([sys.executable, f'{ROOT}/scripts/gen_class.py', str(n)], capture_output=True, text=True).stdout
    open(src, 'w').write(text)
    a = med([BIN, src, f'{tmp}/a.svg'], REPS)
    fast = med([BIN, src, f'{tmp}/a.svg', '--fast'], REPS)
    b = med(['node', MJS, src, f'{tmp}/b.svg'], REPS_M if n <= 500 else 1, cwd=NODE_DIR) if NODE_DIR else None
    sp = f'{b / a:.0f}x' if a and b else ''
    extra = f'   (--fast {fast:.0f} ms)' if fast else ''
    print(f'{n:>8}{len(text):>9}{(f"{a:.0f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{sp:>9}{extra}')
