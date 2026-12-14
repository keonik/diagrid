#!/usr/bin/env python3
"""Cold-process time to draw generated state machines: diagrid vs Mermaid 13 (node), SVG output.
   cargo build --release --example state_render
   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/state_bench.py [sizes=20,100,500,2000]
   STATE_SHAPE=chain runs the one-long-chain stress machines instead of the wide ones (see scripts/gen_state.py)
   Both are measured the same way: a fresh process per run (read the text, draw, write the SVG),
   wall clock, median of REPS. Also printed: diagrid's own phase times (parse and build, layout,
   writing the SVG; from the example's output) and Mermaid drawing the same text again in one
   process (`warm`: what a server that keeps Mermaid loaded pays per diagram)."""
import json, os, re, statistics, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get('DIAGRID_STATE', f'{ROOT}/target/release/examples/state_render')
NODE_DIR = os.environ.get('MERMAID_NODE_DIR', '')
sizes = [int(x) for x in (sys.argv[1] if len(sys.argv) > 1 else '20,100,500,2000').split(',')]
REPS = int(os.environ.get('REPS', '5'))
MERMAID_TIMEOUT = float(os.environ.get('MERMAID_TIMEOUT', '300'))
tmp = tempfile.mkdtemp(prefix='statebench-')
MJS = f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import fs from 'node:fs'; import path from 'node:path'; import { createRequire } from 'node:module';
const req = createRequire(path.join(process.env.MERMAID_NODE_DIR, 'package.json'));
const m = (await import(req.resolve(process.env.MERMAID_PKG || 'mermaid13'))).default;
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose' });
const src = fs.readFileSync(process.argv[2], 'utf8');
const r = await m.render('x', src); fs.writeFileSync(process.argv[3], r.svg);
const warm = Number(process.argv[4] || 0);
if (warm) {
  const ts = [];
  for (let i = 0; i < warm; i++) { const t = performance.now(); await m.render('x' + i, src); ts.push(performance.now() - t); }
  ts.sort((a, b) => a - b);
  console.log(JSON.stringify({ warm_ms: ts[ts.length >> 1] }));
}
""")


def run(cmd, cwd=None, timeout=None):
    t = time.perf_counter()
    try:
        r = subprocess.run(cmd, capture_output=True, cwd=cwd, timeout=timeout, text=True, env={**os.environ, 'MERMAID_NODE_DIR': NODE_DIR})
    except subprocess.TimeoutExpired:
        return None, 1, ''
    return (time.perf_counter() - t) * 1000, r.returncode, r.stdout


def med(cmd, reps, **kw):
    ts, out = [], ''
    for _ in range(reps):
        ms, rc, out = run(cmd, **kw)
        if rc or ms is None:
            return None, out
        ts.append(ms)
    return statistics.median(ts), out


print(f'{"states":>7}{"bytes":>9}{"diagrid ms":>12}{"--fast ms":>11}{"mermaid13 ms":>14}{"speedup":>9}{"mermaid warm":>14}   diagrid phases: parse+build / layout / svg')
for n in sizes:
    src = f'{tmp}/s{n}.mmd'
    open(src, 'w').write(subprocess.run([sys.executable, f'{ROOT}/scripts/gen_state.py', str(n), '1', os.environ.get('STATE_SHAPE', 'wide')], capture_output=True, text=True).stdout)
    size = os.path.getsize(src)
    a, out = med([BIN, src, f'{tmp}/a.svg', '--quiet'], REPS)
    ph = re.search(r'parse\+build ([\d.]+) ms, layout ([\d.]+) ms, svg ([\d.]+) ms', out or '')
    af, _ = med([BIN, src, f'{tmp}/a.svg', '--quiet', '--fast'], REPS)
    b = w = None
    if NODE_DIR:
        reps = REPS if n <= 500 else 2
        b, _ = med(['node', MJS, src, f'{tmp}/b.svg'], reps, timeout=MERMAID_TIMEOUT)
        if True:
            _, _, o = run(['node', MJS, src, f'{tmp}/b.svg', '5' if n <= 500 else '3'], timeout=MERMAID_TIMEOUT)
            try:
                w = json.loads(o.strip().split('\n')[-1])['warm_ms']
            except Exception:
                w = None
    sp = f'{b / a:.0f}x' if a and b else ''
    f = lambda v: f'{v:.0f}' if v and v >= 10 else (f'{v:.1f}' if v else '-')
    inproc = sum(float(x) for x in ph.groups()) if ph else None
    print(f'{n:>7}{size:>9}{f(a):>12}{f(af):>11}{f(b):>14}{sp:>9}{f(w):>14}   ' + (f'{ph.group(1)} / {ph.group(2)} / {ph.group(3)} ms = {f(inproc)} in process' if ph else ''))
