#!/usr/bin/env python3
"""Mutated copies of the flowchart corpus sources, for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_flowchart.py [per_case=8] [seed=1] [max_edits=3] > sources.json"""
import json, random, re, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
corpus = json.load(open('tests/corpus/flowchart.json'))
pool = list('{}[]():;,"\'#%-.|o~?`*<>=/\\ \n\t1x@&v') + [
    '-->', '---', '-.->', '==>', '~~~', '--', '==', '-.', '<-->', 'x--x', 'o--o', '--x', '-..->', '===', '|text|', '["a"]', '(("x"))', '{{x}}',
    '[/x/]', '[\\x\\]', '[/x\\]', '(-x-)', '([x])', '[[x]]', '[(x)]', '(((x)))', '>x]', '[|a:b|x]', '@{ shape: rect }', '@{', '}', '@{ label: "a\nb" }',
    'subgraph X', 'subgraph', 'end', 'direction LR', 'direction', 'style A fill:#f00;', 'style A fill:#f00, stroke:#000', 'classDef c fill:#fff', 'class A c',
    'click A "u" "t"', 'click A call f()', 'click A href "u" _blank', 'linkStyle 0 stroke:red', 'linkStyle default interpolate basis', ':::k', 'e1@', 'e1@-->',
    ' & ', 'accTitle: t', 'accDescr {x}', 'accDescr: y', '%% c', '%%{init: {"flowchart":{"inheritDir":true}}}%%', "%%{init: {'flowchart': {'inheritDir': 1}}}%%", '%%{initialize: {"flowchart":{"inheritDir":false}}}%%', '%%{ init : { "flowchart" : { "inheritDir" : "x" } } }%%', '%%{init: {"flowchart":{"inheritDir":tru}}}%%', '%%{wrap}%%', '---\nconfig:\n  flowchart:\n    inheritDir: true\n---\n', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '#amp;', '#35;', '#foo;', '"x y"', '"`md`"',
    'A@{ icon: x, w: 3 }', 'flowchart-elk', 'swimlane-beta', 'graph', 'flowchart TD', '\r\n', '\r', 'é', '日本', ' ', ' ', '😀',
    '<b>x</b>', '<a href="x">', 'default', 'interpolate', 'x', 'o', 'v', 'LR', 'TD', 'BR', '^', '<br/>', '_blank', 'href', 'call', 'class', 'style',
]
# embedded `mermaid id { … }` blocks hold other diagrams, which Mermaid parses and diagrid does not
embed = re.compile(r'^[ \t]*mermaid[ \t]+\S.*\{[ \t]*$', re.M)
srcs = [c['source'] for c in corpus if len(c['source']) < 3000 and not embed.search(c['source'])]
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
        # Mermaid reads shape data from the source in place, and a directive between the `@` and
        # the `{` (which it removes) leaves it reading the directive: a quirk diagrid does not copy
        # (and Mermaid's scan for comment lines is order dependent where a directive follows one
        # or two `%` at the start of a line below a blank line: `%%%{` and `%%%%{`)
        if '@%%{' in s or '%%%{' in s:
            continue
        out.append(s)
json.dump(out, sys.stdout)
