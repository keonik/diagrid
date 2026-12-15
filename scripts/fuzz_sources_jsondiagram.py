#!/usr/bin/env python3
"""Mutated copies of the jsondiagram diagram corpus sources (or, with kind=structure, random jsondiagram
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_jsondiagram.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+') + ['%% c', '%%{init: {"x":1}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '\r\n', '\r', 'é', '日本', ' ', '\xa0', '😀', '#amp;', '#35;', '#foo;', '#quot;', '<b>x</b>', '<a href="x">', 'json', 'json-beta', 'json-', 'jsonx', 'direction TB', 'direction TD', 'direction BT', 'direction LR', 'direction RL', 'direction', 'direction XX', 'classDef a fill:#f00', 'classDef a,b fill:#f00,stroke:#333', 'classDef', 'classDef a', 'class a b', 'class a,b hot', 'class x[0] hot', 'class ["a b"] hot', 'class $ hot', 'class a.b[1].c hot', 'class a,', 'class', 'class a', 'style a fill:#f00', 'style $ stroke:#333', 'style a,b fill:red', 'style', 'style a', 'a@{ view: collapsed }', 'a@{ view: expanded }', '$@{ view: collapsed }', '$@{ view: expanded }', 'a@{view: collapsed}', 'a@{ view: other }', 'a@{ view: collapsed', 'a@{ x: 1 }', 'a@{}', 'a[0]@{ view: collapsed } x', 'accTitle: T', 'accTitle', 'accTitle:', 'accDescr: D', 'accDescr {\nx\n}', 'accDescr {', 'accDescr{x}', 'accDescr', '%% c', '%%{init: {"json":{"collapseDepth":1}}}%%', '{', '}', '[', ']', ',', ':', '"a"', '"a\\n"', '"\\u00e9"', '"\\ud800"', '"\\x"', '"\t"', '"', '\\', '-', '-0', '01', '1.', '.5', '1e', '1e+5', '1E5', '0.5', 'true', 'false', 'null', 'True', 'nul', 'tru', '{"a":1}', '[1,2]', '{"a":{"b":[1,{"c":null}]}}', '[]', '{}', '[{}]', '[[]]', '"a":', '"a" :', ',}', ',]', '\r\n', '\n\n', ' ', '\t', '#', '//', '/*', '$', '@', '@{', '}%%', '%%{', '%%{x}%%']
stmts = ['direction TB', 'direction LR', 'direction RL', 'direction BT', 'direction TD', 'classDef hot fill:#fff5ad,stroke:#ca8a04', 'classDef hot,cold fill:#f00', 'class {n} hot', 'class {n},{m} hot', 'class {n}[0] hot', 'class {n}.{m} cold', 'class ["{n} {m}"] hot', 'style {n} fill:#f00', 'style {n}[1].{m} stroke:#333,stroke-width:2px', 'style $ fill:#eee', '{n}@{{ view: collapsed }}', '{n}[0]@{{ view: collapsed }}', '{n}@{{ view: expanded }}', '$@{{ view: expanded }}', '$@{{ view: collapsed }}', 'accTitle: {n}', 'accDescr: {n} {m}', 'accDescr {{\n  {n}\n  {m}\n}}', '%% {n}', '', '{{"{n}": 1, "{m}": [1, 2, {{"{n}": null}}]}}', '[1, "{n}", true]', '"{n}"', '123', 'null', '{{}}', '[]', '{{"{n}": {{"{m}": {{"{n}": []}}}}}}', '{{\n  "{n}": "x",\n  "{m}": {{ "k": 1.5e3 }},\n  "{n}": false\n}}', '[{{"{n}": 1}}, {{"{m}": 2}}]', '[[{{"{n}":1}}], [{{"{m}":2}}]]', 'classDef {n} fill:#f00', 'class {n} {m}']
names = ['fruits', 'a', 'b', 'name', 'x y', 'é', 'k-1', '$', 'class', 'style', 'direction', 'items', 'id', '"q"', 'a.b', 'default', '0']
heads = ['json', 'json', 'json-beta', 'json', '---\ntitle: T\n---\njson', '---\nconfig:\n  json:\n    collapseDepth: 1\n---\njson', '%% c\njson', '\njson', 'json showInfo', 'json\n', 'json\n\n']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(0, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/jsondiagram.json'))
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
