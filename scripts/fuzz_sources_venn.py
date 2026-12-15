#!/usr/bin/env python3
"""Mutated copies of the venn diagram corpus sources (or, with kind=structure, random venn
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_venn.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('[]():;,"\'#%-.|~?`*<>=/\\ \n\t1x@&$+}{eE') + [
    'venn-beta', 'VENN-BETA', 'set ', 'Set ', 'set A', 'set "A b"', 'set A["x"]', 'set A[x]', 'set A[ x ]', 'set A[]', 'set A["]', 'set A:5', 'set A: 2.5', 'set A:-1', 'set A:.5', 'set A:1e3',
    'union A,B', 'union A', 'union A,A', 'union A , B ["l"] : 3', 'union Z,A', 'union', 'text A a1', 'text A,B t', 'text A 12', 'text A 12["x"]', 'text A "t 1"["l"]', 'text', '  text t1', '\n  text t1',
    'style A fill:#f00', 'style A fill: red, color: blue', 'style A,B stroke-width: 2px', 'style A fill: "x y"', 'style A fill: rgb(1,2,3)', 'style A fill: rgba(1, 2, 3, 0.5)', 'style A fill:#f00;', 'style A fill', 'style A :', 'style',
    'title', 'title T', 'title "T"', 'title `md`', 'title\n', 'title a;b', 'title a#b', 'title a#35;b', '%% c', 'x %% c', '%%{init: {"venn":{}}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    '"`md`"', '["`md`"]', '#amp;', '#35;', '#foo;', '#fff', '#ff', '+', '-', '#', '$', '*', '\r\n', '\r', 'é', '日本', '\u00a0', '\u2028', '\u2029', '😀', '<b>x</b>', '<a href="x">', '__proto__', 'constructor', 'toString',
]
stmts = [
    'set {n}', 'set {n}["l {n}"]', 'set {n}[l {n}]', 'set {n}:{k}', 'set {n}["l"]:{k}', 'set "{n} x"', 'set "{n}"', 'union {n},{m}', 'union {n},{m}:{k}', 'union {n}, {m}["l"]', 'union {n},{m},{m}:{k}',
    'union {n}', 'union {n},{n}', 'text {n} t_{m}', 'text {n},{m} t_{m}["lbl"]', 'text {n} {k}', 'text {n} "t {m}"', 'text {n} t_{m} ["x"]', '  text t_{m}', '  text t_{m}["x"]', '    text {k}',
    'style {n} fill:#f00', 'style {n},{m} fill: red, stroke-width: 2', 'style {n} color: "a b"', 'style {n} fill: rgb(1,2,3), stroke: #123456', 'style {n} fill-opacity: .5', 'style {n} fill: x, fill: y',
    'title T {n}', 'title "{n}"', 'title', '%% comment', '', '{n}', 'set', 'union ,', 'style {n}', 'set {n}:', 'set {n}[', 'set "{n}', 'text', 'text {n}',
]
names = ['A', 'B', 'C', 'Duck', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'set', 'text', 'style', 'union', 'title', 'Set', '__proto__', 'A b']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['venn-beta', 'venn-beta', '---\ntitle: T\n---\nvenn-beta', '%% c\nvenn-beta', 'venn-beta title X'])
        body = []
        pool_names = random.sample(names, random.randint(1, 4))
        if random.random() < 0.85:
            for n in pool_names:
                body.append(random.choice(['', '  ']) + random.choice(['set {n}', 'set {n}', 'set {n}["l"]', 'set {n}:{k}', 'set "{n}"']).format(n=n, k=random.choice(['1', '10', '2.5'])))
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(pool_names), random.choice(pool_names)
            st = random.choice(stmts if random.random() < 0.1 else stmts[:-9])
            body.append(random.choice(['', '  ', '    ']) + st.format(n=n, m=m, k=random.choice(['1', '10', '2.5', '0', '-3', '.5', '1e2', '007'])))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/venn.json'))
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
