#!/usr/bin/env python3
"""Random sankey diagrams (layered DAGs of every shape, all four alignments, odd sizes and values),
for comparing diagrid's d3-sankey layout with Mermaid's. usage: fuzz_layout_sankey.py [count=300] [seed=1] > sources.json"""
import json, random, sys
count = int(sys.argv[1]) if len(sys.argv) > 1 else 300
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
out = []
for _ in range(count):
    n = random.choice([2, 3, 5, 8, 15, 30, 60, 120])
    order = list(range(n)); random.shuffle(order)
    m = random.choice([n - 1, n, 2 * n, 3 * n])
    rows = []
    for _ in range(max(1, m)):
        a, b = random.sample(range(n), 2)
        a, b = (a, b) if order[a] < order[b] else (b, a)
        v = random.choice([1, 2, 5, 10, 100, round(random.random() * 100, 3), round(random.random(), 4), random.randint(1, 1000), 0, 1e-3, 12345.678])
        rows.append(f'n{a},n{b},{v}')
    cfg = {}
    if random.random() < 0.7: cfg['nodeAlignment'] = random.choice(['left', 'right', 'center', 'justify'])
    if random.random() < 0.3: cfg['showValues'] = random.choice([True, False])
    if random.random() < 0.3: cfg['width'] = random.choice([200, 450, 900, 1600])
    if random.random() < 0.3: cfg['height'] = random.choice([100, 250, 700, 1200])
    if random.random() < 0.2: cfg['nodePadding'] = random.choice([0, 2, 30, 60])
    if random.random() < 0.2: cfg['nodeWidth'] = random.choice([1, 4, 30])
    head = ''
    if cfg:
        head = '---\nconfig:\n  sankey:\n' + ''.join(f'    {k}: {str(v).lower() if isinstance(v, bool) else v}\n' for k, v in cfg.items()) + '---\n'
    out.append(head + 'sankey-beta\n' + '\n'.join(rows))
json.dump(out, sys.stdout)
