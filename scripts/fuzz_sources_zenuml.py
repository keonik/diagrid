#!/usr/bin/env python3
"""Mutated copies of the zenuml diagram corpus sources (or, with kind=structure, random zenuml
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_zenuml.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*<>=/\\ \n\t1x@&$+') + ['%% c', '%%{init: {"x":1}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '\r\n', '\r', 'é', '日本', ' ', '\xa0', '😀', '#amp;', '#35;', '#foo;', '#quot;', '<b>x</b>', '<a href="x">', 'zenuml', 'title', 'title T', 'title x y', 'accTitle: t', 'accTitle', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', '@Actor', '@Database A', '@Starter(A)', '@Starter', '@starter A', '@return', '@reply', '@startuml', '@enduml', '@EC2 X', '@constructor A', '@toString B', '@__proto__ C', '@actor', '<<iface>>', '<<', '<<>>', 'as', 'as "x y"', 'group', 'group G {', 'group G #red {\n A\n }', 'new', 'new A()', 'return', 'return x', 'if', 'if(x){', 'else', 'else if(y){', 'while(a){', 'for(i){', 'forEach(x){', 'loop(3){', 'opt{', 'par{', 'try{', 'catch(e){', 'finally{', 'critical{', 'section{', 'frame{', 'ref(A,B) text', 'ref', 'const', 'await', 'static x = A.m()', 'true', 'nil', '-->', '->', '== div ==', '==', '=', '==x', '//', '// c', '/* b */', '/*', '*/', ':', ': hi', ';', '{', '}', '(', ')', '.', ',', '"s"', '"a\\"b"', '"a""b"', '"', '123', '1.5', '#fff', '#red', '#12', 'A.m()', 'A->B: x', 'A-->B: y', 'a-b', '1a', 'constructor', 'toString', 'valueOf', 'hasOwnProperty', '__proto__', 'isPrototypeOf', 'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '120', 'A 130 #abc', 'é', '日本', '😀']
stmts = ['{n}.{m}()', '{n}.{m}(a, "b", c)', '{n}.{m} {{\n  return x\n}}', '{n}.{m}() {{ {m}.z() }}', '{n}->{m}: hi', '{n}->{m}', '{n}-->{m}: ok', '@return {n}->{m}: r', '@return {n}-->{m}', '{n}', '@Actor {n}', '@Database {n} as "Long {m}"', '@Actor @Boundary {n}', '<<svc>> {n}', '{n} #ff0000', '{n} 150', '{n} as {m}', '@Starter({n})', 'new {n}()', '{n} = new {m}(1)', 'x = {n}.{m}()', 'String s = {n}.{m}()', 'const k = {n}.{m}()', 'await {n}.{m}()', 'var = await {n}.{m}()', '{m}()', '{m}(x)', '{n} = {m}(1)', '{n}->new {m}()', '{n}->{m}.go()', 'return', 'return {n}', 'return {n}.{m}()', 'title {n} {m}', 'accTitle: {n}', 'accDescr: {n}', 'group {n} {{\n  A\n  @Actor B\n}}', 'group {{\n A\n}}', 'group "{n} {m}" #fff {{\n C\n}}', 'if({n}) {{\n  A.x()\n}} else if({m}) {{\n  B.y()\n}} else {{\n  C.z()\n}}', 'if {{ A.b() }}', 'while({n}) {{ {m}.k() }}', 'loop {{\n A.k()\n}}', 'loop({n}) {{\n A.k()\n}}', 'opt {{ A.k() }}', 'opt {n} {{ A.k() }}', 'par {{ A.k() }}', 'critical("{n}") {{ A.k() }}', 'section {n} {{ A.k() }}', 'frame {{ A.k() }}', 'try {{\n A.x()\n}} catch(e) {{\n B.y()\n}} finally {{\n C.z()\n}}', 'try {{ A.x() }}', 'ref({n}, {m}) {n} {m}', 'ref', 'ref {n}', '== {n} ==', '==', '// {n}', '/* {n} */', '', ';', '@startuml', '@enduml', '{n}.{m}(\n  x,\n  y\n)', '{n}.{m} // trailing', '// c1\n// c2\n{n}.{m}()', '{n}->{m}: {{ x }}', '{n}.{m}() {{\n  {m}->{n}: back\n}}', 'zenuml', '{n}.{{']
names = ['A', 'B', 'Alice', 'Bob', 'x y', 'é', 'a-b', '"q"', 'a.b', 'service', 'constructor', 'toString', 'valueOf', '__proto__', 'new', 'return', 'if', 'group', 'title', 'zenuml', 'as', '$x', '1a', 'a%b', 'a>b', 'a@b', 'a#b']
heads = ['zenuml', 'zenuml', 'zenuml\n  title T', '---\ntitle: FM\n---\nzenuml', '%% c\nzenuml', '\nzenuml', 'zenuml x', 'zenuml;', 'zenuml // c', '@startuml\nzenuml', 'zenuml\n@startzenuml', '// c\nzenuml']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        for _ in range(random.randint(0, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/zenuml.json'))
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
