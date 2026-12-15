#!/usr/bin/env python3
"""Mutated copies of the mindmap corpus sources (or, with kind=structure, random mindmap
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_mindmap.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+') + [
    '((', '))', '-)', '(-', '{{', '}}', '[', ']', '(', ')', '"', '`', '"`', '`"', '::icon(', '::icon(fa fa-book)', ':::', ':::a b', ':::cls', '::icon()', '::icon(x',
    'mindmap', 'MINDMAP', 'Mindmap', 'mindmaps', '%% c', '%%', '%%{init: {"mindmap":{"colorBy":"depth"}}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n',
    '---\nconfig:\n  mindmap:\n    colorBy: depth\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '#quot;', '<br>', '<b>x</b>', '<a href="x">', '<span style="c">x</span>',
    '\r\n', '\r', 'é', '日本', ' ', '\u2003', '\u2028', '\u2029', '\u00a0', '😀', '**x**', '`x`', '- a', '1. a', 'style a fill:#f00;', 'classDef a fill:#f00;', '\n  ', '\n    ', '\n\n', '\n\n\n',
]
stmts = [
    '{n}', '{n}[{m}]', '{n}({m})', '{n}(({m}))', '{n})){m}((', '{n}){m}(', '{n}{{{{{m}}}}}', '{n}["{m}"]', '{n}["`{m}`"]', '{n}("{m}")', '{n}[{m}\n  more]',
    '[{m}]', '(({m}))', '{{{{{m}}}}}', ')){m}((', '){m}(', '-){m}(-', '"{m}"', '`{m}`',
    '::icon(fa fa-{m})', '::icon({m}:{n})', ':::{m}', ':::{m} {n}', ':::', '::icon()', '%% {m}', '', '{n} %% {m}', '{n}[{m}] %% c', '{n}:::{m}', '{n}::icon(x)',
    'mindmap', '{n}[', '{n}]', '{n}(', '{n})', '{n}{{', '{n}}}', '{n}[{m}', '{n}[{m}]]', '{n}[[{m}]]', '{n}[({m})]', '{n}[{m}](', '{n}[a"b"c]', '{n}["a" b]', '{n}[""]', '{n}[]',
]
names = ['A', 'B', 'root', 'Duck', 'a b', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'mindmap', 'icon', 'class', '#35;', '#foo;', 'a&amp;b', '日本', '<b>x</b>', 'x::y']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['mindmap', 'mindmap', 'mindmap', '---\ntitle: T\n---\nmindmap', '%% c\nmindmap', '---\nconfig:\n  mindmap:\n    colorBy: depth\n---\nmindmap', '\n\nmindmap'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['  ', '    ', '  ', '    ', '      ', '', '\t', '   ', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/mindmap.json'))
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
