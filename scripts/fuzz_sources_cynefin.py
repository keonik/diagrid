#!/usr/bin/env python3
"""Mutated copies of the cynefin diagram corpus sources (or, with kind=structure, random cynefin
diagram statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_cynefin.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('[]():;,"\'#%-.|~?`*<>=/\\ \n\t1x@&$+}{eE') + [
    'cynefin-beta', 'cynefin-beta:', 'Cynefin-beta', 'cynefin', 'cynefin-betax', 'complex', 'complicated', 'clear', 'chaotic', 'confusion', 'Complex', 'complexity', 'compl', '-->', '--', '->', ' --> ', ':', ' : ',
    '"a"', "'b'", '"a b"', '"', "'", '"a\\"b"', '"a\\', '"`md`"', '"<br>"', '"#amp;"', '"#35;"', 'title', 'title T', 'title  a   b', 'title\tT', 'titleX', 'accTitle: t', 'accTitle t', 'accDescr: d', 'accDescr { d }', 'accDescr {\n  a\n\n  b\n}', 'accDescr {', 'accDescr',
    '%% c', 'x %% c', '%%{init: {"cynefin":{"seed":1}}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\nx\n---', '\n---\n', 'style a:#f00;', 'classDef x:#f00;', '\r\n', '\r', 'é', '日本', ' ', ' ', ' ', '😀', '<b x="y">z</b>', '__proto__',
]
doms = ['complex', 'complicated', 'clear', 'chaotic', 'confusion']
items = ['"Probe"', "'Sense'", '"a b"', '"x\\ny"', '"#amp;"', '"`m`"', '"<br>z"', '""', '"q\\"q"', '"é"']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['cynefin-beta', 'cynefin-beta', 'cynefin-beta:', '---\ntitle: T\n---\ncynefin-beta', '%% c\ncynefin-beta', 'cynefin-beta title X', 'cynefin-beta%% x'])
        body = []
        for _ in range(random.randint(0, 10)):
            r = random.random()
            d = random.choice(doms); e = random.choice(doms)
            if r < 0.35: body.append(random.choice(['', '  ', '    ']) + d + random.choice(['', ' ', '\n    ']) + ' '.join(random.sample(items, random.randint(0, 3))))
            elif r < 0.55: body.append(random.choice(['', '  ']) + d + random.choice([' --> ', '-->', ' -->']) + e + random.choice(['', ' : "lbl"', ': "x"', ' :"y"', ' : z']))
            elif r < 0.7: body.append(random.choice(['title T', 'title', 'accTitle: t', 'accDescr: d', 'accDescr { a\n b }', 'title a  b']))
            elif r < 0.8: body.append(random.choice(items))
            elif r < 0.9: body.append(random.choice(['%% c', '  %% c', '', 'x %% c']))
            else: body.append(random.choice(pool))
        sep = random.choice(['\n', '\n', '\n', '\n\n', '\r\n'])
        out.append(head + random.choice(['\n', '\n', '\n\n', ' ']) + sep.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/cynefin.json'))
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
