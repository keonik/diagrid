#!/usr/bin/env python3
"""Mutated copies of the c4-beta corpus sources (or, with kind=structure, random c4-beta
statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_c4beta.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}()"\'$=,;:#%-.|\\`*<>/ \n\t1x@&_') + [
    'c4-beta', 'c4-beta ', 'c4-beta container', 'c4-beta dynamic', 'c4-beta context', 'c4-beta component', 'c4-beta deployment', 'c4-beta-x', 'c4-betas',
    'person ', 'softwareSystem ', 'container ', 'component ', 'group ', 'deploymentNode ', 'infrastructureNode ', 'instances ', 'instances "3"',
    'context', 'dynamic', 'deployment', 'on', 'off', 'TB', 'BT', 'LR', 'RL', 'direction ', 'direction LR', 'legend ', 'legend off', 'legend on', 'style ', 'style a ', 'title', 'title ', 'title x',
    'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'accDescr', '-->', '<--', '<-->', '---', '----', '--->', '->', '--', ':::tag', ':::', '::: x', ':::a-b', ':::-',
    '1: ', '12:', '0:', ' : ', 'fill:', 'stroke:', 'color:', 'line:', 'shape:', 'fill:#fff', 'fill:#ffff', 'fill:#12', 'fill:#12345', 'fill:#fffffff', 'fill:red', 'fill:rgb(1,2,3)', 'fill:rgba(1, 2, 3, .5)', 'rgb(', 'hsl(1,2%,3%)', 'fill:rgb(1,2', 'line:dashed', 'line:solid', 'line:dotted', 'line:wavy', 'shape:cylinder', 'shape:box', 'x:y',
    '"', "'", '""', "''", '"a\\"b"', '"a\\nb"', '"`md`"', '"`a`b`"', '"a\\', '"x" "y" "z"', '"x" "y" "z" "w"',
    '%% c', '%%{init: {"theme":"dark"}}%%', '%%{', '}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\nconfig:\n  theme: dark\n---\n',
    '\r\n', '\r', 'é', '日本', '😀', ' ', ' ', ' ', '﻿', '{\n', '\n}', '{}', '{ }',
]
stmts = [
    'person {n} "{n}"', 'person {n} "{n}" "descr"', 'person {n} "{n}" "descr" "tech"', 'person {n} "x" :::external', 'softwareSystem {n} "S" "d" :::a :::b',
    'container {n} "C" "d" "Go"', 'component {n} "C" "d" "Go" :::t', 'infrastructureNode {n} "I" "d" "nginx"', 'group {n} "G"', 'group {n} "G" {{\n  container {m} "M"\n}}',
    'softwareSystem {n} "S" {{\n  container {m} "M"\n}}', 'softwareSystem {n} "S" {{\n  container {m} "M" "d" "t"\n  component deep "D"\n}}', 'softwareSystem {n} "S" {{\n}}', 'softwareSystem {n} "S" {{ }}',
    'deploymentNode {n} "N" "d" "Linux" instances "2..4" {{\n  infrastructureNode {m} "L"\n}}', 'deploymentNode {n} "N"', 'deploymentNode {n} "N" instances "3"', 'container {n} "x" instances "3"',
    'softwareSystem {n} "S" {{\n  group g1 "G" {{\n    container {m} "M"\n  }}\n}}', 'softwareSystem {n} "S"\n{{\n container {m} "M"\n}}', 'softwareSystem {n} "S" {{ container {m} "M" }}',
    '{n} --> {m}', '{n} --> {m} : "uses"', '{n} --> {m} : "uses" "HTTP"', '{n} --> {m} : "uses" "HTTP" :::async :::b', '{n} <-- {m}', '{n} <--> {m} : "x"', '{n} --- {m}', '{n} ---- {m}', '{n} --> {m} :::t',
    '{n}-->{m}', '{n} --> {m} : x', '{n} --> {m} "x"', '1: {n} --> {m} : "x"', '2 : {n} <-- {m}', '3: {n} --- {m}', '{n} --> {m} : "x" "y" "z"', '{n} --> {m} : "`md`" "`t`"',
    'style {n} fill:#fff', 'style {n} fill:red, stroke:blue', 'style {n} shape:cylinder, fill:#1f2937, color:white', 'style {n} line:dashed', 'style {n} fill:#12', 'style {n} fill:rgb(1,2,3)', 'style {n} fill:rgba(1, 2, 3, 0.5), stroke:#abc',
    'style {n} fill:#12, stroke:red', 'style {n} fill:red, stroke:#12', 'style {n} fill:', 'style {n}', 'style fill:red', 'style {n} fill:"red"', 'style {n} bogus:red', 'style {n} line:wavy', 'style {n} shape:box',
    'style {n} fill:rgb(1,2', 'style {n} fill:#fff,', 'style {n} fill:#fff,,stroke:red', 'style person fill:red', 'style softwareSystem stroke:#000',
    'title Title {n}', 'title', 'title   spaced  ', 'accTitle: Title', 'accTitle Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', 'accDescr {{ one }}', 'direction LR', 'direction TB', 'direction BT', 'direction RL', 'direction', 'direction XX',
    'legend off', 'legend on', 'legend', '%% comment', '', '{n}', 'person', 'person {n}', 'person {n} {m}', 'unknown {n} "x"', '}}', '{{', 'person {n} "unclosed', '{n} -->', '--> {m}', 'container --> {m}', 'person --> person',
    'person person "x"', 'container container "x"', 'c4-beta --> {m}', 'softwareSystem {n} "S" {{\n  {n} --> {m}\n}}', 'softwareSystem {n} "S" {{\n  title x\n}}', 'softwareSystem {n} "S" {{\n  person {m} "P"',
]
names = ['a', 'b', 'c', 'cust', 'sys', 'x1', '_q', 'a-b', '1a', '12', 'group', 'person', 'container', 'on', 'off', 'TB', 'c4-beta', 'instances', 'title', 'direction', 'legend', 'style', 'é', 'a--b', 'a-', 'rgb']
heads = ['c4-beta', 'c4-beta', 'c4-beta container', 'c4-beta component', 'c4-beta dynamic', 'c4-beta deployment', 'c4-beta context', '---\ntitle: T\n---\nc4-beta', '%% c\nc4-beta', '%%{init: {"theme":"dark"}}%%\nc4-beta dynamic', 'c4-beta landscape', '﻿c4-beta', '\n\nc4-beta container']
if kind == 'valid':
    # mostly well-formed diagrams (so the models are compared), each with at most one mutation
    out = []
    kinds = ['person', 'softwareSystem', 'container', 'component', 'group', 'deploymentNode', 'infrastructureNode']
    words = ['Customer', 'API', 'DB', 'Web app', 'A "quoted" one', 'Tab\\there', '`md` text', '`not md', 'été', '日本語', '<b>html</b>', 'x & y', 'multi\\nline', 'a\\\\b', '']
    for _ in range(per):
        head = random.choice(heads[:9])
        lines, ids = [], []
        def elem(depth, budget):
            k = random.choice(kinds)
            i = 'e%d' % len(ids); ids.append(i)
            parts = [k, i, '"%s"' % random.choice(words)]
            if random.random() < .6: parts.append('"%s"' % random.choice(words))
            if len(parts) == 4 and random.random() < .5: parts.append('"%s"' % random.choice(words))
            if k == 'deploymentNode' and random.random() < .5: parts += ['instances', '"%d"' % random.randint(1, 5)]
            for _ in range(random.choice([0, 0, 1, 2])): parts.append(':::' + random.choice(['external', 'a', 'b-c', 'T1']))
            ind = '  ' * depth
            if budget > 0 and random.random() < .35:
                lines.append(ind + ' '.join(parts) + ' {')
                for _ in range(random.randint(0, 3)): elem(depth + 1, budget - 1)
                lines.append(ind + '}')
            else:
                lines.append(ind + ' '.join(parts))
        for _ in range(random.randint(1, 6)): elem(0, 2)
        for _ in range(random.randint(0, 6)):
            a, b = random.choice(ids), random.choice(ids)
            arrow = random.choice(['-->', '<--', '<-->', '---'])
            step = random.choice(['', '', '%d: ' % random.randint(0, 999999999999999999999)])
            lab = random.choice(['', ' : "%s"' % random.choice(words), ' : "%s" "%s"' % (random.choice(words), random.choice(words))])
            tag = random.choice(['', '', ' :::async'])
            lines.append(step + a + ' ' + arrow + ' ' + b + lab + tag)
        for _ in range(random.randint(0, 3)):
            tgt = random.choice(['external', 'a', 'person', 'container', 'async', 'T1'])
            ent = random.choice(['fill:#1f2937', 'stroke:red', 'color:rgb(1, 2, 3)', 'shape:cylinder', 'line:dashed', 'fill:#12', 'fill:hsla(1,2%,3%,.5)', 'line:bogus', 'z:q', 'fill:#abcd', 'stroke:currentColor'])
            lines.append('style %s %s' % (tgt, ', '.join(random.sample([ent, 'stroke:blue', 'fill:red'], random.randint(1, 3)))))
        for st in random.sample(['title Some Title', 'direction LR', 'direction BT', 'legend off', 'accTitle: t', 'accDescr: d', 'accDescr {\n  a\n  b\n}', '%% note', '', 'title'], random.randint(0, 4)):
            lines.insert(random.randint(0, len(lines)), st)
        s = head + '\n' + '\n'.join(lines) + random.choice(['', '\n'])
        if random.random() < .35 and s:
            i = random.randrange(len(s)); r = random.random()
            s = s[:i] + s[i + 1:] if r < .3 else s[:i] + random.choice(pool) + s[i:] if r < .7 else s[:i]
        out.append(s)
    json.dump(out, sys.stdout)
    sys.exit(0)
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(1, 9)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ', '\t']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/c4beta.json'))
# accepted cases get more mutants: they are the ones whose models can differ
srcs = [(c['source'], 3 if c['ok'] else 1) for c in corpus if len(c['source']) < 3000]
out = []
for src, w in srcs:
    for _ in range(per * w):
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
