#!/usr/bin/env python3
"""Cold-process time to draw generated sankey, packet and block diagrams: diagrid
(examples/{sankey,packet,block}_render) vs Mermaid 13 (node), SVG output.
   cargo build --release --examples
   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> python3 bench/flows_bench.py [sankey|packet|block ...]
Both are measured the same way: a fresh process per run, wall clock, median of REPS (5 by default;
Mermaid REPS_MERMAID times, default 3). The Mermaid run lifts its size limits."""
import os, random, statistics, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NODE_DIR = os.environ.get('MERMAID_NODE_DIR', '')
REPS = int(os.environ.get('REPS', '5'))
REPS_M = int(os.environ.get('REPS_MERMAID', '3'))
TIMEOUT = int(os.environ.get('TIMEOUT', '600'))
tmp = tempfile.mkdtemp(prefix='flowsbench-')
MJS = f'{tmp}/m.mjs'
open(MJS, 'w').write("""
import { createRequire } from 'node:module'; import fs from 'node:fs';
const req = createRequire(process.env.MERMAID_NODE_DIR + '/package.json');
const m = (await import(req.resolve('mermaid13'))).default;
m.initialize({ maxTextSize: 1e9, maxEdges: 1e6, securityLevel: 'loose', htmlLabels: false, logLevel: 'fatal', limits: { maxOutputLength: Infinity, maxNodes: Infinity, maxEdges: Infinity } });
const src = fs.readFileSync(process.argv[2], 'utf8');
const r = await m.render('x', src); fs.writeFileSync(process.argv[3], r.svg);
""")

def gen_sankey(n):
    random.seed(n)
    nodes = max(3, n // 3)
    rows = ['sankey-beta']
    for _ in range(n):
        a = random.randrange(nodes - 1)
        b = random.randrange(a + 1, min(nodes, a + 1 + 12))
        rows.append(f'n{a},n{b},{random.randint(1, 100)}')
    return '\n'.join(rows)

def gen_packet(n):
    rows = ['packet-beta']
    bit = 0
    for i in range(n):
        w = random.Random(i).choice([1, 2, 4, 8, 16, 32])
        rows.append(f'{bit}-{bit + w - 1}: "field {i}"' if w > 1 else f'{bit}: "f{i}"')
        bit += w
    return '\n'.join(rows)

def gen_block(n):
    random.seed(n)
    rows = ['block-beta', 'columns 8']
    for i in range(n):
        rows.append(f'b{i}["Block {i}"]')
    for _ in range(n // 2):
        rows.append(f'b{random.randrange(n)} --> b{random.randrange(n)}')
    return '\n'.join(rows)

def run(cmd, cwd=None):
    t = time.perf_counter()
    try:
        r = subprocess.run(cmd, capture_output=True, cwd=cwd, timeout=TIMEOUT, env={**os.environ, 'MERMAID_NODE_DIR': NODE_DIR})
    except subprocess.TimeoutExpired:
        return None, 1
    return (time.perf_counter() - t) * 1000, r.returncode

def med(cmd, reps, cwd=None):
    ts = []
    for _ in range(reps):
        ms, rc = run(cmd, cwd)
        if rc or ms is None:
            return None
        ts.append(ms)
    return statistics.median(ts)

kinds = sys.argv[1:] or ['sankey', 'packet', 'block']
sizes = {'sankey': [5, 200, 5000], 'packet': [4, 200, 5000], 'block': [5, 200, 1500]}
gens = {'sankey': gen_sankey, 'packet': gen_packet, 'block': gen_block}
for kind in kinds:
    exe = f'{ROOT}/target/release/examples/{kind}_render'
    print(f'{kind:>8}{"bytes":>9}{"diagrid ms":>12}{"mermaid13 ms":>14}{"speedup":>9}')
    for n in sizes[kind]:
        text = gens[kind](n)
        src = f'{tmp}/{kind}{n}.mmd'
        open(src, 'w').write(text)
        a = med([exe, src, f'{tmp}/a.svg'], REPS)
        b = med(['node', MJS, src, f'{tmp}/b.svg'], REPS_M, cwd=NODE_DIR or None) if NODE_DIR else None
        sp = f'{b / a:.0f}x' if a and b else ''
        print(f'{n:>8}{len(text):>9}{(f"{a:.1f}" if a else "fail"):>12}{(f"{b:.0f}" if b else "-"):>14}{sp:>9}')
