#!/usr/bin/env python3
"""Mutated copies of the gitGraph corpus sources (or, with kind=structure, random gitGraph
statements), for differential fuzzing against Mermaid's parser.
   usage: fuzz_sources_gitgraph.py [per_case=8] [seed=1] [max_edits=3] [kind=mutate|structure] > sources.json"""
import json, random, sys
per = int(sys.argv[1]) if len(sys.argv) > 1 else 8
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
max_edits = int(sys.argv[3]) if len(sys.argv) > 3 else 3
kind = sys.argv[4] if len(sys.argv) > 4 else 'mutate'
pool = list('{}[]():;,"\'#%-.|~?`*<>=/\\ \n\t1x@&$+_') + [
    'commit', 'commit ', 'branch ', 'checkout ', 'switch ', 'merge ', 'cherry-pick ', 'id:', 'id: ', 'msg:', 'msg: ', 'tag:', 'tag: ', 'type:', 'type: ', 'parent:', 'order:', 'order: ', 'order: 2',
    'NORMAL', 'REVERSE', 'HIGHLIGHT', 'type: HIGHLIGHT', 'type: REVERSE', 'type:NORMAL', 'type: merge', 'main', 'develop', 'feature/x', 'a.b', 'a-b', '"a b"', "'q'", '"', "'", '""', '"\\""', '"\\n"',
    '"a#amp;b"', '"#35;"', '"#foo;"', '"<a href="x">"', 'gitGraph', 'gitGraph:', 'gitGraph LR:', 'gitGraph TB:', 'gitGraph BT:', 'gitGraph TB', 'LR', 'TB', 'BT', 'LR:', 'gitGraph\n',
    'title', 'title x', 'title  a   b', 'titled', 'accTitle: t', 'accTitle', 'accDescr: y', 'accDescr {\n x\n y\n}', 'accDescr {', 'accDescr', '%% c', '%%{init: {"gitGraph":{"mainBranchName":"trunk"}}}%%',
    '%%{init: {"gitGraph":{"mainBranchOrder":3}}}%%', '%%{wrap}%%', '---\ntitle: T\n---\n', '---\ntitle: [\n---\n', '---\nconfig:\n  gitGraph:\n    mainBranchName: x\n---\n', '\r\n', '\r',
    'é', '日本', ' ', '  ', '\t', '😀', '\u00a0', '\u2028', '1', '0', '10', '007', '1.5', '12.', 'cherry-pick03', 'commits', 'merged', 'main2', 'style a:#f;', '0-1234567', '1-3c6ef36', '2-daa66d1',
]
names = ['main', 'dev', 'a', 'b', 'feat', 'x1', '_q', 'é', 'a-b', 'a.b', 'a/b', '1a', 'commit', 'title', 'order', 'type']
ids = ['A', 'B', 'C', 'x', 'm1', '0-9e3779b', '1-3c6ef36', '', 'a b', 'é']
stmts = [
    'commit', 'commit', 'commit id: "{i}"', 'commit id: "{i}" tag: "v1"', 'commit msg: "hello {i}"', 'commit "bare"', 'commit id: "{i}" type: HIGHLIGHT', 'commit type: REVERSE id: "{i}"',
    'commit id: "{i}" tag: "a" tag: "b"', 'commit tag: ""', 'commit id: ""', 'commit id: "{i}" id: "{j}"', 'commit msg: "x" "y"', 'commit type: NORMAL', 'commit type: MERGE',
    'branch {n}', 'branch {n}', 'branch {n} order: 2', 'branch {n} order: 0', 'branch "{n} x"', 'branch {n} order: -1', 'branch {n} order: 007', 'checkout {n}', 'checkout {n}', 'switch {n}', 'checkout "{n}"',
    'merge {n}', 'merge {n}', 'merge {n} id: "{i}"', 'merge {n} tag: "t" type: HIGHLIGHT', 'merge {n} id: ""', 'merge "{n}" type: REVERSE tag: "a" tag: "b"', 'merge {n} id: "{i}" id: "{j}"',
    'cherry-pick id: "{i}"', 'cherry-pick id: "{i}" tag: "x"', 'cherry-pick id: "{i}" tag: ""', 'cherry-pick id: "{i}" parent: "{j}"', 'cherry-pick', 'cherry-pick parent: "{j}"', 'cherry-pick id: ""',
    'title Release {n}', 'title', 'accTitle: Title', 'accDescr: Desc', 'accDescr {{\n  multi\n  line\n}}', '%% comment', '', 'commit id: "{i}" %% c', 'branch {n} %% c', '{n}', 'commit;', 'commit tag:',
]
if kind == 'structure':
    out = []
    for _ in range(per):
        head = random.choice(['gitGraph', 'gitGraph', 'gitGraph:', 'gitGraph LR:', 'gitGraph TB:', 'gitGraph BT:', '---\ntitle: T\n---\ngitGraph', '%% c\ngitGraph',
                              '%%{init: {"gitGraph": {"mainBranchName": "trunk", "mainBranchOrder": 2}}}%%\ngitGraph', '---\nconfig:\n  gitGraph:\n    mainBranchName: "{n}"\n---\ngitGraph'.replace('{n}', random.choice(names))])
        body = []
        for _ in range(random.randint(1, 14)):
            n, m = random.choice(names), random.choice(names)
            i, j = random.choice(ids), random.choice(ids)
            body.append(random.choice(['', '  ', '    ']) + random.choice(stmts).format(n=n, m=m, i=i, j=j))
        out.append(head + '\n' + '\n'.join(body) + random.choice(['', '\n', '\n\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
if kind == 'valid':
    # state-aware: mostly valid programs (so the model builder is exercised), a few corrupted statements
    out = []
    bnames = ['dev', 'feat', 'x1', 'a-b', 'a.b', 'a/b', '"é"', '"a b"', 'release', 'hotfix', 'main2']
    for _ in range(per):
        main = random.choice(['main', 'main', 'main', 'trunk', 'master'])
        head = random.choice(['gitGraph', 'gitGraph', 'gitGraph:', 'gitGraph LR:', 'gitGraph TB:', 'gitGraph BT:', 'gitGraph\n  title Rel #amp; t'])
        pre = ''
        if main != 'main':
            pre = random.choice(['%%{init: {"gitGraph": {"mainBranchName": "' + main + '"}}}%%\n', '---\nconfig:\n  gitGraph:\n    mainBranchName: ' + main + '\n---\n'])
        if random.random() < 0.15:
            pre += '%%{init: {"gitGraph": {"mainBranchOrder": ' + str(random.randint(-2, 5)) + '}}}%%\n'
        if random.random() < 0.3 and not pre.startswith('---'):
            opts = ['%s: %s' % (k, random.choice(['true', 'false'])) for k in ('showBranches', 'showCommitLabel', 'rotateCommitLabel', 'parallelCommits') if random.random() < 0.5]
            if random.random() < 0.2: opts.append('diagramPadding: %d' % random.randint(0, 20))
            if random.random() < 0.2: opts.append('titleTopMargin: %d' % random.randint(0, 40))
            if opts:
                pre = '---\nconfig:\n  gitGraph:\n' + ''.join('    %s\n' % o for o in opts) + ('  theme: %s\n' % random.choice(['default', 'forest', 'dark', 'neutral', 'base', 'neo']) if random.random() < 0.3 else '') + '---\n' + pre
        heads = {main: None}    # branch -> uid of its head commit
        info = {}               # uid -> (branch, named id or None, is_merge, parents uids)
        cur = main
        lines = []
        n = 0
        uid = 0
        def newid():
            global n
            n += 1
            return random.choice(['c%d' % n, 'C%d' % n, 'id %d' % n, 'x-%d' % n, '0-9e3779b'] if random.random() < 0.05 else ['c%d' % n, 'C%d' % n, 'v%d.%d' % (n, n)])
        def add(cid, merge, parents):
            global uid
            uid += 1
            info[uid] = (cur, cid, merge, parents)
            heads[cur] = uid
        for _ in range(random.randint(1, 25)):
            r = random.random()
            ind = random.choice(['', '  ', '    ', '\t'])
            if r < 0.35:
                opts = []
                cid = None
                if random.random() < 0.6:
                    cid = newid(); opts.append('id: "%s"' % cid)
                if random.random() < 0.2: opts.append('msg: "m %d"' % n)
                elif random.random() < 0.05: opts.append('"bare %d"' % n)
                for _ in range(random.choice([0, 0, 0, 1, 1, 2])): opts.append('tag: "%s"' % random.choice(['v1', 'v2.0', '', 'rel #amp;', 'a b']))
                if random.random() < 0.25: opts.append('type: ' + random.choice(['NORMAL', 'REVERSE', 'HIGHLIGHT']))
                random.shuffle(opts)
                lines.append(ind + 'commit ' + ' '.join(opts))
                add(cid, False, [heads[cur]] if heads[cur] else [])
            elif r < 0.5:
                nb = random.choice(bnames)
                if nb not in heads:
                    lines.append(ind + 'branch ' + nb + random.choice(['', '', ' order: %d' % random.randint(0, 5)]))
                    heads[nb] = heads[cur]; cur = nb
                else:
                    lines.append(ind + 'checkout ' + nb); cur = nb
            elif r < 0.65:
                cb = random.choice(list(heads))
                lines.append(ind + random.choice(['checkout ', 'switch ']) + random.choice([cb, '"%s"' % cb])); cur = cb
            elif r < 0.8:
                ok = [b for b in heads if b != cur and heads[b] and heads[cur] and info[heads[cur]][0] != b and heads[b] != heads[cur]]
                if not ok and random.random() < 0.9:
                    continue
                ob = random.choice(ok) if ok else random.choice(list(heads))
                valid = ob in ok
                opts = []
                cid = None
                if random.random() < 0.4:
                    cid = newid(); opts.append('id: "%s"' % cid)
                if random.random() < 0.3: opts.append('tag: "mt"')
                if random.random() < 0.3: opts.append('type: ' + random.choice(['NORMAL', 'REVERSE', 'HIGHLIGHT']))
                lines.append(ind + 'merge ' + ob + ' ' + ' '.join(opts))
                if valid:
                    add(cid, True, [heads[cur], heads[ob]])
            elif r < 0.9:
                named = [u for u, v in info.items() if v[1] and v[0] != cur and heads[cur]]
                if not named:
                    continue
                u = random.choice(named)
                br, cid, merge, parents = info[u]
                opts = ['id: "%s"' % cid]
                if merge:
                    ps = [info[q][1] for q in parents if info[q][1]]
                    if ps: opts.append('parent: "%s"' % random.choice(ps))
                elif random.random() < 0.05:
                    opts.append('parent: "%s"' % random.choice(['', 'zz']))
                if random.random() < 0.3: opts.append('tag: "%s"' % random.choice(['cp', '']))
                lines.append(ind + 'cherry-pick ' + ' '.join(opts))
                add(None, False, [heads[cur], u])
            elif r < 0.95:
                lines.append(ind + random.choice(['title T %d' % n, 'accTitle: at', 'accDescr: ad', 'accDescr {\n  a  b\n\n  c \n}', '%% note']))
            else:
                lines.append(ind + random.choice(stmts).format(n=random.choice(names), m='x', i=random.choice(ids), j=random.choice(ids)))
        out.append(pre + head + '\n' + '\n'.join(lines) + random.choice(['', '\n']))
    json.dump(out, sys.stdout)
    sys.exit(0)
corpus = json.load(open('tests/corpus/gitgraph.json'))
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
