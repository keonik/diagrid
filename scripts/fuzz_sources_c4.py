#!/usr/bin/env python3
"""Mutated copies of the C4 diagram corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}()"\'$=,;:#%-.|\\`*<>/ \n\t1x@&_') + [
    'Person(', 'Person_Ext(', 'System(', 'SystemDb(', 'SystemQueue_Ext(', 'Container(', 'ContainerDb(', 'Component(', 'ComponentQueue(',
    'Boundary(', 'Enterprise_Boundary(', 'System_Boundary(', 'Container_Boundary(', 'Node(', 'Deployment_Node(', 'Node_L(', 'Node_R(',
    'Rel(', 'BiRel(', 'Rel_U(', 'Rel_Down(', 'Rel_Left(', 'Rel_R(', 'Rel_Back(', 'RelIndex(', 'UpdateElementStyle(', 'UpdateRelStyle(', 'UpdateLayoutConfig(',
    '$alias="', '$label="', '$type="', '$parentBoundary="', '$typeC4Shape="', '$from="', '$to="', '$offsetX="', '$offsetY="', '$bgColor="', '$wrap="',
    '$nodeType="', '$custom="', '$__proto__="', '$tags="', '$link="', '$techn="', '$descr="', '$sprite="', '="', '""', ',,', ', ,', '`md`', '`a`b`',
    'title', 'title ', 'title x', 'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', 'accDescription d', 'direction TB', 'direction LR', 'direction RL', 'direction BT', 'direction', 'direction XX',
    '%% c', '%%{init: {"c4":{"c4ShapeInRow":2}}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '#quot;', '<b a="x">',
    'C4Context', 'C4Container', 'C4Component', 'C4Dynamic', 'C4Deployment', 'C4', 'c4-beta', '\r\n', '\r', 'é', '日本', '😀', ' ', '\u00a0', '\u2028',
]
stmts = [
    'Person({n}, "{n}")', 'Person_Ext({n}, "L", "d")', 'System({n}, "{n}", "descr")', 'SystemDb({n}, "{n}")', 'System_Ext({n}, "e", "d", "sp", "tag", "http://x")',
    'Container({n}, "{n}", "tech", "descr")', 'ContainerDb_Ext({n}, "l", "t")', 'Component({n}, "c", "t", "d")', 'ComponentQueue({n}, "q")',
    'Boundary({n}, "B") {{\n  System({m}, "M")\n}}', 'Enterprise_Boundary({n}, "E") {{\n  Person({m}, "P")\n}}', 'System_Boundary({n}, "S") {{\n  Container({m}, "C")\n}}',
    'Container_Boundary({n}, "C") {{\n Component({m}, "x")\n}}', 'Node({n}, "N", "t") {{\n  Container({m}, "c")\n}}', 'Deployment_Node({n}, "D") {{\n  Node(inner, "I") {{\n    System({m}, "x")\n  }}\n}}',
    'Boundary({n}, "B")\n{{\n System({m}, "M")\n}}', 'Boundary({n}, "B") {{\n direction LR\n System({m}, "M")\n}}',
    'Rel({n}, {m}, "uses")', 'Rel({n}, {m}, "uses", "HTTP", "d")', 'BiRel({n}, {m}, "x")', 'Rel_U({n}, {m}, "x")', 'Rel_Down({n}, {m}, "x")', 'Rel_Back({n}, {m}, "x")',
    'RelIndex(1, {n}, {m}, "x")', 'Rel({n}, {m})', 'Rel({n})', 'Rel($from="{n}", $to="{m}", "x")', 'Rel({n}, {m}, "x", $offsetX="5", $type="birel")',
    'UpdateElementStyle({n}, $bgColor="red", $fontColor="blue", $borderColor="#000")', 'UpdateElementStyle({n}, "red", "blue")', 'UpdateRelStyle({n}, {m}, $textColor="red", $offsetX="10")',
    'UpdateRelStyle({n}, {m}, "red", "blue", "5", "-3")', 'UpdateLayoutConfig($c4ShapeInRow="3", $c4BoundaryInRow="1")', 'UpdateLayoutConfig(3, 2)', 'UpdateLayoutConfig(0)',
    'Person({n}, "x", $alias="{m}")', 'Person({n}, "x", $parentBoundary="{m}")', 'Person({n}, $label="L", "d")', 'System($alias="{n}", "x")', 'Person({n}, "x", $custom="y")',
    'Person({n}, "x", $typeC4Shape="system_db")', 'Boundary({n}, "b", $nodeType="nodeL") {{\n System({m}, "s")\n}}',
    'title Title {n}', 'title', 'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', 'accDescription d', 'direction LR', 'direction TB', '%% comment', '', '{n}', 'Person ({n}, "x")', 'Person({n}, "x"',
    'Person({n}, "unclosed)', 'Person({n}, "a"\nSystem({m}, "b"))', 'Person({n}, `md`)', 'Person({n}, "`md`")', 'Person({n}, a, , b)', 'Person(, "x")', 'Person({n},)', 'Person()', 'System({n}, "x") {{',
]
names = ['a', 'b', 'c', 'cust', 'sys', 'x1', '_q', 'é', 'a-b', '1a', 'global', 'person', 'Rel', 'title', 'direction']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['C4Context', 'C4Context', 'C4Container', 'C4Component', 'C4Dynamic', 'C4Deployment', '---\ntitle: T\n---\nC4Context', '%% c\nC4Context'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/c4.json'))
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
