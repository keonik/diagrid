#!/usr/bin/env python3
"""Mutated copies of the quadrant chart corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+0') + ['quadrantChart', 'title', 'title x', 'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'x-axis', 'x-axis a --> b', 'x-axis a -->', 'x-axis a ---> b', 'y-axis', 'y-axis lo --> hi', ' --> ', '-->', 'quadrant-1', 'quadrant-2 x', 'quadrant-3 y', 'quadrant-4 z', 'classDef c radius: 5', 'classDef', 'classDef a,b color: #fff', ':::c', ':::', ': [', ': [0.5, 0.5]', ']', '[', ',', '0.3', '1', '0', '0.', '01', '1.5', '0x5', '0a5', '.5', 'radius: 10', 'color: #ff0000', 'color: ff0000', 'stroke-color: #f00', 'stroke-width: 2px', 'stroke-width: 2', 'radius: x', 'radius', '"', '"`', '`"', '"x"', '"`md`"', '#amp;', '#35;', '#foo;', '%% c', '%%{init: {}}%%', '---\n', '---\ntitle: T\n---\n', ';', '\r\n', '\r', '\u2028', 'é', '日本', '😀', '(', ')', '<br>', 'A: [0.1, 0.2]']
stmts = ['title {n}', 'title', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n}}', 'x-axis {n} --> {m}', 'x-axis {n}', 'x-axis {n} -->', 'x-axis', 'y-axis {n} --> {m}', 'y-axis {n} -->', 'quadrant-{v} {n}', 'quadrant-1', '{n}: [0.{v}, 0.{v}]', '{n}: [{v}, 0.{v}]', '{n}:[0.{v},0.{v}] radius: {v}', '{n}: [0.{v}, 0.{v}] color: #ff0000, stroke-color: #00f, stroke-width: {v}px', '{n}:::c: [0.{v}, 0.{v}]', '{n}:::: [0.1, 0.2]', 'classDef c radius: {v}, color: #fff', 'classDef c,d radius: {v}', 'classDef {n} radius: 3', '"{n} x": [0.2, 0.3]', '"`{n}`": [0.2, 0.3]', '"{n}: [0.2, 0.3]', '{n}: [0.{v}, 0.{v}', '{n}: [0.{v} 0.{v}]', '{n}: 0.1, 0.2', '{n} ({m}): [0.5, 0.5]', '%% {n}', '', '{n} %% c', '{n}: [0.5, 0.5] %% c', '{n}', ';', '{n}: [0.5, 0.5]; {m}: [0.1, 0.1]']
names = ['A','B','Campaign A','x y','é','a-b','#amp;','q: r','1']
vals = ['1','2','3','4','0','5','10']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['quadrantChart','quadrantChart','quadrantchart','---\ntitle: T\n---\nquadrantChart','%% c\nquadrantChart','%%{init: {"quadrantChart":{"chartWidth":300}}}%%\nquadrantChart'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m, v=random.choice(vals)))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/quadrant.json'))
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
