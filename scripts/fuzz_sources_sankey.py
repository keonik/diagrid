#!/usr/bin/env python3
"""Mutated copies of the sankey diagram corpus sources (or, with kind=structure, random sankey
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_sankey.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('",\n\r\t #%-.:;\'`*<>=/\\ 1xe+&$()[]{}') + [
    '""', '"""', 'sankey', 'sankey-beta', 'Sankey', 'SANKEY', 'sankey-betax', 'sankeyx', '\n\n', ' \n', 'é', '日', '😀', '#amp;', '#35;', '#x;',
    'Infinity', '-Infinity', 'NaN', '1e999', '1e-999', '0x10', '.5', '5.', '+3', '-0', '1;', '1 2', '%% c', '%%{init: {"sankey":{"showValues":false}}}%%',
    '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\ntitle: ""\n---\n', 'title x', 'accTitle: t', '`a b`', '"`md`"', '__proto__', 'constructor', '\x00', '\x7f', '\u2028', '\u00a0',
]
stmts = [
    '{n},{m},{k}', '"{n} x",{m},{k}', '{n},"{m}",{k}', '"",{m},{k}', '{n},{m},"{k}"', '"{n}""q""",{m},{k}', '{n},{m}', '{n},{m},{k},{n}', '{n}', '', '  ', '%% c',
    '{n} , {m} , {k}', '"{n}" ,{m},{k}', '"{n}"x,{m},{k}', '"multi\nline",{m},{k}', '{n},{m},{k};', '`{n}`,{m},{k}', '"`{n}`",{m},{k}', '"{n}",,{k}',
]
names = ['a', 'b', 'c', 'Coal', 'é', 'a b', 'sankey', 'x,y', '__proto__', '1', '', '`z`', ' sp ', 'Sankey-beta']
heads = ['sankey', 'sankey', 'sankey-beta', '---\ntitle: T\n---\nsankey', '%% c\nsankey', 'sankey\n', 'SANKEY', 'sankeyx', 'Sankey']
if kind == 'structure':
    out = []
    ks = ['0', '1', '7', '16', '1.5', '-2', 'x', '1e3', '1e999', '', ' 5 ', '.5', '5.', '1e', '1e+', '+1', '0x1', 'Infinity', '-Infinity', '1,5']
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(1, 7)):
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=random.choice(names), m=random.choice(names), k=random.choice(ks)))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/sankey.json'))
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
