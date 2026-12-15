#!/usr/bin/env python3
"""Mutated copies of the railroad corpus sources (or, with kind=structure, random rules in each
of the four notations), for differential fuzzing against Mermaid's parsers.
   usage: fuzz_sources_railroad.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|?`*+<>=/\\ \n\t1x@&!$') + [
    'railroad-beta', 'railroad-ebnf-beta', 'railroad-abnf-beta', 'railroad-peg-beta', 'RAILROAD-BETA', 'railroad-betax', 'railroad',
    'sequence(', 'choice(', 'optional(', 'oneOrMore(', 'zeroOrMore(', 'terminal("a")', 'nonterminal("b")', 'special("c")', 'terminal(', 'terminal("',
    'sequenceX', 'choice', 'terminal', ' = ', '::=', '<-', ' ;', ';\n', '|', '/', ',', '(*', '*)', '/*', '*/', '? x ?', '?', '??', '- ', '---\n', '---',
    '%x41', '%d65-90', '%b1.0.1', '%x', '3*5', '*', '2', '1*', '*3', '#', '# c', '; c', '%% c', '%%{init: {"theme":"dark"}}%%', '%%{', '}%%',
    'title T', 'title "T"', 'titleX', 'accTitle: t', 'accDescr: d', 'accDescr {\nx\n}', 'accDescr {', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n',
    '#amp;', '#35;', '#foo;', '#quot;', '#bsol;', '&amp;', '&', '\\n', '\\"', '\\', '"', "'", '\r\n', '\r', 'é', '日本', '😀', ' ', ' ', '_', '-', 'a-b',
    '((', '))', '[[', ']]', '{{', '}}', '.', '!', '&x', '!"a"', '[a-z]', '<x>', '<<', '>>',
]
def ir(d):
    if d <= 0 or random.random() < 0.3:
        return random.choice(['terminal("t")', 'nonterminal("n")', 'special("s")', 'terminal("a\\nb")', 'terminal("#amp;")', "terminal('q')", 'terminal("")'])
    k = random.choice(['sequence', 'choice', 'optional', 'oneOrMore', 'zeroOrMore'])
    if k in ('sequence', 'choice'):
        return k + '(' + ', '.join(ir(d - 1) for _ in range(random.randint(1, 3))) + ')'
    return k + '(' + ir(d - 1) + ')'
def ebnf(d):
    if d <= 0 or random.random() < 0.3:
        return random.choice(['"t"', "'t'", 'name', 'other', '? any ?', '"a\\nb"', '"#amp;"'])
    k = random.choice(['seq', 'alt', 'opt', 'rep', 'grp', 'post', 'exc'])
    if k == 'seq': return (random.choice([' ', ' , '])).join(ebnf(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'alt': return ' | '.join(ebnf(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'opt': return '[ ' + ebnf(d - 1) + ' ]'
    if k == 'rep': return '{ ' + ebnf(d - 1) + ' }'
    if k == 'grp': return '( ' + ebnf(d - 1) + ' )'
    if k == 'exc': return ebnf(d - 1) + ' - ' + ebnf(d - 1)
    return ebnf(d - 1) + random.choice(['?', '*', '+'])
def abnf(d):
    if d <= 0 or random.random() < 0.3:
        return random.choice(['"t"', 'name', 'other-1', '%x41', '%x41-5A', '%d1.2.3', '"#amp;"'])
    k = random.choice(['seq', 'alt', 'opt', 'grp', 'rep'])
    if k == 'seq': return ' '.join(abnf(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'alt': return ' / '.join(abnf(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'opt': return '[ ' + abnf(d - 1) + ' ]'
    if k == 'grp': return '( ' + abnf(d - 1) + ' )'
    return random.choice(['*', '1*', '*3', '2*5', '2', '0*1', '0*0']) + abnf(d - 1)
def peg(d):
    if d <= 0 or random.random() < 0.3:
        return random.choice(['"t"', "'t'", 'Name', 'Other', '.', '"a\\tb"', '"#amp;"'])
    k = random.choice(['seq', 'alt', 'grp', 'pre', 'suf'])
    if k == 'seq': return ' '.join(peg(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'alt': return ' / '.join(peg(d - 1) for _ in range(random.randint(1, 3)))
    if k == 'grp': return '(' + peg(d - 1) + ')'
    if k == 'pre': return random.choice(['&', '!']) + peg(d - 1)
    return peg(d - 1) + random.choice(['?', '*', '+'])
NOTATIONS = [('railroad-beta', '=', ir), ('railroad-ebnf-beta', random.choice(['=', '::=']), ebnf), ('railroad-abnf-beta', '=', abnf), ('railroad-peg-beta', '<-', peg)]
if kind == 'structure':
    out = []
    for _ in range(per):
        head, _, gen = random.choice(NOTATIONS)
        define = {'railroad-beta': '=', 'railroad-ebnf-beta': random.choice(['=', '::=']), 'railroad-abnf-beta': '=', 'railroad-peg-beta': '<-'}[head]
        lines = [head]
        if random.random() < 0.3: lines.append(random.choice(['title T', 'title "T t"', 'accTitle: a', 'accDescr: d', 'accDescr {\n  a  b\n\n c \n}']))
        for _ in range(random.randint(1, 5)):
            name = random.choice(['a', 'b', 'Rule', 'x-y', 'expr', 'a', 'choice', 'titleA', 'é'])
            end = ' ;' if head != 'railroad-abnf-beta' or random.random() < 0.8 else ' ; x'
            lines.append(f'{name} {define} {gen(random.randint(0, 4))}{end}' if random.random() < 0.95 else f'{name} {define} {gen(3)}')
        out.append('\n'.join(lines) + random.choice(['', '\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/railroad.json'))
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
