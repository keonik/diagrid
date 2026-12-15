#!/usr/bin/env python3
"""Mutated copies of the Wardley corpus sources (or, with kind=structure, random Wardley
statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_wardley.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&$+') + [
    '->', '-->', '-.->', '+>', '+<', '+<>', "+'lbl'>", "+'lbl'<", "+'a'<>", '; label', ';', '@', '@0.5', ' / ', '[0.5, 0.5]', '[0.5]', '[1, 2]', '[300.0, 0.5]', '[0.5, 101.0]', '[1.5, 1.5]',
    '[0.0, 0.0]', '[1.0, 1.0]', 'label [10, 5]', 'label [-10, -5]', 'label [', '(build)', '(buy)', '(outsource)', '(market)', '(inertia)', 'inertia', 'build', 'buy', 'market',
    'component', 'component X [0.5, 0.5]', 'anchor U [0.9, 0.5]', 'size [900, 600]', 'size [1.5, 2]', 'evolution A -> B', 'evolution A@0.3 -> B / C -> D', 'evolve X 0.8', 'evolve', 'pipeline P {', 'pipeline P', '}', '{', '\n}',
    'note "n" [0.5, 0.5]', 'note', 'annotations [0.1, 0.9]', 'annotation 1, [0.5, 0.5] "t"', 'annotation', 'accelerator Z [0.5, 0.5]', 'deaccelerator Z [0.5, 0.5]',
    'title T', 'title', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'accDescr', '%% c', '%%{init: {"theme":"dark"}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    '#amp;', '#35;', '#foo;', '#quot;', 'wardley-beta', 'wardley-beta\n', 'Wardley-Beta', '\r\n', '\r', 'é', '日本', ' ', '😀', '"quoted"', "'single'", '"unclosed', '`md`', '"`md`"', '\\n', '0', '00', '12.', '.5',
]
stmts = [
    'component {n} [0.5, 0.5]', 'component {n} [0.6, 0.4] label [10, -5]', 'component {n} [0.3, 0.7] (build)', 'component {n} [0.3, 0.7] (market) inertia', 'component {n} [0.3, 0.7] (inertia)',
    'component "{n} x" [0.2, 0.2]', 'anchor {n} [0.95, 0.5]', 'anchor "{n}" [0.9, 0.1]', '{n} -> {m}', '{n} --> {m}', '{n} -.-> {m}', '{n} +> {m}', '{n} +<> {m}', "{n} +'flow'> {m}", '{n} -> {m}; label',
    '{n} +> {m} +<', '"{n}" "{m}"', '{n} {m}', 'evolve {n} 0.9', 'evolve {n} 120.0', 'pipeline {n} {{\n  component {m} [0.4]\n  component {n}x [0.7] label [1, 2]\n}}', 'pipeline {n} {{\n}}', 'pipeline {n} {{',
    'pipeline {n}\n{{\n component {m} [0.5]\n}}', 'note "{n}" [0.4, 0.4]', 'annotations [0.2, 0.8]', 'annotation 1, [0.5, 0.5] "{n}"', 'annotation 2, [50, 60] "{m}"', 'accelerator {n} [0.5, 0.5]', 'deaccelerator {n} [0.5, 0.5]',
    'size [1100, 800]', 'size [0, 0]', 'evolution Genesis -> Custom -> Product -> Commodity', 'evolution A@0.2 -> B@0.5 / C@0.9 -> D@1.0', 'evolution A', 'title {n} map', 'accTitle: {n}', 'accDescr: {m}', 'accDescr {{\n  multi\n  line\n}}',
    '%% comment', '', '{n}', 'component {n}', 'component {n} [0.5]', 'component {n} [1, 2]', 'buyer -> {n}', 'notebook [0.5, 0.5]',
]
names = ['A', 'B', 'C', 'Tea', 'Cup', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'size', 'note', 'build', 'Cup of Tea', 'title', 'label', 'P']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['wardley-beta', 'wardley-beta', 'wardley-beta', '---\ntitle: T\n---\nwardley-beta', '%% c\nwardley-beta', 'wardley-beta title X'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/wardley.json'))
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
