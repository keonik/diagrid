#!/usr/bin/env python3
"""Generate flowchart texts of a given size for benchmarking.
   usage: gen_flowcharts.py KIND N [seed] > out.mmd      KIND: dag | tree | layers | clusters"""
import random, sys
kind, n = sys.argv[1], int(sys.argv[2])
random.seed(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
SHAPES = ['{}[{}]', '{}({})', '{}{{{}}}', '{}([{}])', '{}[[{}]]', '{}[({})]', '{}(({}))', '{}{{{{{}}}}}']
WORDS = ['load', 'parse', 'check', 'route', 'build', 'emit', 'queue', 'cache', 'merge', 'split', 'retry', 'audit']
def node(i):
    s = random.choice(SHAPES)
    return s.format(f'n{i}', f'{random.choice(WORDS)} {i}')
out = ['flowchart TD']
declared = set()
def ref(i):
    if i in declared:
        return f'n{i}'
    declared.add(i)
    return node(i)
def link(a, b):
    r = random.random()
    arrow = '-->' if r < 0.7 else ('-.->' if r < 0.85 else '==>')
    lab = f'|{random.choice(WORDS)}|' if random.random() < 0.15 else ''
    return f'  {ref(a)} {arrow}{lab} {ref(b)}'
if kind == 'dag':
    for i in range(1, n):
        out.append(link(random.randrange(max(0, i - 30), i), i))
        if random.random() < 0.5 and i > 3:
            out.append(link(random.randrange(0, i), i))
elif kind == 'tree':
    for i in range(1, n):
        out.append(link((i - 1) // 3, i))
elif kind == 'layers':
    width = max(3, int(n ** 0.5))
    for i in range(width, n):
        base = (i // width - 1) * width
        out.append(link(base + random.randrange(width), i))
        if random.random() < 0.6:
            out.append(link(base + random.randrange(width), i))
elif kind == 'clusters':
    per = 8
    groups = max(1, n // per)
    for g in range(groups):
        out.append(f'  subgraph g{g} [Group {g}]')
        for j in range(per):
            i = g * per + j
            if j:
                out.append(link(i - 1, i))
        out.append('  end')
        if g:
            out.append(link((g - 1) * per + per - 1, g * per))
            if random.random() < 0.4:
                out.append(link(random.randrange(0, g * per), g * per + random.randrange(per)))
print('\n'.join(out))
