#!/usr/bin/env python3
"""Mutated copies of the requirement diagram corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_requirement.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+_') + [
    '->', '<-', ' - ', ' -> ', ' <- ', '-', ':::', ':::hot', ':', 'requirement', 'functionalRequirement', 'interfaceRequirement',
    'performanceRequirement', 'physicalRequirement', 'designConstraint', 'element', 'requirementDiagram', 'requirementdiagram', 'RequirementDiagram',
    'id:', 'text:', 'risk:', 'verifymethod:', 'verifyMethod:', 'type:', 'docref:', 'docRef:', 'low', 'medium', 'high', 'Low', 'HIGH',
    'analysis', 'demonstration', 'inspection', 'test', 'contains', 'copies', 'derives', 'satisfies', 'verifies', 'refines', 'traces',
    'style', 'classDef', 'class', 'style a fill:#f00', 'classDef c fill:#f00,color:#fff', 'class a c', 'class a,b c,d', 'direction LR', 'direction TB',
    'direction BT', 'direction RL', 'direction', 'direction LR x', 'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {}', 'accTitle:', 'title x',
    '%% c', '%%{init: {}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '"', '""', '"a"', '`md`', '"`md`"',
    '{', '}', '\n}', ' {', '\r\n', '\r', 'é', '日本', '\u00a0', '😀', '<b>x</b>', '<a href="x">', 'a:::b,c', 'a - traces -> b',
]
stmts = [
    'requirement {n} {{\n  id: 1\n  text: some text\n  risk: high\n  verifymethod: test\n}}',
    'functionalRequirement {n} {{\n  id: f1\n  text: "quoted, text"\n  risk: low\n  verifymethod: analysis\n}}',
    'interfaceRequirement {n} {{\n}}', 'performanceRequirement {n}:::hot {{\n  id: 2\n}}', 'physicalRequirement "{n} x" {{\n  text: `md`\n}}',
    'designConstraint {n} {{\n  risk: medium\n  risk: high\n}}', 'element {n} {{\n  type: sim\n  docref: path/x\n}}', 'element {n}:::a,b {{\n  type: "t"\n}}',
    '{n} - satisfies -> {m}', '{m} <- traces - {n}', '{n} - contains -> {m}', '{n} - copies -> {m}', '{n} - derives -> {m}', '{n} - verifies -> {m}',
    '{n} - refines -> {m}', '"{n}" - traces -> "{m}"', '{n}:::hot', '{n}:::hot,cold', 'class {n},{m} hot', 'class {n} hot,cold', 'classDef hot fill:#f96,stroke:#333',
    'classDef a,b fill:#fff,color:#000', 'style {n} fill:#f9f,stroke:#333,stroke-width:4px', 'style {n},{m} color:red', 'direction LR', 'direction RL', 'direction TB', 'direction BT',
    'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', '%% comment', '', '{n}', '{n} - ', 'requirement {n} {{', 'element {n} {{\n type: x', 'requirement {n}\n{{\n id: 1\n}}',
    'requirement\n{n} {{\n}}', '{n} - traces\n-> {m}', '{n}-traces->{m}', '"unclosed',
]
names = ['A', 'B', 'req1', 'test_req', 'e', 'x1', '_q', 'é', 'a b', 'a-b', '1a', 'id', 'text', 'element', 'style', 'direction', 'class', 'low']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['requirementDiagram', 'requirementDiagram', '---\ntitle: T\n---\nrequirementDiagram', '%% c\nrequirementDiagram', 'requirementdiagram'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/requirement.json'))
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
