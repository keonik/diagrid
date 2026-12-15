#!/usr/bin/env python3
"""Mutated copies of the block diagram corpus sources (or, with kind=structure, random block
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_block.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('",\n\r\t #%-.:;\'`*<>=/\\ 0123456789+&$()[]{}|~!?') + [
    'block-beta', 'block', 'block:', 'block:g', 'block:g:2', 'blockx', 'Block', 'end', 'end ', 'endx', 'columns 3', 'columns auto', 'columns 0', 'columns', 'columns x', 'space', 'space:3', 'space:0', 'space:', 'space x',
    '-->', '---', '--x', '--o', '<-->', '==>', '-.->', '-.-', '~~~', '-- "t" -->', '-- t -->', '== "t" ==>', '-. "t" .->', '-- "`md`" -->', '-- ""-->', '--', '-->>',
    '["a"]', '("a")', '(("a"))', '((("a")))', '>"a"]', '{"a"}', '{{"a"}}', '(["a"])', '[["a"]]', '[("a")]', '[/"a"/]', '[\\"a"\\]', '[/"a"\\]', '[\\"a"/]', '<["a"]>(right)', '<["a"]>(right, down)', '<["a"]>(x,y,up,left)', '<["a"]>()', '<["a"]>(r)', '["`md`"]', '[""]', '["a', '["a" ]', '[ "a"]',
    'a', 'b', 'x', 'o', 'a:2', 'a:0', 'a:1001', ':2', 'classDef a fill:#f00', 'classDef a fill:#f00;color:#fff,stroke:#333', 'classDef', 'classDef default x', 'classDef DEFAULT x', 'class a b', 'class a,b c', 'class a', 'style a fill:#f00', 'style a,b x', 'style',
    'accTitle: t', 'accDescr: d', 'accDescr { x }', 'accTitle', 'default', 'linkStyle', 'interpolate', '#amp;', '#35;', '#foo;', '%% c', '%%{init: {"block":{"padding":5}}}%%', '---\ntitle: T\n---\n', 'é', '日', '😀', '\x00', '\u2028', '\u00a0', ';', ',',
]
stmts = [
    '{n}', '{n} {m}', '{n}:{k}', '{n}["{m}"]', '{n}["{m}"]:{k}', '{n}(("{m}"))', '{n}<["{m}"]>(right)', '{n} --> {m}', '{n} --> {m} --> {n}', '{n} -- "{m}" --> {m}', '{n}["{n}"] ==> {m}("{m}")', '{n} -.-> {m}', '{n} <--> {m}',
    'columns {k}', 'columns auto', 'space', 'space:{k}', 'block:{n}', 'block:{n}:{k}', 'block:{n}["{m}"]:{k}', 'block', 'block-beta', 'end', 'block:{n} --> {m}', 'classDef {n} fill:#f00,color:#fff', 'class {n},{m} {n}', 'style {n} fill:#f00,stroke:#333', 'style {m}',
    '%% {n}', '', '  ', '{n}#35;', '{n}["{m} #amp; #foo;"]', '{n}["multi\nline"]', 'accTitle: {n}', 'default', '{n}[{m}]', '{n} -- {m} --> {n}', '{n} --', '{n}:', '{n}("{m}"', 'classDef {n}', 'class {n}', 'space:{k}x', 'columns {k} {n}',
]
names = ['a', 'b', 'c', 'id-1', 'end', 'block', 'space', 'columns', 'x', 'o', 'é', 'a1', '1', 'root', 'default', 'style', 'class', 'x-y', 'a.b', 'a#35;']
heads = ['block-beta', 'block', 'block-beta', '---\ntitle: T\n---\nblock-beta', '%% c\nblock-beta', 'block-beta\n', 'blockx', 'Block', 'block-betax', 'block-beta columns 2']
if kind == 'structure':
    out = []
    ks = ['0', '1', '2', '3', '7', '1000', '1001', '99999999999', '01']
    for _ in range(per):
        head = random.choice(heads)
        body = []
        depth = 0
        for _ in range(random.randint(1, 9)):
            s = random.choice(stmts).format(n=random.choice(names), m=random.choice(names), k=random.choice(ks))
            if s.startswith('block') and not s.startswith('block-beta'): depth += 1
            if s == 'end': depth = max(0, depth - 1)
            body.append(random.choice(['', '  ', '    ']) + s)
        if random.random() < 0.8:
            body += ['end'] * depth
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/block.json'))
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
