#!/usr/bin/env python3
"""Mutated copies of the radar corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+0') + ['radar-beta', 'radar-beta:', 'radar-beta :', 'radar-betax', 'title', 'title x', 'titleX', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'axis', 'axis a, b, c', 'axis a["A"], b', 'axis maxi', 'axis max', 'axis min-1', 'axisB', 'curve', 'curve c{1, 2, 3}', 'curve c["L"]{a: 1, b: 2}', 'curve c{a 1, b 2}', 'curve c{\n1,\n2\n}', 'curve c{1, a: 2}', 'curve c{}', 'curve c{1,}', 'ticks 3', 'ticks 100', 'ticks', 'max 10', 'min 2', 'max 0', 'showLegend false', 'showLegend true', 'showLegend', 'graticule polygon', 'graticule circle', 'graticules', 'circles', 'true', '{', '}', '[', ']', ',', ':', '1', '01', '1.', '1.5', '1.5.2', '-1', '.5', '1e3', '"', '"x"', "'y'", '"`md`"', '#amp;', '#35;', '%% c', '%%{init: {}}%%', '---\n', '---\ntitle: T\n---\n', ';', '\r\n', '\r', '\u2028', 'é', '日本', '😀', '<br>', 'a-', '-a', 'a-b']
stmts = ['title {n}', 'title', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n}}', 'axis {n}, {m}', 'axis {n}["{m}"], {m}', 'axis {n}["{m}"', 'axis {n}[{m}]', 'axis', 'axis {n} {m}', 'curve {n}{{{v}, {v}}}', 'curve {n}["{m}"]{{{v}, {v}, {v}}}', 'curve {n}{{ A: {v}, B: {v} }}', 'curve {n}{{ A {v}, B {v} }}', 'curve {n}{{\n  {v},\n  {v}\n}}', 'curve {n}{{{v}.5, {v}}}', 'curve {n}{{{v}', 'curve {n}{{A: {v}, {v}}}', 'curve {n}', 'ticks {v}', 'max {v}', 'min {v}', 'max {v}.5, min {v}', 'showLegend {tf}', 'graticule {gr}', 'ticks {v} max {v} min {v}', 'showLegend {tf}, ticks {v}', 'axis A, B, C', 'axis {n}, {m} curve {n}{{{v},{v}}}', '%% {n}', '', '{n} %% c', ';', 'radar-beta', 'curve c{{1,2,3}}', 'curve d{{C: 1, B: 2, A: 3}}']
names = ['A','B','C','a b','é','a-b','#amp;','q: r','1','max','circle','axisB']
vals = ['1','2','3','4','0','5','10','100']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['radar-beta', 'radar-beta', 'radar-beta:', 'radar-beta :', '---\ntitle: T\n---\nradar-beta', '%% c\nradar-beta'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m, v=random.choice(vals), tf=random.choice(['true','false','maybe']), gr=random.choice(['circle','polygon','square'])))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/radar.json'))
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
