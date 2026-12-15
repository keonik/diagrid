#!/usr/bin/env python3
"""Mutated copies of a board diagram's corpus sources (or, with kind=structure, random statements of
that diagram), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_board.py <journey|timeline|kanban> [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
name = sys.argv[1]
per = int(sys.argv[2]) if len(sys.argv) > 2 else 8
random.seed(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
max_edits = int(sys.argv[4]) if len(sys.argv) > 4 else 3
kind = sys.argv[5] if len(sys.argv) > 5 else 'mutate'
common_pool = list(':;,#%-.|{}[]()"\'`@<>=/\\ \n\t1x&$+*') + [
    '%%', '%% c', '%%{init: {"theme":"dark"}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\ntitle: ""\n---\n',
    '#amp;', '#35;', '#foo;', '#quot;', '#', 'accTitle: t', 'accTitle:', 'accDescr: y', 'accDescr {\nx\n}', 'accDescr {', 'accDescr{}', 'accTitle', 'ACCDESCR :',
    '\r\n', '\r', 'é', '日本', ' ', ' ', ' ', ' ', '﻿', '😀', '<b>x</b>', '<a href="x">', '<br/>', '\n\n', '\n  ', '  ',
]
pools = {
 'journey': ['journey', 'JOURNEY', 'title ', 'title\n', 'title x', 'section ', 'section\n', 'section x', 'Task: 5: Me', 'Task : 3', ': 5', ':5:', ':', '5', '5: A, B', ': 0x10', ': 2rem', ': -1', ': 1e3', ':  ', ': ', 'a: b: c: d', 'Name:3:,', 'Name:3: ,x', 'journey\n'],
 'timeline': ['timeline', 'timeline LR', 'timeline TD', 'timeline  TD', 'timelinex', 'TIMELINE', 'title ', 'title\n', 'title x', 'section ', 'section\n', 'section x', '2002 : LinkedIn', ': ev', ':ev', ': a : b', ' : x', ':\n', '2004 : Facebook : Google', 'section', 'title', 'timeline\n'],
 'kanban': ['kanban', 'KANBAN', 'kanban\n', '  todo', '    task', '\t', '  ', '    ', 'id[Text]', 'id(Text)', 'id((Text))', 'id{{Text}}', 'id)Text(', 'id))Text((', 'id-)Text(-', 'id(-Text-)', '[Text]', '["Text"]', '["`md`"]', '[""]', '@{ ticket: T-1 }', '@{ assigned: bob }', '@{ priority: High }', '@{ priority: 1 }', '@{ label: x }', '@{ icon: i }', '@{ shape: rect }', '@{ shape: Bad }', '@{}', '@{ x: [1, 2] }', '@{ ticket: "a\nb" }', '@{\n ticket: T\n}', '@{ a: 1 }@{ b: 2 }', '@{', '@', '::icon(fa fa-x)', '::icon(', ':::a b', ':::', ':::\n', ')', '(', ']', '}', '{{', '}}', '"', '`', '^', '-)', '(-', 'id@{ ticket: x }', ' @{ a: b }'],
}
stmts = {
 'journey': ['title {n}', 'section {n}', '{n}: 5: {m}', '{n}: 3', '{n}: 1: {m}, {n}', '{n} : 2 : ', '{n}:x:y', '{n}:', '{n}: 0x1f', '{n}: 1.5: {m}', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n  {m}\n}}', '%% {n}', '# {n}', '{n}: 5 # c', '{n}: 5 %% c', ';', '', 'journey', 'title', 'section', '{n}'],
 'timeline': ['title {n}', 'section {n}', '{n} : {m}', '{n} : {m} : {n}', '{n}', ': {m}', ':{m}', '{n} : {m} :', '{n} :: {m}', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n}}', '%% {n}', '# {n}', '{n} # c', '{n} : x # c', '{n} : http://x.y/z', '', 'timeline', 'timeline TD', 'title', 'section', '{n} : a:b'],
 'kanban': ['{n}', '{n}[{m}]', '{n}({m})', '{n}(({m}))', '{n}{{{{{m}}}}}', '{n})' + '{m}' + '(', '{n}["{m}"]', '{n}["`{m}`"]', '{n}[""]', '{n}@{{ ticket: T-1 }}', '{n}[{m}]@{{ ticket: T-1, assigned: bob, priority: High }}', '{n}@{{ priority: [1, 2] }}', '{n}@{{ label: L }}', '{n}@{{ icon: i, shape: rect }}', '{n}@{{\n  ticket: A\n  priority: "Very High"\n}}', '::icon(fa fa-{n})', ':::{n} {m}', ':::', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n {n}\n}}', '%% {n}', '# {n}', '', 'kanban', '[{n}]', '{n} {m}', '{n}[{m}]x', '{n}@{{ shape: Bad }}', '{n}@{{ a: b: c }}', '{n}@{{ x: &amp; }}', '{n}[a #35; b]'],
}
heads = {'journey': ['journey'] * 5 + ['%% c\njourney', '---\ntitle: T\n---\njourney', 'JOURNEY', 'journey x'],
         'timeline': ['timeline'] * 4 + ['timeline LR', 'timeline TD', '---\ntitle: T\n---\ntimeline', 'TIMELINE', '%% c\ntimeline'],
         'kanban': ['kanban'] * 5 + ['---\ntitle: T\n---\nkanban', '%% c\nkanban', 'KANBAN']}
names = ['A', 'B', 'C', 'x1', '_q', 'é', 'a-b', '1a', '2002', 'Todo', 'task one', 'o', 'title', 'section', 'journey', 'timeline', 'kanban', 'accTitle', 'a:b', 'a,b', 'a;b']
pool = common_pool + pools[name]
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads[name])
        body = []
        indent = random.choice(['', '  ', '    ', '\t'])
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            ind = (indent * random.choice([1, 1, 2, 3])) if name == 'kanban' else random.choice(['', '  ', '    '])
            body.append(ind + random.choice(stmts[name]).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/%s.json' % name))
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
