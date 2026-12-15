#!/usr/bin/env python3
"""Mutated copies of the packet diagram corpus sources (or, with kind=structure, random packet
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_packet.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('",\n\r\t #%-.:;\'`*<>=/\\ 0123456789+&$()[]{}') + [
    '""', '"a"', "'a'", '"`a`"', 'packet', 'packet-beta', 'packet-betax', 'packetx', 'Packet', 'PACKET', '\n\n', ' \n', 'é', '日', '😀', '#amp;', '#35;', '#foo;', '#x;', '&amp;',
    '0-15', '16-31', '0', '1', '01', '1.5', '10.', '+8', '+0', '-1', '5-2', '1-', '-5', '999999999999999999999', '0-99999', '1e3',
    ': ', ':', '---', '---\n', '---\nx: 1\n---', 'title', 'title x', 'title  a   b ', 'titlex', 'accTitle: t', 'accTitle', 'accTitle:', 'accDescr: d', 'accDescr {', 'accDescr { x }', 'accDescr {\n  a\n\n  b  c\n}', 'accDescr',
    '%% c', '%%{init: {"packet":{"bitsPerRow":8}}}%%', '%%{init: {"packet":{"bitsPerRow":"4"}}}%%', '%%{init: {"packet":{"bitsPerRow":0}}}%%', '%%{init: {"packet":{"bitsPerRow":1.5}}}%%', '%%{init: {"packet":{"bitsPerRow":"0x10"}}}%%',
    '---\ntitle: T\nconfig:\n  packet:\n    bitsPerRow: 16\n---\n', '---\ntitle: [\n---\n', '\\', '\\n', '\\"', '\x00', '\x0b', '\u2028', '\u00a0', ';',
]
stmts = [
    '{k}: "{n}"', '{k}-{j}: "{n}"', '+{k}: "{n}"', "{k}: '{n}'", '{k}: "`{n}`"', '{k}: {n}', '{k} "{n}"', '{k}: "{n}" x', '{k}-: "{n}"', '{k}: "{n}\\"q\\" \\n"',
    'title {n}', 'title', 'accTitle: {n}', 'accDescr: {n}', 'accDescr {{\n  {n}\n  {n}\n}}', '%% {n}', '', '  ', '{k}: "{n}" %% c', '{k}: "multi\nline"', '---\n{n}\n---', '{k}-{j}: "{n} #35; #amp;"',
]
names = ['a', 'b', 'Source Port', 'é', 'x y', '', 'title', 'packet', '1', '`z`', ' sp ']
heads = ['packet', 'packet-beta', 'packet-beta', '---\ntitle: T\n---\npacket-beta', '%% c\npacket', 'packet\n', 'packetx', 'Packet', '---\nconfig:\n  packet:\n    bitsPerRow: 8\n---\npacket-beta', '%%{init: {"packet":{"bitsPerRow":4}}}%%\npacket-beta']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(heads)
        body = []
        nxt = 0
        for _ in range(random.randint(1, 8)):
            # mostly contiguous fields, sometimes not
            w = random.choice([1, 1, 2, 4, 8, 16, 31, 32, 33, 64, 100])
            k = nxt if random.random() < 0.85 else random.choice([nxt + 1, max(0, nxt - 1), 0, nxt + 5])
            j = k + w - 1
            if random.random() < 0.1: j = random.choice([k - 1, 0, k])
            nxt = j + 1
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(k=k, j=j, n=random.choice(names)))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/packet.json'))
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
