#!/usr/bin/env python3
"""Mutated copies of the sequence diagram corpus sources (or, with kind=structure, random sequence
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_sequence.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, re, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&$+') + [
    '->>', '-->>', '->', '-->', '-x', '--x', '-)', '--)', '<<->>', '<<-->>', '-|\\', '-|/', '--|\\', '--|/', '-\\\\', '-//', '/|-', '\\|-', '//-', '\\\\-', '/|--', '//--',
    '->>+', '->>-', '()', '->>()', '()->>', '+', '-', ': ', ':', ': hi', ':wrap: x', ':nowrap:y', ' as ', ' as', 'as', '@{', '}', '@{ "type": "database" }', '@{ type: queue, alias: Q }',
    '@{ type: nope }', '@{ "alias": 1 }', 'participant A', 'participant', 'actor B', 'actor', 'create participant C', 'create actor D', 'create', 'destroy A', 'destroy',
    'activate A', 'deactivate A', 'activate', 'note left of A: x', 'note right of A: y', 'note over A,B: z', 'note over A: w', 'note', 'left of', 'right of', 'over',
    'loop L', 'alt A', 'else B', 'opt O', 'par P', 'and Q', 'par_over R', 'critical C', 'option D', 'break E', 'rect rgb(1,2,3)', 'rect', 'rect red', 'box', 'box red G', 'box Aqua', 'box rgb(1 2 3) x',
    'box hsl(1,2%,3%) y', 'box rgba(1,2,3,.5)', 'box transparent T', 'box grey', 'box fooo bar', 'end', 'end\n', 'autonumber', 'autonumber 5', 'autonumber 5 2', 'autonumber off', 'autonumber 1.5',
    'autonumber .5 1.25', 'title T', 'title: U', 'title', 'accTitle: t', 'accDescr: y', 'accDescr {\nx\n}', 'accDescr {', 'links A: {"a":"b"}', 'link A: x @ y', 'properties A: {"k":1}', 'details A: id',
    'links A: [1,2]', 'links A: "ab"', 'link A: nope', 'link', 'links', '%% c', '%%{init: {"sequence":{"wrap":true}}}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '#',
    'sequenceDiagram', 'SequenceDiagram', '\r\n', '\r', 'é', '日本', ' ', ' ', '😀', '<b>x</b>', '<br/>', 'link', 'x', 'X', 'actor', 'Alice', 'Bob', 'A', 'B', ';', ';;', 'off', 'wrap:', 'nowrap:',
]
stmts = [
    'participant {n}', 'participant {n} as {m}', 'actor {n}', 'actor {n} as {m} x', 'participant {n}@{{ "type": "database" }}', 'participant {n}@{{ type: queue, alias: "Q" }} as {m}',
    'participant {n}@{{ type: control }}', 'participant {n} as wrap: long text', 'create participant {n}', 'create actor {n} as {m}', 'destroy {n}', '{n}->>{m}: hi', '{n}-->>{m}: hi',
    '{n}->{m}: hi', '{n}-->{m}: hi', '{n}-x{m}: hi', '{n}--x{m}: hi', '{n}-){m}: hi', '{n}--){m}: hi', '{n}<<->>{m}: both', '{n}<<-->>{m}: both', '{n}-|\\{m}: half', '{n}--|/{m}: half',
    '{n}/|-{m}: rev', '{n}\\\\--{m}: rev', '{n}->>+{m}: on', '{n}->>-{m}: off', '{n}->>({m}: x', '{n}()->>{m}: c', '{n}->>(){m}: c', '{n}()->>(){m}: c', '{n}->>{m}', '{n}->>{n}: self',
    'activate {n}', 'deactivate {n}', 'note left of {n}: l', 'note right of {n}: r', 'note over {n}: o', 'note over {n},{m}: two', 'note over {n},{m},{n}: three', 'note left of {n}',
    'loop every {n}\n  {n}->>{m}: x\nend', 'alt a\n  {n}->>{m}: x\nelse b\n  {m}->>{n}: y\nend', 'opt o\n  {n}->>{m}: x\nend', 'par a\n  {n}->>{m}: x\nand b\n  {m}->>{n}: y\nend',
    'par_over a\n  {n}->>{m}: x\nand b\n  {m}->>{n}: y\nend', 'critical c\n  {n}->>{m}: x\noption o\n  {m}->>{n}: y\nend', 'break b\n  {n}->>{m}: x\nend', 'rect rgb(0,255,0)\n  {n}->>{m}: x\nend',
    'rect transparent\n {n}->>{m}: x\nend', 'box {n} {m}\n  participant {n}\n  actor {m}\nend', 'box red\n participant {n}\nend', 'box rgb(1,2,3) T\n participant {n}\nend', 'box\n participant {n}\nend',
    'else x', 'and y', 'option z', 'end', 'autonumber', 'autonumber 10 5', 'autonumber off', 'title T {n}', 'title: Legacy', 'accTitle: A', 'accDescr: B', 'accDescr {{\n  multi\n  line\n}}',
    'links {n}: {{"a":"http://x"}}', 'link {n}: label @ http://x', 'properties {n}: {{"k":"v"}}', 'details {n}: id', '%% comment', '', '{n}', '{n}: x', '{n}->>', '->>{m}: x', '{n}->>{m}:', '# c',
    '{n} ->> {m} : spaced', '{n}-->> {m}: sp', 'link->>{m}: x', '{n}->>link: x', 'note over {n} , {m} : x', 'Note Over {n}: caps', 'LOOP x\n end', 'ACTIVATE {n}', '{n};{m}->>{n}: semi; x',
]
names = ['A', 'B', 'C', 'Alice', 'Bob', 'x1', '_q', 'é', 'a-b', '1a', 'o', 'end', 'note', 'link', 'actor', 'participant', 'loop', 'x', 'X', 'as', 'box']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['sequenceDiagram', 'sequenceDiagram', '---\ntitle: T\n---\nsequenceDiagram', '%% c\nsequenceDiagram', '\n\nsequenceDiagram'])
        body = []
        for _ in range(random.randint(1, 8)):
            n, m = random.choice(names), random.choice(names)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
# Two quirks of Mermaid 13 that diagrid does not copy (see the module docs of `src/sequence/mod.rs`):
# a `links`/`link`/`properties` line reads its JSON from the source as written, so an inline
# `%%{...}%%` directive or an HTML attribute quote stays in it; and the `title` rules take a lone CR
# for a CRLF. Mutants with either are not compared.
KNOWN = [re.compile(r'(?im)^[ \t]*(links?|properties)\b[^\n]*(%%\{|=")'), re.compile(r'(?i)title:?\r(?!\n)')]
def known(src):
    return any(k.search(src) for k in KNOWN)
corpus = json.load(open('tests/corpus/sequence.json'))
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
        if not known(s):
            out.append(s)
json.dump(out, sys.stdout)
