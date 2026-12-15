#!/usr/bin/env python3
"""Mutated copies of the treemap corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_treemap.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+_0') + [
    ':::', '::', ':', ',', ', ', ': ', ' : ', '"', "'", '""', "''", '"`a`"', '`', '%% c', '%%{init: {"treemap":{"valueFormat":"$,.2f"}}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    'treemap', 'treemap-beta', 'treemapx', 'title', 'title X', 'titleX', 'title  a   b %% c', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\n a  b\n\n c\n}', 'accDescr {', 'accDescr',
    'classDef', 'classDef a', 'classDef ab', 'classDef ab fill:#f00;', 'classDef ab fill:#f9f;stroke:#333;', 'classDef ab\n fill:#f00', 'classDef ab fill:#f00\\,x,color:red', 'classDef a,b x', ';',
    '#amp;', '#35;', '#foo;', '#f9f;', '1,000', '1_000', '1.5', '.', '..', '1,2,3', '1.2.3', '.5', '5.', '1e3', '-1', '+1', '1,', ',1', '0', '00', '1234567890123456789012', '9' * 320,
    '\n  ', '\n    ', '\n\t', '  ', ' \n', '\r\n', '\r', 'é', '日本', '😀', '<b>x</b>', '<span style="x">', '\u2028', '\u00a0',
    '"Root"', '"A": 10', '"B", 20', '"C":::cc', '"D": 5:::cc', '"A" "B"', '\n"X"\n', '\n  "Y": 1',
]
stmts = [
    '"{n}"', '  "{n}"', '    "{n}"', '"{n}": 10', '  "{n}": 20', '    "{n}": 30.5', '"{n}", 7', '"{n}" : 1', '"{n}":1', "'{n}': 4", '"{n}":::cc', '"{n}": 5:::cc', '  "{n}": 1,000',
    '"`**{n}**`": 3', '"{n} #amp; {m}": 2', '"{n}<br>{m}": 2', '"{n}\\n{m}": 2', '"{n}": 0', '"{n}": 1_0', '"{n}": .', '"{n}": 1.2.3', '"{n}"  ', '"{n}": 1 %% c', '"{n}" %% c',
    'classDef cc fill:#f96,stroke:#333', 'classDef cc fill:#f96;', 'classDef {m} fill:#f9f;stroke:#333;', 'classDef cc color:red\\, x', 'classDef cc', 'classDef cc  ', 'classDef c fill:#fff',
    'title {n}', 'title', 'title  {n}   {m}', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n\n  {m}\n}}', '%% {n}', '', '{n}', ': 1', '"{n}": ', '"{n}": x', '"{n}: 1', '{n}: 1',
    'treemap', 'treemap-beta', '"{n}": -1', '"{n}": 1;', '"{n}":::', '"{n}":::1a', '"{n}" :::cc', '"{n}":::cc x',
]
names = ['A', 'B', 'C', 'Root', 'x1', '_q', 'é', 'a b', 'a-b', '1a', 'o', 'class', 'title', 'cc']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['treemap', 'treemap-beta', 'treemap-beta', '---\ntitle: T\n---\ntreemap-beta', '%% c\ntreemap'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/treemap.json'))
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
