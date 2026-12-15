#!/usr/bin/env python3
"""Mutated copies of the use case diagram corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure|wide] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&$+') + [
    '-->', '<--', '--', '--o', 'o--', '--x', 'x--', '---', '--->', '<---', '..>', '..> : include', '..> : extend', '--|>', ' -- ', ' --> ', ' <-- ',
    '<<', '>>', '<<Human>>', ':::', ':::hot', ',', '@{', '}', '@{ type: hollow }', '@{ icon: user }', '@{ business: true }', '@{ type: package }',
    '@{ animate: true }', '@{ animation: fast }', 'e1@', ' e2@', 'actor ', 'actor A', 'actor A, B', 'systemBoundary B', 'systemBoundary "T"', 'end', 'direction LR',
    'direction TD', 'direction BT', 'direction XX', 'note for A "x"', 'note for', 'json J@{ "a": 1 }', 'json J@{ "a": [1, {"b": null}], "a": 2 }', 'json', 'classDef c fill:#f00',
    'classDef a,b fill:#fff, stroke:#000', 'class A hot', 'class A,B hot,big', 'style A fill:#f96', 'style A fill:#f96;', 'style e1 stroke-width:2px',
    'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', '%% c', '%%{init: {}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', 'usecase-beta', 'usecase-beta\n',
    '#amp;', '#35;', '#foo;', '#quot;', 'A(x)', 'A[x]', 'A("x y")', 'A(x y)', '"q"', "'q'", '"`md`"', '"`md', '`', 'allowmixing', 'package', 'rectangle', 'skinparam',
    'Include', 'EXTEND', 'include', 'true', 'false', 'TD', 'LR', 'for', 'note', 'class', 'style', 'json', 'actors', 'endpoint', 'my-node', '1.5px', '.5em',
    '\\,', '\r\n', '\r', 'é', '日本', ' ', '\u00a0', '😀', '\f', '_blank', 'A', 'B', 'C',
]
stmts = [
    'actor {n}', 'actor {n}, {m}', 'actor {n}("Label {n}")', 'actor {n}@{{ type: hollow }}', 'actor {n}@{{ icon: user }}', 'actor {n} <<Human>>', 'actor {n}:::hot', 'actor {n}:::hot,big',
    'actor {n} --> {m}', 'actor {n} -- {m}', 'actor "Quoted {n}"', 'actor "`md {n}`"', '{n}', '{n}(Label {n})', '{n}[Rect {n}]', '{n}("Quoted")', '{n}@{{ business: true }}', '{n} <<Core>>',
    '{n}:::hot', '{n}(x):::hot', '"{n} q"', '{n} --> {m}', '{n} <-- {m}', '{n} -- {m}', '{n} --- {m}', '{n} ---> {m}', '{n} --o {m}', '{n} o-- {m}', '{n} --x {m}', '{n} x-- {m}',
    '{n} -- label --> {m}', '{n} -- label -- {m}', '{n} -- label --o {m}', '{n} -- label --x {m}', '{n} <-- label -- {m}', '{n} o-- label -- {m}', '{n} x-- label -- {m}',
    '{n} e1@--> {m}', '{n} e2@-- {m}', 'e1@{{ animate: true }}', 'e1@{{ animation: slow }}', '{n} ..> : include {m}', '{n} ..> : extend {m}', '{n} --|> {m}', '{n} ..> {m}',
    'systemBoundary {n}\n  actor {m}\n  Uc{m}\nend', 'systemBoundary {n}("T")\n  {m}\nend', 'systemBoundary "{n} b" @{{ type: package }}\n  actor {m}\nend', 'systemBoundary {n}:::c\nend', 'systemBoundary {n}',
    'end', 'note for {n} "hi"', 'note for {n} hello world', 'json J{n}@{{ "k": "v", "n": [1,2], "o": {{"x": true}} }}', 'json J{n}@{{ "bad" }}', '{n} --> J{n}',
    'direction LR', 'direction TB', 'direction BT', 'direction RL', 'direction TD',
    'classDef c fill:#f00', 'classDef c,d fill:#f00,color:#fff', 'class {n} c', 'class {n},{m} c,d', 'style {n} fill:#f96,stroke:#333', 'style {n} stroke-width:2px',
    'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', '%% comment', '', '    ', '{n}@{{ type: hollow }}', '{n}@{{\n type: package\n}}', '{n}@{{ type: awesome, business: true }}',
]
names = ['A', 'B', 'C', 'User', 'Login', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'x', 'class', 'note', 'style', 'end', 'json', 'actor', 'include', 'package', 'Shop', 'e1', 'edge', 'hot']
if kind in ('structure', 'wide'):
    if kind == 'wide':
        names = ['N%d' % i for i in range(40)] + ['A', 'B', 'Login', 'User']
    out = []
    for _ in range(per):
        head = random.choice(['usecase-beta', 'usecase-beta', 'usecase-beta', '---\ntitle: T\n---\nusecase-beta', '%% c\nusecase-beta'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/usecase.json'))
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
