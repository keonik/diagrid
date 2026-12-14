#!/usr/bin/env python3
"""Mutated copies of the class diagram corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_class.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&$+') + [
    '<|--', '--|>', '*--', '--*', 'o--', '--o', '-->', '<--', '..>', '<..', '..|>', '<|..', '--', '..', '()--', '--()', '<|-- ', ' o-- ',
    ' "1" ', ' "*" ', ' : label', ' :', ':::', ':::cls', '~T~', '~', 'List~int~', '`a b`', '`A::B`', '<<interface>>', '<<', '>>', '<<abstract>>',
    'class A', 'class A {', 'class B~T~', 'class C["lbl"]', 'class D:::e', '}', '{', '\n}', 'namespace N {', 'namespace N.M {', 'namespace', '[*]',
    'note "x"', 'note for A "y"', 'note for A', 'note', 'direction LR', 'direction TB', 'direction BT', 'direction', 'direction RL x',
    'style A fill:#f00', 'style A fill:#f00;', 'classDef c fill:#f00,stroke:#333', 'classDef a,b fill:#fff', 'cssClass "A,B" c', 'cssClass "A" c',
    'click A href "u"', 'click A href "u" "t" _blank', 'click A call f()', 'click A call f(a, "b,c")', 'callback A "f"', 'link A "u" "t"',
    'accTitle: t', 'accDescr: y', 'accDescr {\nx\n}', '%% c', '%%{init: {"class":{}}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    '#amp;', '#35;', '#foo;', '#quot;', '+', '-', '#', '~', '$', '*', 'foo()', '+foo() int$', '-bar(a: int) : List~int~*', '+x: int', 'classDiagram',
    'classDiagram-v2', 'classDiagram\n', '\r\n', '\r', 'é', '日本', ' ', ' ', '😀', '<b>x</b>', '<a href="x">', '_blank', 'href', 'call', 'class', 'style',
]
stmts = [
    'class {n}', 'class {n} {{\n  +a\n  -b()\n}}', 'class {n}["l {n}"]', 'class {n}~T~', 'class {n}:::c', 'class {n}:::c {{\n +m\n}}', 'class {n} <<interface>>',
    'class {n} <<enum>> {{\n A\n B\n}}', '{n} : +x int', '{n} : +f(a) int$', '{n} : -g() void*', '{n} <|-- {m}', '{n} *-- {m} : has', '{n} o-- {m}', '{n} --> {m}',
    '{n} ..> {m}', '{n} ..|> {m}', '{n} -- {m}', '{n} .. {m}', '{n} "1" --> "*" {m}', '{n} "1" <|-- "n" {m} : lbl', '{n} ()-- {m}', '{n} --() {m}',
    '<<interface>> {n}', 'note "free {n}"', 'note for {n} "hi"', 'direction LR', 'direction RL', 'style {n} fill:#f00,stroke:#333',
    'classDef c fill:#f00', 'classDef c,d fill:#f00,color:#fff', 'cssClass "{n},{m}" c', 'click {n} href "http://x" "tip" _self', 'click {n} call fn(1, "2")',
    'callback {n} "cb"', 'link {n} "u"', 'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', 'namespace NS {{\n  class {n}\n  note "ns note"\n}}',
    'namespace A.B {{\n  class {n}\n}}', 'namespace O {{\n  namespace I {{\n    class {n}\n  }}\n}}', '{n}.{m} --> {m}', '`{n} x` --> {m}', '{n}~T~ --> {m}~U~',
    '%% comment', '', '{n}', '{n} : ', 'class {n} {{', 'class {n}:::', '[*] --> {n}', '{n} --> [*]',
]
names = ['A', 'B', 'C', 'Duck', 'Animal', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'class', 'note', 'style', 'link', 'click', 'cssClass']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['classDiagram', 'classDiagram', 'classDiagram-v2', '---\ntitle: T\n---\nclassDiagram', '%% c\nclassDiagram'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/class.json'))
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
