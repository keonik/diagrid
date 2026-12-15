#!/usr/bin/env python3
"""Mutated copies of the pie chart corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+0') + ['pie', 'showData', ' showData', 'title', 'title x', 'title  a   b', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', '"a" : 1', "'b' : 2.5", '"a"', ':', ': 1', '-1', '0', '01', '1.', '1.5.2', '.5', '1e3', '12.34', '"x\\"y"', '"', "'", '"a\\', '#amp;', '#35;', '#foo;', '%% c', '%%{init: {"pie":{"textPosition":0.5}}}%%', '---\n', '---\ntitle: T\n---\n', 'pie', ';', '\r\n', '\r', '\u2028', 'é', '日本', '😀', '`m`', '"`md`" : 3']
stmts = ['"{n}" : {v}', "'{n}' : {v}", '"{n}" : {v}.{v}', '"{n}" : -{v}', '"{n}" :', '"{n}"', '{n} : {v}', 'title {n}', 'title', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n}}', '%% {n}', '', '"{n}" : {v} "{n}" : {v}', '"{n}" : 0{v}', '"{n}" : {v}.', 'showData', 'pie', '"{n}": {v} %% c', '"a\\"{n}" : {v}', '"`{n}`" : {v}', '"#amp;{n}" : {v}']
names = ['A','B','Dogs','x y','é','a\\\\b','#quot;']
vals = ['1','2','10','0','3','99','5']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['pie','pie','pie showData','pie showData title T','---\ntitle: T\n---\npie','%% c\npie','pieChart'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m, v=random.choice(vals)))
        out.append(head + random.choice(['\n', ' ', '\n']) + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/pie.json'))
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
