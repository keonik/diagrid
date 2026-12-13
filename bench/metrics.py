#!/usr/bin/env python3
"""Layout quality metrics, computed identically for our JSON geometry and for a Mermaid v13 SVG."""
import json, re, sys, math, itertools

def from_json(path):
    """the erd-layout format written by `diagrid --json` (also embedded in its SVGs)"""
    d = json.load(open(path))
    boxes = [(e['id'], e['x'], e['y'], e['w'], e['h']) for e in d['entities']]
    edges = [(r['from'], r['to'], [tuple(p) for p in r['route']]) for r in d['relations']]
    return boxes, edges

def from_v13(path):
    s = open(path).read()
    boxes = []
    for m in re.finditer(r'<g class="node default" data-id="([^"]*)"[^>]*transform="translate\(([-\d.]+),([-\d.]+)\)"><rect class="outer-path" x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)"', s):
        n, tx, ty, x, y, w, h = m.groups()
        boxes.append((n, float(tx) + float(x), float(ty) + float(y), float(w), float(h)))
    edges = []
    for m in re.finditer(r'<g class="edge relationshipLine[^"]*" data-id="[^"]*" data-ast="e:([^"]*)"><path d="([^"]*)"', s):
        ast, d = m.groups()
        a, b = ast.replace('&gt;', '>').split('>')
        pts = []
        for cmd, args in re.findall(r'([MLQ])([-\d.,\s]+)', d):
            nums = [float(v) for v in re.findall(r'-?[\d.]+', args)]
            if cmd == 'Q': nums = nums[2:]  # end point only
            pts.append((nums[0], nums[1]))
        edges.append((a, b, pts))
    return boxes, edges

def seg_cross(p, q, r, s):
    d = (q[0]-p[0])*(s[1]-r[1]) - (q[1]-p[1])*(s[0]-r[0])
    if abs(d) < 1e-9: return False
    t = ((r[0]-p[0])*(s[1]-r[1]) - (r[1]-p[1])*(s[0]-r[0])) / d
    u = ((r[0]-p[0])*(q[1]-p[1]) - (r[1]-p[1])*(q[0]-p[0])) / d
    return 0.001 < t < 0.999 and 0.001 < u < 0.999

def seg_hits_box(p, q, b, shrink=2.0):
    x0, y0, x1, y1 = b[1]+shrink, b[2]+shrink, b[1]+b[3]-shrink, b[2]+b[4]-shrink
    if x1 <= x0 or y1 <= y0: return False
    # Liang-Barsky
    t0, t1 = 0.0, 1.0
    dx, dy = q[0]-p[0], q[1]-p[1]
    for pp, qq in ((-dx, p[0]-x0), (dx, x1-p[0]), (-dy, p[1]-y0), (dy, y1-p[1])):
        if abs(pp) < 1e-12:
            if qq < 0: return False
        else:
            t = qq / pp
            if pp < 0: t0 = max(t0, t)
            else: t1 = min(t1, t)
            if t0 > t1: return False
    return True

def metrics(boxes, edges):
    X0 = min(b[1] for b in boxes); Y0 = min(b[2] for b in boxes)
    X1 = max(b[1]+b[3] for b in boxes); Y1 = max(b[2]+b[4] for b in boxes)
    for _, _, pts in edges:
        for x, y in pts: X0, Y0, X1, Y1 = min(X0, x), min(Y0, y), max(X1, x), max(Y1, y)
    W, H = X1-X0, Y1-Y0
    box_area = sum(b[3]*b[4] for b in boxes)
    segs = []  # (edge index, p, q)
    length = 0.0
    for i, (_, _, pts) in enumerate(edges):
        for p, q in zip(pts, pts[1:]):
            segs.append((i, p, q)); length += math.dist(p, q)
    cross = 0
    for (i, p, q), (j, r, s) in itertools.combinations(segs, 2):
        if i != j and seg_cross(p, q, r, s): cross += 1
    # edges passing through a box that is not one of their endpoints
    byname = {b[0]: b for b in boxes}
    through = 0
    for a, b, pts in edges:
        for bx in boxes:
            if bx[0] in (a, b): continue
            if any(seg_hits_box(p, q, bx) for p, q in zip(pts, pts[1:])): through += 1
    # collinear overlap between different edges (shared trunks), axis-aligned segments only
    trunk = 0.0
    hs = [(i, p[1], min(p[0], q[0]), max(p[0], q[0])) for i, p, q in segs if abs(p[1]-q[1]) < 0.5]
    vs = [(i, p[0], min(p[1], q[1]), max(p[1], q[1])) for i, p, q in segs if abs(p[0]-q[0]) < 0.5]
    for grp in (hs, vs):
        for (i, c, a0, a1), (j, d, b0, b1) in itertools.combinations(grp, 2):
            if i != j and abs(c-d) < 1.0:
                trunk += max(0.0, min(a1, b1) - max(a0, b0))
    unit = math.sqrt(box_area)
    return {
        'boxes': len(boxes), 'edges': len(edges),
        'canvas_w': round(W), 'canvas_h': round(H), 'aspect_w_over_h': round(W/H, 2),
        'box_density_pct': round(100*box_area/(W*H), 2),
        'edge_len_per_sqrt_box_area': round(length/unit, 2),
        'mean_edge_len_in_mean_box_w': round(length/len(edges)/ (sum(b[3] for b in boxes)/len(boxes)), 2),
        'crossings': cross,
        'edges_through_other_boxes': through,
        'shared_trunk_len_per_sqrt_box_area': round(trunk/unit, 2),
    }

if __name__ == '__main__':
    out = {}
    for arg in sys.argv[1:]:
        kind, path = arg.split('=', 1)
        out[kind] = metrics(*(from_json(path) if kind.startswith('rs') else from_v13(path)))
    keys = list(next(iter(out.values())).keys())
    print(f"{'metric':38s}" + ''.join(f'{k:>16s}' for k in out))
    for k in keys: print(f'{k:38s}' + ''.join(f'{out[n][k]:>16}' for n in out))
