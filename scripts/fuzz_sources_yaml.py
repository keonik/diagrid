#!/usr/bin/env python3
"""Mutated copies of the yaml diagram corpus sources (or, with kind=structure, random yaml
diagrams: statements, then a generated YAML document), for differential fuzzing against
Mermaid's parser.
   usage: fuzz_sources_yaml.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+!~') + [
    '%% c', '%%{init: {"x":1}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '\r\n', '\r', 'é', '日本', ' ', '\xa0', '﻿', '😀', ' ',
    'yaml', 'yaml-beta', 'yaml-', 'yamlx', '- ', '  - ', '-\n', '- - ', 'key: ', 'k: v', ': ', ':', '? ', '? a', '! ', '!!str ', '!tag', '&a ', '&a\n', '*a', '*a ', '&b *a', '&a &b ', '--- ', '---\n', '...', '...\n', '--- x', '... x', '# c', ' # c', '#c', '|', '|-', '>+', '|2', '> \n  x', '|\n  a\n  b\n', '>\n  a\n\n  b\n', '"a"', "'a'", '"a\\n"', '"\\u00e9"', '"\\x"', "'a''b'", '"', "'", '{', '}', '[', ']', '[a, b]', '{a: 1}', '{a: 1, b: [2]}', '{ a: &x 1, b: *x }', '[&x 1, *x]', '{a, b}', '{a: }', '[,]', '[a,,b]', '{? a: 1}',
    'true', 'false', 'null', '~', 'True', 'NULL', '1', '-1', '1.5', '1e3', '0x1f', '0o17', '0b11', '.inf', '-.inf', '.nan', '.5', '1.', '+1', '1_000', '0777', '@a', '`a', '%a', '<<: *a', '__proto__: 1', 'constructor: 1', 'prototype: x',
    'direction TB', 'direction TD', 'direction BT', 'direction LR', 'direction RL', 'direction', 'direction XX', 'direction: x', 'classDef a fill:#f00', 'classDef a,b fill:#f00,stroke:#333', 'classDef', 'classDef a', 'class a b', 'class a,b hot', 'class x[0] hot', 'class ["a b"] hot', 'class $ hot', 'class a.b[1].c hot', 'class a,', 'class', 'class a', 'class: x', 'style a fill:#f00', 'style $ stroke:#333', 'style a,b fill:red', 'style', 'style a', 'a@{ view: collapsed }', 'a@{ view: expanded }', '$@{ view: collapsed }', '$@{ view: expanded }', 'a@{view: collapsed}', 'a@{ view: other }', 'a@{ view: collapsed', 'a@{ x: 1 }', 'a@{}', 'a[0]@{ view: collapsed } x', 'accTitle: T', 'accTitle', 'accTitle:', 'accDescr: D', 'accDescr {\nx\n}', 'accDescr {', 'accDescr{x}', 'accDescr', 'accDescr: x', '\t', '  ', '    ', '\n\n', '\n  ', '\n    ', '\n\t']
stmts = ['direction TB', 'direction LR', 'direction RL', 'direction BT', 'direction TD', 'classDef hot fill:#fff5ad,stroke:#ca8a04', 'classDef hot,cold fill:#f00', 'class {n} hot', 'class {n},{m} hot', 'class {n}[0] hot', 'class {n}.{m} cold', 'class ["{n} {m}"] hot', 'style {n} fill:#f00', 'style {n}[1].{m} stroke:#333,stroke-width:2px', 'style $ fill:#eee', '{n}@{{ view: collapsed }}', '{n}[0]@{{ view: collapsed }}', '{n}@{{ view: expanded }}', '$@{{ view: expanded }}', '$@{{ view: collapsed }}', 'accTitle: {n}', 'accDescr: {n} {m}', 'accDescr {{\n  {n}\n  {m}\n}}', '%% {n}', '', 'classDef {n} fill:#f00', 'class {n} {m}', '%%{{init: {{"theme": "dark"}}}}%%']
names = ['fruits', 'a', 'b', 'name', 'x y', 'é', 'k-1', '$', 'class', 'style', 'direction', 'items', 'id', '"q"', 'a.b', 'default', '0', 'true', 'null', '1', '*x', '&x', '? a', 'a: b', '-', 'x#y', 'x #y', '%a', '@a', '[a]', '{a}', '0x1f', '.inf', '__proto__']
scalars = ['1', '2.5', 'hello', 'true', 'null', '~', '"quoted: x"', "'single'", '0x1f', '.inf', '.nan', '-0', '1e3', 'a b c', 'a#b', 'a #b', '"é"', '"a\\tb"', 'x: y', '*x', '&x v', '&y', '[1, 2]', '{a: 1}', '|\n{i}  l1\n{i}  l2', '>-\n{i}  l1\n{i}  l2', '- x', '? q', '!t v', '@x', '%x', '"unclosed', '']
def key():
    return random.choice(names)
def doc(depth, ind, anchors):
    pad = ' ' * ind
    out = []
    kind = random.choice(['map', 'map', 'seq', 'flow', 'scalar']) if depth < 4 else random.choice(['scalar', 'flow'])
    if kind == 'scalar':
        return [pad + random.choice(scalars).replace('{i}', pad)]
    if kind == 'flow':
        return [pad + random.choice(['[1, 2, [3]]', '{a: 1, b: {c: 2}}', '{ a: &x 1, b: *x }', '[&x 1, *x, {k: *x}]', '[]', '{}', '[a,\n' + pad + ' b]', '{a: [1,\n' + pad + '  2]}', '{"a": "b", c: d}'])]
    n = random.randint(1, 4)
    for _ in range(n):
        anchor = ''
        if random.random() < 0.25:
            nm = random.choice(['x', 'y', 'a1', 'n-1'])
            anchor = ' &' + nm
            anchors.append(nm)
        if kind == 'map':
            k = key()
            r = random.random()
            if r < 0.35 and depth < 4:
                out.append(f'{pad}{k}:{anchor}')
                out.extend(doc(depth + 1, ind + random.choice([2, 2, 2, 1, 4]), anchors))
            elif r < 0.5 and anchors:
                out.append(f'{pad}{k}: *{random.choice(anchors)}')
            else:
                out.append(f'{pad}{k}:{anchor} ' + random.choice(scalars).replace('{i}', pad))
        else:
            r = random.random()
            if r < 0.3 and depth < 4:
                out.append(f'{pad}-{anchor}')
                out.extend(doc(depth + 1, ind + random.choice([2, 2, 1, 4]), anchors))
            elif r < 0.4:
                out.append(f'{pad}- {key()}: {random.choice(scalars).replace("{i}", pad)}')
                if random.random() < 0.5:
                    out.append(f'{pad}  {key()}: 1')
            elif r < 0.5 and anchors:
                out.append(f'{pad}- *{random.choice(anchors)}')
            else:
                out.append(f'{pad}-{anchor} ' + random.choice(scalars).replace('{i}', pad))
        if random.random() < 0.1:
            out.append(pad + random.choice(['# c', '', '  # c']))
    return out
heads = ['yaml', 'yaml', 'yaml-beta', 'yaml', '---\ntitle: T\n---\nyaml', '---\nconfig:\n  json:\n    collapseDepth: 1\n---\nyaml', '%% c\nyaml', '\nyaml', 'yaml %% c', 'yaml\n', 'yaml\n\n', '%%{init: {"theme": "dark"}}%%\nyaml', 'ya%%{init: {}}%%ml', ' yaml', 'yaml  ']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(0, 4)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '', '', '  ']) + random.choice(stmts).format(n=n, m=m))
        sep = random.choice(['', '', '---\n', '  ---\n', '--- \n', '---  # c\n'])
        lines = doc(0, random.choice([0, 0, 0, 2]), [])
        tail = random.choice(['', '', '\n...', '\n...\n', '\n---\nb: 1', '\n\n# end\n'])
        out.append(head + '\n' + '\n'.join(body) + ('\n' if body else '') + sep + '\n'.join(lines) + tail + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/yaml.json'))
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
