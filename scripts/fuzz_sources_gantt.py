#!/usr/bin/env python3
"""Mutated copies of the gantt corpus sources (or, with kind=structure, random gantt statements),
for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_gantt.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|~?`*<>=/\\ \n\t1x@&$+') + [
    'gantt', 'Gantt', 'GANTT', 'title ', 'title', 'section ', 'section', 'dateFormat ', 'dateFormat', 'axisFormat ', 'tickInterval ', 'includes ', 'excludes ',
    'todayMarker ', 'todayMarker off', 'inclusiveEndDates', 'topAxis', 'weekday monday', 'weekday sunday', 'weekday', 'weekend friday', 'weekend saturday', 'weekend',
    'weekends', 'excludes weekends', 'excludes 2024-01-03', 'includes 2024-01-03', 'YYYY-MM-DD', 'DD/MM/YYYY', 'HH:mm', 'X', 'x', '%Y-%m-%d', '%b %d', '1week', '2d',
    ':done', ':active', ':crit', ':milestone', ':vert', ': ', ':', ' :', 'done, ', 'active, ', 'crit, ', 'milestone, ', 'vert, ', 'after a1', 'after ', 'until a1', 'until ',
    '2024-01-01', '2024-01-0', '2024-13-01', '20240101', '1d', '0d', '3.5d', '10w', '1M', '1y', '2h', '15m', '30s', '100ms', '1x',
    'click ', 'click a1 href "u"', 'click a1 call f()', 'click a1 call f(1, 2)', 'click', 'click a1', 'href "', 'href', 'call ', 'call f(', 'call f()', ')', '(',
    'accTitle: t', 'accDescr: y', 'accDescr {\nx\n}', 'accDescr {', 'accDescr', 'accTitle', 'accTitle:', 'accDescription x', '%% c', '%%{init: {"gantt":{}}}%%', '%%{wrap}%%',
    '%%{', '%', '%%', '5% x', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\n', '#amp;', '#35;', '#foo;', '#quot;', '#', ';',
    '\r\n', '\r', 'é', '日本', ' ', ' ', ' ', '😀', '<br>', '<b>x</b>', '<a href="x">', '　',
]
stmts = [
    'title {t}', 'title', 'section {t}', 'section', 'dateFormat YYYY-MM-DD', 'dateFormat DD-MM-YYYY', 'dateFormat HH:mm', 'dateFormat x', 'dateFormat', 'axisFormat %d/%m', 'axisFormat',
    'tickInterval 1week', 'tickInterval', 'includes 2024-01-03', 'excludes weekends', 'excludes friday, saturday', 'excludes weekends, 2024-01-03', 'todayMarker off',
    'todayMarker stroke-width:5px,stroke:#0f0,opacity:0.5', 'todayMarker', 'inclusiveEndDates', 'topAxis', 'weekday monday', 'weekday funday', 'weekend friday', 'weekend sunday',
    '{t} :{id}, 2024-01-01, 3d', '{t} :done, {id}, 2024-01-02, 2d', '{t} :active, {id}, after {id2}, 5d', '{t} :crit, done, {id}, 2024-01-02, 2024-01-05',
    '{t} :milestone, {id}, 2024-01-03, 0d', '{t} :vert, {id}, 2024-01-03, 0d', '{t} :{id}, after {id2} {id3}, until {id2}', '{t} :3d', '{t} :2024-01-05, 3d', '{t} :done',
    '{t} :done,', '{t} :', '{t} 3d', '{t}', ':3d', ': a, b', '{t} :a, b, c, d', '{t} :{id}, 2024-01-01, until {id2}', '{t} :after {id2}, 2d', '{t} :{id}, , 2d',
    'click {id} href "http://x"', 'click {id} call fn()', 'click {id} call fn(1, "2")', 'click {id},{id2} href "u" call f()', 'click {id} call f() href "u"', 'click {id}', 'click',
    'click {id} href', 'click {id} href "u', 'click {id} call', 'click {id} call f', 'click {id} call f(', 'click\n{id} href "u"',
    'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', 'accDescr {{}}', 'accDescr {{\nx', 'accDescription x', '%% comment', '%%{{init: {{"gantt":{{"barHeight":30}}}}}}%%',
    '', '2024-01-01 {t} :a1, 2024-01-01, 1d', '{t}; :a1, 2024-01-01, 1d', '{t} :a1, 2024-01-01, 1d;', '{t} :a1, 2024-01-01, 1d # c', '5% {t} :1d', 'gantt',
]
names = ['A', 'B', 'Design task', 'x1', 'é', 'Task #1', 'a:b', 'task with: colon', 'title', 'section', 'click', 'milestone', 'done', 'after', '日本', 'c;d', '100% done']
ids = ['a1', 'b1', 'c1', 'task1', 'task2', 'x', 'after', 'until', 'a-b', '__proto__', 'é']
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['gantt', 'gantt', 'gantt', '---\ntitle: T\n---\ngantt', '%% c\ngantt', 'GANTT', ' gantt'])
        body = []
        for _ in range(random.randint(1, 8)):
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(t=random.choice(names), id=random.choice(ids), id2=random.choice(ids), id3=random.choice(ids)))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/gantt.json'))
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
