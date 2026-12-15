#!/usr/bin/env python3
"""Compares diagrid's treemap drawing with Mermaid 13's on the corpus: the boxes (exactly) and the
labels and values drawn (text and font size). `scripts/treemap_geometry.mjs` makes the Mermaid side.
   usage: treemap_geometry.py mermaid_geometry.json   (after `cargo build --release --example treemap_render`)"""
import json, re, subprocess, sys, tempfile, os, html
mm = json.load(open(sys.argv[1]))
corpus = {c['id']: c for c in json.load(open('tests/corpus/treemap.json'))}
exe = 'target/release/examples/treemap_render'
def attr(s, k):
    m = re.search(r'\b%s="([^"]*)"' % k, s)
    return m.group(1) if m else None
bad = 0; n = 0; rect_diff = 0; text_diff = 0
for id, m in mm.items():
    if 'error' in m: continue
    n += 1
    with tempfile.TemporaryDirectory() as d:
        open(d + '/a.mmd', 'w').write(corpus[id]['source'])
        r = subprocess.run([exe, d + '/a.mmd', d + '/a.svg'], capture_output=True, text=True)
        if r.returncode != 0:
            print(id, 'ours failed', r.stderr.strip()[:100]); bad += 1; continue
        svg = open(d + '/a.svg').read()
    rects = []
    for q in re.finditer(r'<rect ([^>]*)/>', svg):
        cls = attr(q.group(1), 'class')
        if cls and (cls.startswith('treemapSection ') or cls == 'treemapLeaf'):
            rects.append(['S' if cls.startswith('treemapSection') else 'L'] + [float(attr(q.group(1), k)) for k in ('x', 'y', 'width', 'height')])
    texts = []
    for q in re.finditer(r'<text ([^>]*)>(.*?)</text>', svg):
        cls = attr(q.group(1), 'class')
        body = re.sub(r'<[^>]+>', ' ', q.group(2)).strip()
        texts.append((cls, html.unescape(body), float(attr(q.group(1), 'font-size'))))
    want_r = [[a, *b] if False else [a, *b] for a, *b in m['rects']]
    if rects != [list(map(lambda v: v, r)) for r in want_r]:
        rect_diff += 1
        if rect_diff <= 8: print('RECTS', id, '\n  ours', rects[:4], '\n  mm  ', want_r[:4], len(rects), len(want_r))
    want_t = [(c, re.sub(r'\s+', ' ', html.unescape(t)), s) for c, t, s, x, y in m['texts']]
    ours_t = [(c, re.sub(r'\s+', ' ', t), s) for c, t, s in texts]
    if sorted(ours_t) != sorted(want_t):
        text_diff += 1
        if text_diff <= 8: print('TEXTS', id, '\n  ours', sorted(set(ours_t) - set(want_t))[:4], '\n  mm  ', sorted(set(want_t) - set(ours_t))[:4])
print(f'{n} cases: {rect_diff} differ in boxes, {text_diff} in texts, {bad} failed')
