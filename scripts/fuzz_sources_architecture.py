#!/usr/bin/env python3
"""Mutated copies of the architecture diagram corpus sources (or, with kind=structure, random
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_architecture.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|<>=/\\ \n\t1xLRTB_&$@') + [
    '--', '-->', '<--', '<-->', '-[', ']-', '-[label]-', '-[a b]->', '<-[x]-', ':R', ':L', ':T', ':B', 'L:', 'R:', 'T:', 'B:', 'a:R', 'L:b', '{group}',
    '(cloud)', '(server)', '(database)', '(disk)', '(internet)', '(logos:aws)', '(a b)', '()', '(', ')', '[Label]', '["Quoted [x]"]', "['single']", '[`md`]', '["`md`"]', '[]', '[ ]', '[a', 'a]',
    '"text"', "'text'", '"t\\"q"', '"unclosed', '"a\\\nb"', 'service', 'service a', 'service a(server)', 'service a[A]', 'service a "T"[L]', 'service a in g', 'group', 'group g', 'group g(cloud)[G]', 'group h in g',
    'junction', 'junction j', 'junction j in g', 'align row a b', 'align column a b c', 'align', 'align row', 'align row a', 'align diag a b', ' in ', ' in g', 'in', 'row', 'column',
    'title T', 'title', 'title  two  spaces', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'accDescr', '%% c', '%%{init: {"architecture":{"iconSize":60}}}%%', '%%{wrap}%%',
    '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\n---\n', '---', '--- \n', '#amp;', '#35;', '#foo;', '#nbsp;', 'architecture', 'architecture-beta', 'architecture-beta\n', 'Architecture-Beta',
    'architecture-betax', 'ARCHITECTURE', 'é', '日本', '😀', '\r\n', '\r', '\u00a0', '\u2028', 'Backend', 'Left', 'a-b', 'a--b', 'a-', '-a', '1a', '_x', '__proto__', 'constructor',
]
stmts = [
    'service {n}', 'service {n}(server)', 'service {n}(database)[Database {n}]', 'service {n}[Label]', 'service {n} "T"', "service {n} 'T'[x]", 'service {n}(cloud) in {m}', 'service {n} in {m}',
    'service {n}(logos:aws)[Cloud]', 'service {n}["Quoted [br]"]', 'service {n}[`md`]', 'service {n} "`md`"', 'group {n}', 'group {n}(cloud)[Group {n}]', 'group {n} in {m}', 'group {n}[G] in {m}',
    'junction {n}', 'junction {n} in {m}', '{n}:R -- L:{m}', '{n}:L --> R:{m}', '{n}:T <-- B:{m}', '{n}:B <--> T:{m}', '{n}:R -[label]- L:{m}', '{n}:R -[a b]-> L:{m}', '{n}:R <-["q"]-> L:{m}',
    '{n}{{group}}:R -- L:{m}', '{n}:R -- L:{m}{{group}}', '{n}{{group}}:R -- L:{m}{{group}}', '{n}:R -- R:{m}', '{n}:T -- T:{m}', '{n}:R--L:{m}', '{n}:R -- L:{m} extra',
    'align row {n} {m}', 'align column {n} {m}', 'align row {n} {m} {n}', 'align column {n}', 'title Title {n}', 'accTitle: Acc {n}', 'accDescr: Desc {n}', 'accDescr {{\n  multi\n  line\n}}',
    '%% comment', '', '{n}', '{n}:R', 'service', 'service {n} {m}', '{n} {m}',
]
names = ['a', 'b', 'c', 'db', 'api', 'g', 'h', 'j', 'x1', '_q', 'a-b', 'in', 'row', 'group', 'service', 'architecture', 'title', 'Left', 'bb', 'accTitle', 'accDescr']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['architecture-beta', 'architecture-beta', 'architecture', '---\ntitle: T\n---\narchitecture-beta', '%% c\narchitecture-beta', 'architecture-beta title X'])
        body = []
        for _ in range(random.randint(1, 9)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/architecture.json'))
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
