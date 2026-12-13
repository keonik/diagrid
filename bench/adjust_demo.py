#!/usr/bin/env python3
"""A stand-in 'AI': it only reads the --check report and edits x/y in the layout JSON."""
import json, subprocess, sys
MMD, LAYOUT = sys.argv[1], sys.argv[2]
def run(layout_path, out='out/rt/demo.svg'):
    r = subprocess.run(['./target/release/diagrid', MMD, '-o', out, '--layout', layout_path, '--check'], capture_output=True, text=True)
    t = r.stdout; return json.loads(t[t.index('{'):t.rindex('}') + 1]), r.stderr
d = json.load(open(LAYOUT)); by = {e['id']: e for e in d['entities']}
# 1. vandalise: drag three tables onto the biggest one
hub = max(d['entities'], key=lambda e: e['w'] * e['h'])
victims = [e for e in d['entities'] if e['id'] != hub['id']][:3]
for v in victims: v['x'], v['y'] = hub['x'] + 30, hub['y'] + 30 + 40 * victims.index(v)
json.dump(d, open('out/rt/broken.json', 'w'))
rep, _ = run('out/rt/broken.json')
print(f"broken : overlaps={len(rep['overlaps'])} through={len(rep['through_tables'])} crossings={rep['crossings']}")
# 2. repair loop: for each reported overlap push the lighter box clear of the other
for it in range(60):
    if not rep['overlaps']: break
    o = rep['overlaps'][0]; a, b = by[o['a']], by[o['b']]
    mover = a if a['w'] * a['h'] < b['w'] * b['h'] else b; fixed = b if mover is a else a
    mover['x'] = fixed['x'] + fixed['w'] + 40            # to the right of the bigger table
    json.dump(d, open('out/rt/fixing.json', 'w')); rep, _ = run('out/rt/fixing.json')
print(f"repaired in {it} edits: overlaps={len(rep['overlaps'])} through={len(rep['through_tables'])} crossings={rep['crossings']}")
json.dump(d, open('out/rt/fixed.json', 'w'))
