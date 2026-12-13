#!/usr/bin/env python3
"""Cold-process benchmark: mmdc (Chromium) vs Mermaid v13 + resvg (Node) vs diagrid, same schemas, same machine.
Each run is a fresh process. Wall time is the median of N runs. Peak memory: /usr/bin/time -l for the single-process
tools; for mmdc the sum of RSS over the whole process tree, sampled every 20 ms (a lower bound: short-lived children can be missed)."""
import subprocess, time, json, os, sys, statistics, re, tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOME = ROOT
SCH = f'{ROOT}/schemas'; BENCH = os.environ.get('V13_BENCH', f'{ROOT}/../erd-render-bench'); ERD = f'{ROOT}/target/release/diagrid'
OUT = tempfile.mkdtemp(prefix='erdbench-')
NAMES = sys.argv[1].split(',') if len(sys.argv) > 1 else ['hoppscotch', 'dub', 'rallly', 'documenso', 'papermark', 'calcom', 'formbricks', 'triggerdev']
REPS = {'erd': 7, 'erdfast': 7, 'v13': 5, 'mmdc': 3}
TOOLS = os.environ.get('TOOLS', 'erd,v13,mmdc').split(',')
RES = os.environ.get('RES', 'results.json')
PP = os.environ['PP_JSON']

def cmd(tool, name, kind):
    src, out = f'{SCH}/{name}.mmd', f'{OUT}/{tool}-{name}.{kind}'
    if tool == 'erd': return [ERD, src, '-o', out], None
    if tool == 'erdfast': return [ERD, src, '-o', out, '--fast'], None
    if tool == 'v13': return ['node', 'v13-cold.mjs', src, out], BENCH
    return [f'{BENCH}/node_modules/.bin/mmdc', '-i', src, '-o', out, '-p', PP, '-c', f'{BENCH}/mmdc-config.json', '-q'] + (['-s', '2'] if kind == 'png' else []), BENCH

def tree_rss(root):
    ps = subprocess.run(['ps', '-A', '-o', 'pid=,ppid=,rss='], capture_output=True, text=True).stdout.split('\n')
    rows = [tuple(map(int, l.split())) for l in ps if l.strip()]
    kids = {root}; grew = True
    while grew:
        grew = False
        for pid, ppid, _ in rows:
            if ppid in kids and pid not in kids: kids.add(pid); grew = True
    return sum(r for pid, _, r in rows if pid in kids) / 1024  # MB

def run(tool, name, kind):
    c, cwd = cmd(tool, name, kind)
    if tool == 'mmdc':
        t = time.perf_counter(); p = subprocess.Popen(c, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); peak = 0
        while p.poll() is None:
            peak = max(peak, tree_rss(p.pid)); time.sleep(0.02)
        return time.perf_counter() - t, peak, p.returncode
    t = time.perf_counter()
    r = subprocess.run(['/usr/bin/time', '-l'] + c, cwd=cwd, capture_output=True, text=True)
    el = time.perf_counter() - t
    m = re.search(r'(\d+)\s+maximum resident set size', r.stderr)
    return el, int(m.group(1)) / 1048576 if m else 0, r.returncode

res = {}
for name in NAMES:
    for kind in ('svg', 'png'):
        for tool in TOOLS:
            runs = []
            for _ in range(REPS[tool]):
                el, mb, rc = run(tool, name, kind)
                if rc != 0: runs = None; break
                runs.append((el, mb))
            key = f'{name}/{kind}/{tool}'
            if runs is None: res[key] = None; print(key, 'FAILED', flush=True); continue
            res[key] = {'ms': round(statistics.median(r[0] for r in runs) * 1000, 1), 'min_ms': round(min(r[0] for r in runs) * 1000, 1), 'mb': round(max(r[1] for r in runs)), 'bytes': os.path.getsize(f'{OUT}/{tool}-{name}.{kind}')}
            print(key, res[key], flush=True)
json.dump(res, open(f'{ROOT}/bench/{RES}', 'w'), indent=1)
