#!/usr/bin/env python3
"""Mutated copies of the ishikawa diagram corpus sources (or, with kind=structure, random ishikawa
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_ishikawa.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('[]():;,"\'#%-.|~?`*<>=/\\ \n\t1x@&$+}{eE') + [
    'ishikawa-beta', 'ishikawa', 'ISHIKAWA-BETA', 'Ishikawa', 'ishikawa-betax', 'ishikawas', '  ', '    ', '\t', '\t\t', '\n\n', '\n  \n', ' \n', '%% c', 'x %% c', '%%', '%%{init: {"ishikawa":{"diagramPadding":3}}}%%', '%%{wrap}%%',
    '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '&amp;', '<br>', '<br/>', '<b>x</b>', '<a href="x">', '"`md`"', 'style a fill:#f00;', 'classDef x fill:#f00;', 'é', '日本', '\u00a0', '\u2028', '\u2029', '\r\n', '\r', '😀', 'title', 'accTitle: x', '__proto__',
]
names = ['Effect', 'Cause A', 'Cause B', 'Sub 1', 'x', 'a b c', '"q"', 'ishikawa', 'ishikawa-x', 'Ishikawa', 'é', '1', '#35;', 'a %% b', '<br>', 'a;b', 'style x', ' ']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['ishikawa-beta', 'ishikawa-beta', 'ishikawa', '---\ntitle: T\n---\nishikawa-beta', '%% c\nishikawa-beta', 'ishikawa-beta Effect', 'ISHIKAWA-BETA'])
        body = []
        for _ in range(random.randint(0, 12)):
            ind = random.choice(['', ' ', '  ', '    ', '\t', '        ', '      '])
            r = random.random()
            if r < 0.08: body.append(random.choice(['', '  ', '%% x', '   %% y', '%%']))
            else: body.append(ind + random.choice(names))
        sep = random.choice(['\n', '\n', '\n', '\n\n', '\r\n'])
        out.append(head + random.choice(['\n', '\n', '\n\n', ' ']) + sep.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/ishikawa.json'))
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
