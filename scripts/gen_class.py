#!/usr/bin/env python3
"""Generate a realistic class diagram of N classes for benchmarking: 4-10 members each (attributes
and methods with visibilities, types, a few static/abstract ones and generics), inheritance trees,
associations, compositions and dependencies, and a few namespaces.
   usage: gen_class.py N [seed] > out.mmd"""
import random, sys
n = int(sys.argv[1])
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
WORDS = ['Order', 'Customer', 'Invoice', 'Account', 'Payment', 'Cart', 'Item', 'Product', 'User', 'Session', 'Token', 'Report', 'Queue', 'Cache', 'Parser', 'Router']
TYPES = ['int', 'string', 'bool', 'double', 'Date', 'List~string~', 'Map~string, int~', 'UUID']
VIS = '+-#~'
out = ['classDiagram']
names = [f'{random.choice(WORDS)}{i}' for i in range(n)]
ns_count = max(1, n // 40) if n >= 20 else 0
ns_of = {}
for i in range(n):
    if ns_count and random.random() < 0.5:
        ns_of[i] = random.randrange(ns_count)
for k in range(ns_count):
    members = [i for i in range(n) if ns_of.get(i) == k]
    if not members:
        continue
    out.append(f'  namespace Pkg{k} {{')
    for i in members:
        out.append(f'    class {names[i]}')
    out.append('  }')
for i in range(n):
    lines = []
    for _ in range(random.randint(1, 5)):
        lines.append(f'    {random.choice(VIS)}{random.choice(TYPES)} {random.choice(WORDS).lower()}{random.randint(0, 9)}')
    for _ in range(random.randint(3, 5)):
        name = random.choice(WORDS).lower() + random.choice(['Get', 'Set', 'Run', 'Load', 'Save'])
        mark = random.choice(['', '', '', '$', '*'])
        lines.append(f'    {random.choice(VIS)}{name}({random.choice(["", "a: int", "x, y"])}){mark} {random.choice(TYPES)}')
    head = f'  class {names[i]}' + ('~T~' if random.random() < 0.05 else '')
    out.append(head + ' {')
    if random.random() < 0.08:
        out.append('    <<interface>>')
    out += lines
    out.append('  }')
for i in range(1, n):
    out.append(f'  {names[(i - 1) // 3]} <|-- {names[i]}')
for _ in range(n // 2):
    a, b = random.randrange(n), random.randrange(n)
    if a == b:
        continue
    arrow = random.choice(['-->', '*--', 'o--', '..>', '--', '..|>'])
    lab = f' : {random.choice(["has", "uses", "owns", "reads"])}' if random.random() < 0.4 else ''
    card = '' if random.random() < 0.7 else ' "1" '
    out.append(f'  {names[a]}{card} {arrow} {"\"*\" " if card else ""}{names[b]}{lab}')
print('\n'.join(out))
