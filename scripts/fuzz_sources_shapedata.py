#!/usr/bin/env python3
"""Random flowcharts whose nodes carry shape data (`A@{ ... }`) and a few of the other
   statements, for differential fuzzing of the YAML reader and the model builder.
   usage: fuzz_sources_shapedata.py [count=3000] [seed=1] > sources.json"""
import json, random, sys
count = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)

KEYS = ['shape', 'label', 'icon', 'form', 'pos', 'img', 'constraint', 'w', 'h', 'x', 'y', 'view', 'labelType', 'step', 'animate', 'animation', 'curve', 'other', 'a b', '"q k"', "'s k'", 'shape:x', '1', 'null', 'true', '~', '?', '-', 'laneRole']
SHAPES = ['rect', 'hex', 'diam', 'circle', 'Rect', 'rounded', 'stadium', 'foo', 'lean_right', 'cyl', 'fork', 'doc', 'odd', 'text', 'icon', 'bpmn-start', '']
SCALARS = ['1', '0', '-3', '2.5', '1e3', '0x1f', '.inf', '.nan', 'true', 'False', 'null', '~', 'hello', 'a b', '"quoted"', "'single'", '"a\\nb"', '"a\\u00e9"', '"bad\\q"', "'it''s'", '`md`', '"`md`"', '[1, 2]', '{a: 1}', '[]', '{}', '- x', '&a x', '*a', '!t x', '@x', '%x', '|', '>', 'x #c', '#c', 'a:b', 'a: b', '[a', '{a', '"unclosed', "it's", 'é', '日本', 'x,y', 'fa:fa-x', 'https://x.y/z', '12px', ' 7 ']


def val():
    r = random.random()
    if r < 0.15:
        return random.choice(SHAPES)
    return random.choice(SCALARS)


def pair():
    k = random.choice(KEYS)
    if k == 'shape' and random.random() < 0.6:
        return 'shape: ' + random.choice(SHAPES[:12])
    sep = random.choice([': ', ': ', ':', ' : ', ':  '])
    return k + sep + val()


def data():
    n = random.randint(0, 4)
    pairs = [pair() for _ in range(n)]
    style = random.random()
    if style < 0.55:
        return '@{ ' + ', '.join(pairs) + random.choice([' }', '}', ',}', ' , }']) + random.choice(['', '', '@{ label: x }'])
    if style < 0.85:
        ind = random.choice(['  ', '    ', ' ', '\t'])
        return '@{\n' + '\n'.join(ind + p for p in pairs) + '\n' + random.choice(['', '  ', '    ']) + '}'
    if style < 0.95:
        return '@{\n  label: |\n    multi\n    line\n  ' + (pairs[0] if pairs else 'x: 1') + '\n}'
    return '@{ ' + '\n'.join(pairs) + ' }'


def line():
    r = random.random()
    nid = random.choice(['A', 'B', 'C', 'D', 'e1', 'node_1', 'sg'])
    if r < 0.5:
        return '  ' + nid + data()
    if r < 0.6:
        return '  ' + nid + random.choice(['[x]', '(y)', '{z}', '', '((c))']) + ' ' + data()
    if r < 0.7:
        return '  A e1@--> B\n  e1@{ ' + random.choice(['animate: true', 'animation: fast', 'curve: basis', 'step: 2', 'step: 0', 'animate: maybe', 'x: 1']) + ' }'
    if r < 0.8:
        return '  subgraph sg [T]\n    A\n  end\n  sg@{ ' + pair() + ' }'
    if r < 0.9:
        return '  ' + nid + ' --> ' + random.choice(['B', 'C']) + random.choice(['', '@{ shape: hex }', '@{ label: "x" }'])
    return '  ' + nid + data() + ' & B' + data()


out = []
for _ in range(count):
    n = random.randint(1, 4)
    head = random.choice(['flowchart LR', 'graph TD', 'flowchart TB', 'flowchart'])
    out.append(head + '\n' + '\n'.join(line() for _ in range(n)) + random.choice(['', '\n']))
json.dump(out, sys.stdout)
