#!/usr/bin/env python3
"""Cold-process timings: diagrid's mindmap example binary against node Mermaid 13, at three sizes.
   usage: bench_mindmap.py <dir that resolves mermaid13>   (after cargo build --release --example mindmap_render)"""
import os, random, statistics, subprocess, sys, tempfile, time
os.environ['MERMAID_NODE_DIR'] = os.path.expanduser(sys.argv[1])
random.seed(5)
def gen(branches, per, deep):
    out = ['mindmap', '  root((Bench))']
    for b in range(branches):
        out.append(f'    Branch {b}')
        for i in range(per):
            out.append(f'      Item {b}-{i} with some words to wrap')
            for d in range(deep):
                out.append(f'        Leaf {b}-{i}-{d}')
    return '\n'.join(out) + '\n'
sizes = {'tiny (5 nodes)': gen(1, 2, 1), 'medium (~200 nodes)': gen(8, 8, 2), 'large (~2,000 nodes)': gen(30, 22, 2), 'huge (~9,000 nodes)': gen(100, 30, 2)}
def run(cmd, cwd=None, n=7):
    ts = []
    for _ in range(n):
        t = time.perf_counter(); subprocess.run(cmd, cwd=cwd, check=True, capture_output=True); ts.append((time.perf_counter() - t) * 1000)
    return statistics.median(ts)
print(f'{"size":24}{"diagrid":>12}{"mermaid 13":>14}{"ratio":>8}')
for name, src in sizes.items():
    with tempfile.TemporaryDirectory() as d:
        open(d + '/a.mmd', 'w').write(src)
        a = run(['target/release/examples/mindmap_render', d + '/a.mmd', d + '/a.svg'])
        try:
            b = run(['node', os.path.abspath('scripts/bench_mindmap_mermaid.mjs'), d + '/a.mmd', d + '/m.svg'], n=5)
        except subprocess.CalledProcessError:
            print(f'{name:24}{a:10.1f} ms   Mermaid 13 fails (limits)'); continue
        print(f'{name:24}{a:10.1f} ms{b:11.0f} ms{b / a:7.0f}x')
