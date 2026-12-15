#!/usr/bin/env python3
"""Mutated copies of the treeView corpus sources (or, with kind=structure, random treeView
diagrams), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_treeview.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('"\'`:#%/\\()[]{}-_.;, \t\n\r*<>=|&~') + [
    '    ', '  ', '\t', ' :::', ' :::x', ':::', '::: cls', ' icon(', ' icon(a)', ' icon(a:b)', ' icon()', ' icon(none)', ' icon(a b)', 'icon(', ' ## ', ' ##', '##', ' ## note',
    '├── ', '└── ', '│   ', '┣━━ ', '┗━━ ', '┃   ', '├', '└', '│', '─', '━', '┣', '┗', '┃', '├──', '└──',
    'title ', 'title', 'title x', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'accDescr', '%% c', ' %% c', '%%{init: {"treeView": {"showIcons": true}}}%%',
    '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\nconfig:\n  theme: dark\n---\n', 'treeView-beta', 'treeView-beta ', 'treeView-betax', 'treeView', 'treemap',
    '#amp;', '#35;', '#foo;', '#a;b', '#', '"a b"', "'a b'", '"`md`"', '`x`', '"', "'", 'a/', 'a b/', '/', '..', '.hidden', '<b>x</b>', '<a href="x">', '="x"', 'é', '日本', '😀', ' ', ' ', '﻿',
    'style a:#b;', 'classDef a fill:#f;', 'style', 'classDef',
]
names = ['a', 'b', 'src/', 'index.js', 'my file.txt', 'README.md', '"quoted name"', "'single'", '"dir/"', '.git/', 'x/y', 'title.txt', 'icon(x)', ':::z', '##q', 'é', '`md`', '"`md`"', 'a#amp;b', '#35;', 'style:#a;', 'accTitle', 'treeView-beta']
anns = [' :::highlight', ' :::a', ' ::: b', ' icon(folder)', ' icon(logos:react)', ' icon()', ' icon(none)', ' icon(a b)', ' ## desc', ' ##', ' ## d ## e', ' :::a icon(x) ## y', ' ## y :::a', ' icon(x) :::a', ' %% c']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['treeView-beta', 'treeView-beta', 'treeView-beta', '---\ntitle: T\n---\ntreeView-beta', '%% c\ntreeView-beta', '  treeView-beta', 'treeView-beta '])
        lines = []
        if random.random() < 0.3:
            lines.append(random.choice(['title My Tree', 'title', 'accTitle: A', 'accDescr: D', 'accDescr {\n  a\n  b\n}', 'title X %% c']))
        depth = 0
        box = random.random() < 0.25
        for _ in range(random.randint(1, 9)):
            depth = max(0, min(depth + random.choice([-2, -1, 0, 0, 1, 1, 2]), 6))
            n = random.choice(names)
            if random.random() < 0.3: n = n.rstrip('/') + '/'
            a = ''.join(random.choice(anns) for _ in range(random.choice([0, 0, 0, 1, 1, 2])))
            if box:
                pre = ('│   ' * max(depth - 1, 0)) + random.choice(['├── ', '└── ', '┣━━ ', '┗━━ ']) if depth else random.choice(['', '├── ', '└── '])
            else:
                pre = random.choice([' ', '  ', '\t', '    '])[0:1] * 0 + (random.choice(['  ', '    ', '\t', ' ']) * depth)
            lines.append(pre + n + a + random.choice(['', '', '', ' ', ' %% c']))
        out.append(head + '\n' + random.choice(['\n', '\n', '\r\n']).join(lines) + random.choice(['', '\n', '\n\n', '  ']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/treeview.json'))
srcs = [c['source'] for c in corpus if len(c['source']) < 3000]
out = []
for src in srcs:
    for _ in range(per):
        s = src
        for _ in range(random.randint(1, max_edits)):
            if not s:
                break
            r = random.random(); i = random.randrange(len(s) + 1)
            if r < 0.3:
                s = s[:i] + s[i + random.randint(1, 4):]
            elif r < 0.6:
                s = s[:i] + random.choice(pool) + s[i:]
            elif r < 0.75:
                lines = s.split('\n')
                if len(lines) > 1:
                    a, b = random.sample(range(len(lines)), 2); lines[a], lines[b] = lines[b], lines[a]; s = '\n'.join(lines)
            elif r < 0.85:
                lines = s.split('\n'); k = random.randrange(len(lines)); lines.insert(k, lines[k]); s = '\n'.join(lines)
            elif r < 0.93:
                s = s[:i]
            else:
                s = s[:i] + random.choice(pool) + s[i + 1:]
        out.append(s)
json.dump(out, sys.stdout)
