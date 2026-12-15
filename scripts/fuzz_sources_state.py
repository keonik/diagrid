#!/usr/bin/env python3
"""Mutated copies of the state diagram corpus sources, or random state diagrams built from the
   statements of the grammar, for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_state.py [per_case=8] [seed=1] [max_edits=3] > sources.json
          fuzz_sources_state.py structure [count=3000] [seed=1] > sources.json"""
import json, random, re, sys

POOL = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&v') + [
    '-->', '--', ':::', '[*]', '[*] --> A', 'state A {', 'state', 'state "x y" as Z', 'state f <<fork>>', 'state j <<join>>', 'state c <<choice>>', '<<fork>>', '[[choice]]',
    'note left of A : t', 'note right of A', 'end note', 'note "x" as N', 'note over A', 'direction LR', 'direction BT', 'direction', 'classDef c fill:#f00;', 'classDef default x',
    'class A c', 'style A fill:#f00,stroke:#333;', 'click A "u" "t"', 'click A href "u"', 'hide empty description', 'scale 300 width', 'scale', 'accTitle: t', 'accDescr: d',
    'accDescr {\nx\n}', '%% c', '%%{init: {}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '\r\n', '\r', 'é', '日本', '😀', ' ', ' ',
    'A@{ view: collapsed }', 'mermaid X["T"] {\nflowchart LR\nA-->B\n}', 'mermaid X {', '}', 'stateDiagram-v2', 'stateDiagram', 'default', 'href', 'root', 'as', 'Left Of', 'LEFT OF',
]


def mutate(srcs, per, max_edits):
    out = []
    # embedded `mermaid id { … }` bodies are other diagrams, which Mermaid parses and diagrid does not
    embed = re.compile(r'^[ \t]*mermaid[ \t]+\S.*\{[ \t]*$', re.M)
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
                    s = s[:i] + random.choice(POOL) + s[i:]
                elif r < 0.75:
                    lines = s.split('\n')
                    if len(lines) > 1:
                        a, b = random.sample(range(len(lines)), 2); lines[a], lines[b] = lines[b], lines[a]; s = '\n'.join(lines)
                elif r < 0.85:
                    lines = s.split('\n'); k = random.randrange(len(lines)); lines.insert(k, lines[k]); s = '\n'.join(lines)
                elif r < 0.93:
                    s = s[:i]
                else:
                    s = s[:i] + random.choice(POOL) + s[i + 1:]
            if embed.search(s):
                continue
            out.append(s)
    return out


IDS = ['A', 'B', 'C', 'D', 'E', 'a1', 'x_y', 'Idle', 'root', 'sg', 'one', 'é', '1', 'end', 'state2', 'default', 'f', 'j', 'c', 'start']
LABELS = ['go', 'x y', 'a: b', 'with #amp; ent', '', ' ', 'q"uote', 'x;y', '<b>x</b>', '😀']
STYLES = ['fill:#f9f', 'fill:#f9f,stroke:#333,stroke-width:4px', 'color:red', 'stroke:#000,color:#fff', 'fill:#f9f;', 'a:b, c:d', 'color:#fff;fill:#000']


def nid():
    return random.choice(IDS)


def endpoint():
    r = random.random()
    if r < 0.2:
        return '[*]'
    n = nid()
    if r < 0.3:
        return n + ':::' + random.choice(['k', 'hot', 'x1'])
    return n


def statement(depth, inside):
    r = random.random()
    if r < 0.30:
        s = endpoint() + ' --> ' + endpoint()
        if random.random() < 0.5:
            s += random.choice([' : ', ': ', ':']) + random.choice(LABELS)
        return s
    if r < 0.38:
        return nid() + random.choice([' : ', ': ']) + random.choice(LABELS)
    if r < 0.42:
        return nid()
    if r < 0.50 and depth < 4:
        name = nid()
        head = random.choice(['state %s {', 'state "Long %s" as %s {', 'state %s{'])
        head = head % ((name,) * head.count('%s'))
        body = '\n'.join(statement(depth + 1, True) for _ in range(random.randint(0, 4)))
        if random.random() < 0.4:
            body += '\n--\n' + '\n'.join(statement(depth + 1, True) for _ in range(random.choice([0, 1, 2])))
        return head + '\n' + body + '\n}'
    if r < 0.55:
        return random.choice(['state "Desc %s" as %s', 'state "x" as %s : more', 'state %s', 'state a b', 'state "`md`" as %s']).replace('%s', nid())
    if r < 0.60:
        return 'state %s <<%s>>' % (nid(), random.choice(['fork', 'join', 'choice', 'FORK', 'x']))
    if r < 0.66:
        side = random.choice(['left of', 'right of', 'Left Of', 'RIGHT OF'])
        if random.random() < 0.5:
            return 'note %s %s : %s' % (side, nid(), random.choice(LABELS))
        return 'note %s %s\n  line one\n  line two\nend note' % (side, nid())
    if r < 0.70:
        return 'direction ' + random.choice(['TB', 'BT', 'LR', 'RL', 'lr', 'XX'])
    if r < 0.74:
        return 'classDef %s %s' % (random.choice(['k', 'hot', 'x1', 'default']), random.choice(STYLES))
    if r < 0.78:
        return 'class %s %s' % (','.join(nid() for _ in range(random.randint(1, 3))), random.choice(['k', 'hot']))
    if r < 0.82:
        return 'style %s %s' % (','.join(nid() for _ in range(random.randint(1, 3))), random.choice(STYLES))
    if r < 0.85:
        return random.choice(['click %s "http://x" "tip"', 'click %s href "http://x"', 'click %s']) % nid()
    if r < 0.88:
        return random.choice(['accTitle: T', 'accDescr: D', 'accDescr {\n  multi\n    line\n}', 'hide empty description', 'scale 200 width', 'scale 200'])
    if r < 0.90 and inside:
        return '--'
    if r < 0.93:
        return random.choice(['%% comment', '# hash comment', '%%{init: {}}%%', ''])
    if r < 0.96:
        return random.choice(['note "floating" as N1', 'note "x" as N2', 'A@{ view: collapsed }'])
    return random.choice(['[*]', '[*] --> [*]', 'A --> B --> C', 'A -> B', '-->', 'state {', '}', '{'])


def structure(count):
    out = []
    for _ in range(count):
        head = random.choice(['stateDiagram-v2', 'stateDiagram', 'stateDiagram-v2', 'stateDiagram-V2'])
        pre = random.choice(['', '', '', '---\ntitle: T\n---\n', '%% c\n', '\n\n'])
        sep = random.choice(['\n', '\n', '\n', '\r\n'])
        body = [statement(0, False) for _ in range(random.randint(1, 12))]
        out.append(pre + head + '\n' + sep.join('  ' + b for b in body))
    return out


if len(sys.argv) > 1 and sys.argv[1] == 'structure':
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 3000
    random.seed(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    json.dump(structure(count), sys.stdout)
else:
    per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
    random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
    corpus = json.load(open('tests/corpus/state.json'))
    srcs = [c['source'] for c in corpus if len(c['source']) < 3000]
    json.dump(mutate(srcs, per, max_edits), sys.stdout)
