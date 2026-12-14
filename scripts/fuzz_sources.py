#!/usr/bin/env python3
"""Mutated copies of the corpus sources, for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources.py [per_case=8] [seed=1] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
corpus = json.load(open('tests/corpus/er.json'))
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1') + ['to', 'end', 'subgraph X', ' one or more ', ' zero or one ', 'PK', 'FK', ',', 'style A fill:#f00;', 'classDef c fill:#fff', 'class A c', 'direction LR', 'accTitle: t', 'accDescr {x}', '%% c', '%%{init: {}}%%', ':::k', '||--o{', '}o..o|', 'optionally to', 'u', '1', ' ', '\r\n', '#amp;', '#35;', '"x y"', '`md`']
out = []
for c in corpus:
    src = c['source']
    for _ in range(per):
        s = src
        for _ in range(random.randint(1, 3)):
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
