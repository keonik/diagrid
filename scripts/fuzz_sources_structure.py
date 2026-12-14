#!/usr/bin/env python3
"""Random flowcharts built from the statements of the grammar (chains with `&`, every arrow and
   edge text, nested and repeated subgraphs, classes, styles, clicks, linkStyle, edge ids,
   direction, accessibility text), for differential fuzzing of the parser and the model builder.
   usage: fuzz_sources_structure.py [count=3000] [seed=1] > sources.json"""
import json, random, sys
count = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)

IDS = ['A', 'B', 'C', 'D', 'E', 'F', 'a1', 'n-1', 'x_y', 'e1', 'L_A_B_0', 'end2', 'sg', 'sg2', 'one', 'default', 'v', 'o', 'xx', 'é', '日本', '1', '12']
ARROWS = ['-->', '---', '-.->', '-.-', '==>', '===', '--x', '--o', 'x--x', 'o--o', '<-->', '~~~', '--->', '----', '-..->', '==x', '<==>', ' --> ', '-->|t|', '-- t --> ', '-. t .-> ', '== t ==> ', '-- t ---', '--"s"-->', '-->|"q"|', '--t', '-.t', '== t', 'e2@-->', 'e1@==>']
SHAPES = ['[x]', '(x)', '{x}', '((x))', '(((x)))', '{{x}}', '([x])', '[[x]]', '[(x)]', '>x]', '[/x/]', '[\\x\\]', '[/x\\]', '[\\x/]', '(-x-)', '["a b"]', '["`m`"]', '[|k:v|x]', '(x y)', '[<b>x</b>]', '[x#amp;y]', '']
STYLES = ['fill:#f9f', 'fill:#f9f,stroke:#333,stroke-width:4px', 'color:red', 'stroke:#000,color:#fff', 'fill:#f9f;', 'a:b, c:d']


def nid():
    return random.choice(IDS)


def node():
    r = random.random()
    n = nid()
    if r < 0.5:
        return n
    if r < 0.8:
        return n + random.choice(SHAPES)
    if r < 0.9:
        return n + ':::' + random.choice(['k', 'hot', 'x1'])
    return n + random.choice(SHAPES) + ':::' + random.choice(['k', 'hot'])


def group():
    return ' & '.join(node() for _ in range(random.choice([1, 1, 1, 2, 3])))


def chain():
    out = group()
    for _ in range(random.choice([0, 1, 1, 2, 3])):
        out += ' ' + random.choice(ARROWS) + ' ' + group()
    return out


def stmt(depth):
    r = random.random()
    if r < 0.40:
        return chain()
    if r < 0.50 and depth < 4:
        head = random.choice(['subgraph ' + nid(), 'subgraph ' + nid() + '[T ' + nid() + ']', 'subgraph', 'subgraph ' + nid() + ' ' + nid(), 'subgraph "Q T"', 'subgraph ' + nid() + '["T"]', 'subgraph x[y] ; ' ])
        body = '\n'.join('  ' + stmt(depth + 1) for _ in range(random.randint(0, 4)))
        return head + '\n' + body + '\nend'
    if r < 0.55:
        return 'direction ' + random.choice(['LR', 'TB', 'RL', 'BT', 'TD', 'XX'])
    if r < 0.62:
        return 'style ' + nid() + ' ' + random.choice(STYLES)
    if r < 0.68:
        return 'classDef ' + random.choice(['k', 'hot', 'k,hot', 'default']) + ' ' + random.choice(STYLES)
    if r < 0.75:
        return 'class ' + ','.join(nid() for _ in range(random.randint(1, 3))) + ' ' + random.choice(['k', 'hot', 'x1'])
    if r < 0.82:
        return random.choice(['click A "http://x.y"', 'click A href "http://x.y" _blank', 'click A "u" "tip"', 'click B call cb(1,2) "t"', 'click C cb', 'click D call cb()', 'click A,B "u" "t" _self', 'click E href "u" "t" _top', 'click A', 'click A "u" x'])
    if r < 0.90:
        return 'linkStyle ' + random.choice(['0', '1', '0,1', 'default', '9', '0,default', '00']) + ' ' + random.choice(['stroke:red', 'stroke:red,fill:blue', 'interpolate basis', 'interpolate linear stroke:#f00', 'default interpolate x'])
    if r < 0.94:
        return random.choice(['accTitle: My title', 'accDescr: My descr', 'accDescr {\n  multi\n  line\n}', 'accTitle:'])
    if r < 0.97:
        return random.choice(['%% comment', ';', ';;', 'A;B', 'e1@{ animate: true }', 'A@{ shape: hex }', 'end', 'A & B'])
    return nid() + ' ' + random.choice(['-->', '---']) + ' ' + nid() + ';'


out = []
for _ in range(count):
    head = random.choice(['flowchart LR', 'graph TD', 'flowchart TB', 'graph', 'flowchart-elk RL', 'swimlane-beta LR', 'graph BT', 'flowchart >', 'flowchart v'])
    n = random.randint(1, 9)
    sep = random.choice(['\n', '\n', '\n', ';\n', '\n\n'])
    out.append(head + '\n' + sep.join('  ' + stmt(0) for _ in range(n)) + random.choice(['', '\n']))
json.dump(out, sys.stdout)
