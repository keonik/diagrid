#!/usr/bin/env python3
"""Mutated copies of the agentflow corpus sources (or, with kind=structure, random class
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_agentflow.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&$+') + [
    '-->', '--x', '-.-', '--', '-.->', '---', '==>', '--o', '<-->', ' --> ', ' -- ', '-.', '-. ', '|', '|x|', '-->|lbl|', '-- txt -->', '-- txt --x',
    '&', ' & ', ':::', ':::cls', '@{', '@{ shape: tool }', '@{ shape: hex, label: "x" }', '@{ view: collapsed }', '@{ x: 1, y: 2 }', '@{ shape: nope }', '@{ shape: input, }', '}',
    'flow', 'flow a', 'flow a[T]', 'flow a[T]@{ view: collapsed }', 'end', 'global', 'connector c', 'connector c[T]', 'connector connectors',
    'agentflow', 'agentflow-beta', 'agentflow LR', 'agentflow-beta TB', 'agentflow\n', 'agentflow v', 'agentflow >', 'agentflow BR',
    'direction LR', 'direction TB', 'direction BT', 'direction RL', 'direction TD', 'direction', '%% direction LR',
    'style a fill:#f00', 'style a fill:#f00;', 'classDef c fill:#f00,stroke:#333', 'classDef default fill:#fff', 'class a c', 'class a,b c',
    'linkStyle 0 stroke:red', 'linkStyle default interpolate basis', 'linkStyle 0,1 interpolate linear stroke:#f00', 'linkStyle 9 stroke:red',
    'click a "u"', 'click a href "u" "t" _blank', 'click a call f()', 'click a call f(a,b) "tip"', 'click a cb', 'click a href',
    'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', '%% c', '%%{init: {"flowchart":{"inheritDir":true}}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    '[', ']', '(', ')', '[[', ']]', '([', '])', '[(', ')]', '(((', ')))', '((', '))', '{{', '}}', '[/', '/]', '[\\\\', '\\\\]', '(-', '-)', '>', '[|', 'a:b|',
    '"', '"`', '`"', '"x"', '#amp;', '#35;', '&amp;', '<br>', '<b>x</b>', 'é', '日本', '😀', '\r\n', '\r', ' ', 'v', '^', '<', 'e1@', 'e1@-->', 'e1@{ animate: true }',
    'tool', 'input', 'decision', 'task', 'refdoc', 'action', 'default', 'interpolate', 'href', '_blank', 'call', 'click', 'style', 'linkStyle', 'classDef', 'class',
]
stmts = [
    '{n}', '{n}[{m}]', '{n}["{m} text"]', '{n}({m})', '{n}{{{m}}}', '{n}(({m}))', '{n}([{m}])', '{n}[[{m}]]', '{n}[({m})]', '{n}(((x)))', '{n}>{m}]', '{n}[/{m}/]', '{n}[\\{m}\\]',
    '{n} --> {m}', '{n} --x {m}', '{n} -.- {m}', '{n} -- text --> {m}', '{n} -- text --x {m}', '{n} -->|lbl| {m}', '{n} --> {m} --> {n}', '{n} & {m} --> {n} & {m}',
    '{n} ---> {m}', '{n} -.-> {m}', '{n} ==> {m}', 'e1@{n} --> {m}', '{n} e1@--> {m}', '{n}:::c --> {m}',
    '{n}@{{ shape: tool }}', '{n}@{{ shape: input, label: "L" }}', '{n}@{{ shape: decision }}', '{n}@{{ shape: refdoc }}', '{n}@{{ shape: action }}', '{n}@{{ shape: circle }}',
    '{n}@{{ shape: stadium }}', '{n}@{{ shape: nope }}', '{n}@{{ view: collapsed }}', '{n}@{{ x: 10, y: 20 }}', '{n}@{{ label: 5 }}', '{n}@{{\n  shape: tool,\n  note: "x",\n}}',
    '{n}@{{ shape: tool }} & {m}', '{n}@{{ shape: tool }}  ',
    'flow {n}\n  {m}\nend', 'flow {n}[T {m}]\n  {m} --> {n}x\nend', 'flow\n  {m}\nend', 'flow {n}\n  flow {m}\n    q\n  end\nend', 'flow {n}@{{ view: collapsed }}\n  {m}\nend',
    'flow {n}\n  direction LR\n  {m}\nend', 'global\n  {n}\nend', 'connector {n}', 'connector {n}[Title]', 'connector {n}@{{ protocol: http }}', '{n}@{{ protocol: http }}',
    'flow {n}\n  {m}', 'end', 'flow {n}\n flow {m}\n  {n}\n end\nend',
    'style {n} fill:#f00,stroke:#333', 'classDef c fill:#f00', 'classDef c,d fill:#f00,color:#fff', 'class {n},{m} c', 'linkStyle 0 stroke:#f00', 'linkStyle default stroke:#f00',
    'linkStyle 0,1 interpolate basis', 'click {n} "http://x" "tip" _self', 'click {n} call fn(1,2)', 'click {n} cb', 'click {n} href "u"',
    'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', 'direction LR', '%% comment', '{n} %% trailing', '', ';', '{n};', '{n} --> {m};',
]
names = ['A', 'B', 'a1', 'x_y', 'é', 'connectors', 'end', 'flow', 'global', 'agentflow', 'o', 'x', 'v', 'default', 'style', 'class', 'click', '1', 'a-b', 'Agent', 'tool']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['agentflow', 'agentflow', 'agentflow-beta', 'agentflow LR', 'agentflow-beta TB', '---\ntitle: T\n---\nagentflow', '%% c\nagentflow TB', 'agentflow\n'])
        body = []
        for _ in range(random.randint(1, 7)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/agentflow.json'))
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
