#!/usr/bin/env python3
"""Mutated copies of the event model corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_eventmodeling.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]()`.:;,"\'#%-/*\\ \n\t1x@&$+_=<>') + [
    'eventmodeling', 'tf', 'rf', 'timeframe', 'resetframe', ' 01 ', ' 02 ', '001', '0', '1234', ' ui ', ' cmd ', ' evt ', ' rmo ', ' pcr ', ' command ', ' event ', ' readmodel ', ' processor ',
    'entity', 'data', 'note', 'gwt', 'given', 'when', 'then', '->>', '->> 01', ' ->>', '[[', ']]', '[[Data]]', '`json`', '`md`', '`salt`', '`html`', '`text`', '`uri`', '`figma`', '`jsobj`', '``', '`bad`',
    '{ "a": 1 }', '{', '}', '{\n', '\n}', '{\n  a\n}', '"text"', "'text'", '"', "'", 'A.B', 'A.B.C', 'A.', '.B', '..',
    'title', ' title T', 'title: T', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', '%% c', '%%{init: {}}%%', '%%{', '/* c */', '/*', '*/', '// c', '//',
    '---\ntitle: T\n---\n', '---\n', '---', '#amp;', '#35;', '#foo;', '#ampx;', '#x41;', '&amp;', '\r\n', '\r', 'é', '日本', '\u00a0', '\u2028', '😀', '<b x="y">', 'style a:#f;', 'classDef a:#b;',
    'text', 'json', 'md', 'ui', 'data', 'note', 'tf01', 'evtA', 'eventmodeling-x',
]
stmts = [
    'tf {n} evt {a}', 'tf {n} cmd {a}', 'tf {n} ui {a}', 'tf {n} rmo {a}', 'tf {n} pcr {a}', 'rf {n} evt {a}', 'timeframe {n} event {a}', 'resetframe {n} command {a}',
    'tf {n} evt {a}.{b}', 'tf {n} cmd {a} ->> {m}', 'tf {n} cmd {a} ->> {m} ->> {k}', 'tf {n} rmo {a} ->> {m} [[{a}]]', 'tf {n} evt {a} [[{a}]]',
    'tf {n} evt {a} {{ "x": 1 }}', 'tf {n} evt {a} `json` {{ "x": 1 }}', 'tf {n} evt {a} "text"', "tf {n} evt {a} 'text'", 'tf {n} evt {a} `md` "# h"', 'tf {n} evt {a} ->> {m} {{ x }}',
    'entity {a}', 'entity {a}.{b}', 'data {a} {{\n  x: 1\n}}', 'data {a} `json` {{\n  "x": [1,\n  2]\n}}', 'note {n} {{\n  hello\n}}', 'note {n} `md` {{\n  # hi\n}}',
    'gwt {n} given evt {a} then evt {b}', 'gwt {n} given cmd {a} when cmd {b} then evt {a}', 'gwt {n} given evt {a} evt {b} when ui {a} then rmo {b}',
    'title Model {n}', 'accTitle: A {n}', 'accDescr: D {n}', 'accDescr {{\n  multi\n  line\n}}', '%% comment', '// c', '/* b */', '', 'tf {n} evt', 'tf evt {a}', 'tf {n} evt data', 'tf {n} evt {a} `json`',
]
names = ['A', 'B', 'AddItem', 'Cart', 'x1', '_q', 'é', 'a_b', 'text', 'data', 'note', 'entity', 'Inventory', 'title']
ids = ['0', '00', '01', '02', '03', '1', '10', '100', '999', '12']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['eventmodeling', 'eventmodeling', '---\ntitle: T\n---\neventmodeling', '%% c\neventmodeling', 'eventmodeling title X'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m, k = random.choice(ids), random.choice(ids), random.choice(ids)
            a, b = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '\t']) + random.choice(stmts).format(n=n, m=m, k=k, a=a, b=b))
        sep = random.choice(['\n', '\n', ' ', '\n\n'])
        out.append(head + sep + sep.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/eventmodeling.json'))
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
