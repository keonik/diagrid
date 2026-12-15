#!/usr/bin/env python3
"""Mutated copies of the info diagram corpus sources (or, with kind=structure, random info
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_info.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+') + ['%% c', '%%{init: {"x":1}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '\r\n', '\r', 'é', '日本', ' ', '\xa0', '😀', '#amp;', '#35;', '#foo;', '#quot;', '<b>x</b>', '<a href="x">', 'info', 'showInfo', 'info showInfo', 'title', 'title x', 'title\tx  y', 'accTitle', 'accTitle: t', 'accTitle:', 'accDescr', 'accDescr: d', 'accDescr {', 'accDescr {\nx\n}', 'accDescr{x}', 'accDescr {}', 'accDescr {\n  a\n\n  b \n}', 'showinfo', 'INFO', 'infox', '%%', '%%x', 'info%%c', '\n\n', 'accDescr :  x  ']
stmts = ['info', 'info showInfo', 'showInfo', 'title {n}', 'title', 'accTitle: {n}', 'accTitle {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n  {m}\n}}', 'accDescr {{ {n} }}', '%% {n}', '', '---\n{n}: 1\n---', 'info {n}', 'title {n} %% c', 'accDescr: x %% c']
names = ['A', 'x y', 'Longer title', 'é', 'a-b', '1', '"q"', "it's", '#amp;']
heads = ['info', 'info', 'info showInfo', 'info\nshowInfo', '---\ntitle: T\n---\ninfo', '%% c\ninfo', 'info showInfo\ntitle t', '\ninfo', 'infoo', 'showInfo']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(0, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/info.json'))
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
