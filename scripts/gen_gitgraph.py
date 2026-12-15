#!/usr/bin/env python3
"""Generate a realistic git history of N commits for benchmarking: work on a main line, feature
branches that fork from it, get a few commits and merge back, some tags, cherry-picks, highlights.
   usage: gen_gitgraph.py N [seed] [direction=LR] > out.mmd"""
import random, sys
n = int(sys.argv[1])
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
direction = sys.argv[3] if len(sys.argv) > 3 else 'LR'
out = [f'gitGraph {direction}:']
made = 0
b = 0
picked = []
while made < n:
    out.append('  checkout main')
    for _ in range(random.randint(1, 3)):
        tag = f' tag: "v{made}"' if random.random() < 0.08 else ''
        typ = ' type: HIGHLIGHT' if random.random() < 0.03 else ''
        out.append(f'  commit id: "m{made}"{tag}{typ}')
        made += 1
    b += 1
    name = f'feature/{b}'
    out.append(f'  branch {name}')
    k = random.randint(1, 5)
    for j in range(k):
        out.append(f'  commit id: "f{b}-{j}"' + (' type: REVERSE' if random.random() < 0.05 else ''))
        made += 1
    picked.append(f'f{b}-0')
    out.append('  checkout main')
    if random.random() < 0.15 and len(picked) > 2:
        out.append(f'  cherry-pick id: "{picked[-2]}"')
        made += 1
    else:
        out.append(f'  merge {name}')
        made += 1
print('\n'.join(out))
