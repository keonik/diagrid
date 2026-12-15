#!/usr/bin/env python3
"""Mutated copies of the xychart corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+0') + ['xychart-beta', 'xychart', 'xychart horizontal', 'xychart-beta vertical', 'Horizontal', 'horizontal', 'title', 'title x', 'title "T 1"', 'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'x-axis', 'x-axis a', 'x-axis [a, b, c]', 'x-axis a [b,c]', 'x-axis 0 --> 10', 'x-axis T 1 --> 2', 'x-axis "T" -3.5 --> .25', 'y-axis', 'y-axis y 0 --> 100', 'y-axis [a]', '-->', '--->', 'bar', 'bar [1,2,3]', 'bar n [1, 2]', 'line [1 "a", 2 "b"]', 'line "n" [.5, -1, +2]', '[', ']', ',', '1', '-1', '+1', '.5', '1.', '1e3', '01', 'a b', '"', '"x"', '"`md`"', '`x`', '#amp;', '#35;', '#foo;', '%% c', '%%{init: {}}%%', '%%{init: {"xyChart":{"width":300}}}%%', '---\n', '---\ntitle: T\n---\n', ';', '\r\n', '\r', '\u2028', 'é', '日本', '😀', '(', ')', '<br>']
stmts = ['title {n}', 'title "{n} x"', 'title', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n}}', 'x-axis [{n}, {m}, c]', 'x-axis {n} [a, "b c", d]', 'x-axis {n}', 'x-axis {v} --> {v}0', 'x-axis {n} {v} --> {v}', 'x-axis -{v}.5 --> +{v}', 'y-axis {n} {v} --> {v}00', 'y-axis {n}', 'y-axis', 'bar [{v}, {v}, {v}]', 'bar {n} [{v}.5, {v}]', 'bar "{n}" [{v}]', 'line [{v}, {v} "{n}", {v}]', 'line {n} [{v}, -{v}.5, .{v}]', 'line [{v},]', 'line [{v}', 'bar {v}]', 'bar [{v} "x" "y"]', 'bar [{v}, {v}', 'bar [a]', 'horizontal', 'xychart-beta', '%% {n}', '', '{n} %% c', ';', 'bar [{v}]; line [{v}]', 'bar [{v}] line [{v}]', 'x-axis [{n}]']
names = ['A','B','jan','x y','é','a-b','#amp;','q: r','1','Q1 2024']
vals = ['1','2','3','4','0','5','10','100']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['xychart-beta', 'xychart-beta', 'xychart', 'xychart-beta horizontal', '---\ntitle: T\n---\nxychart-beta', '%% c\nxychart-beta', 'xychart-beta vertical'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m, v=random.choice(vals)))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/xychart.json'))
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
