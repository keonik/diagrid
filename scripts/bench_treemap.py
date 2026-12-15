#!/usr/bin/env python3
"""Cold-process timings: diagrid's treemap example binary against node Mermaid 13, at three sizes.
   usage: bench_treemap.py <dir that resolves mermaid13>   (after cargo build --release --example treemap_render)"""
import os, random, statistics, subprocess, sys, tempfile, time
os.environ['MERMAID_NODE_DIR'] = os.path.expanduser(sys.argv[1])
random.seed(5)
def gen(sections, per):
    out = ['treemap-beta', 'title Bench']
    for s in range(sections):
        out.append(f'"Section {s}"')
        for i in range(per):
            out.append(f'  "Item {s}-{i}": {random.randint(1, 900)}')
    return '\n'.join(out) + '\n'
sizes = {'tiny (3 leaves)': gen(1, 3), 'medium (60 leaves)': gen(6, 10), 'large (2,000 leaves)': gen(40, 50)}
def run(cmd, cwd=None, n=7):
    ts = []
    for _ in range(n):
        t = time.perf_counter(); subprocess.run(cmd, cwd=cwd, check=True, capture_output=True); ts.append((time.perf_counter() - t) * 1000)
    return statistics.median(ts)
print(f'{"size":24}{"diagrid":>12}{"mermaid 13":>14}{"ratio":>8}')
for name, src in sizes.items():
    with tempfile.TemporaryDirectory() as d:
        open(d + '/a.mmd', 'w').write(src)
        a = run(['target/release/examples/treemap_render', d + '/a.mmd', d + '/a.svg'])
        b = run(['node', os.path.abspath('scripts/bench_treemap_mermaid.mjs'), d + '/a.mmd', d + '/m.svg'], n=5)
        print(f'{name:24}{a:10.1f} ms{b:11.0f} ms{b / a:7.0f}x')
