#!/usr/bin/env python3
"""Fetch public Prisma schemas, sanitise them for the generator, and emit .mmd via the generator branch."""
import subprocess, re, os, sys, json, urllib.request
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'schemas')
GEN = os.environ.get('PRISMA_ERD_GENERATOR', '')  # a checkout of prisma-erd-generator (feat/mermaid-v13-renderer) used to turn .prisma into .mmd
SPECS = {  # name: (repo, directory-or-file prefix)
    'documenso': ('documenso/documenso', 'packages/prisma/schema.prisma'),
    'formbricks': ('formbricks/formbricks', 'packages/database/schema/'),
    'hoppscotch': ('hoppscotch/hoppscotch', 'packages/hoppscotch-backend/prisma/schema.prisma'),
    'rallly': ('lukevella/rallly', 'packages/database/prisma/'),
    'triggerdev': ('triggerdotdev/trigger.dev', 'internal-packages/database/prisma/schema.prisma'),
    'dub': ('dubinc/dub', 'apps/web/prisma/schema/'),
    'papermark': ('mfts/papermark', 'prisma/schema/'),
}
def tree(repo):
    out = subprocess.run(['gh', 'api', f'repos/{repo}/git/trees/HEAD?recursive=1', '--jq', '.tree[].path'], capture_output=True, text=True).stdout
    return out.split('\n')
def raw(repo, path):
    return urllib.request.urlopen(f'https://raw.githubusercontent.com/{repo}/HEAD/{path}').read().decode()
def sanitise(text):
    # drop generator + datasource blocks (balanced braces, no nested braces in these)
    text = re.sub(r'^\s*(generator|datasource)\s+\w+\s*\{.*?^\}', '', text, flags=re.S | re.M)
    text = re.sub(r'^\s*@@schema\(.*?\)\s*$', '', text, flags=re.M)
    text = re.sub(r'\s+@@schema\("[^"]*"\)', '', text)
    return text
for name, (repo, prefix) in SPECS.items():
    if len(sys.argv) > 1 and name not in sys.argv[1:]: continue
    paths = [p for p in tree(repo) if p.startswith(prefix) and p.endswith('.prisma') and 'migrations' not in p and 'test' not in p.lower()]
    if not paths: print(name, 'NO FILES'); continue
    src = '\n'.join(raw(repo, p) for p in paths)
    provider = (re.search(r'datasource\s+\w+\s*\{[^}]*?provider\s*=\s*"(\w+)"', src, re.S) or [None, 'postgresql'])[1]
    rel = re.search(r'datasource\s+\w+\s*\{[^}]*?(relationMode\s*=\s*"\w+")', src, re.S)
    body = sanitise(src)
    head = f'''datasource db {{
  provider = "{provider}"
  {rel.group(1) if rel else ''}
}}
generator diagrid {{
  provider = "node ./dist/index.cjs"
  output   = "{OUT}/{name}.mmd"
  previewFeatures = {json.dumps(["views","multiSchema","postgresqlExtensions"] if provider == "postgresql" else ["views"])}
}}
'''
    open(f'{OUT}/{name}.prisma', 'w').write(head + body)
    n_models = len(re.findall(r'^\s*(?:model|view)\s+\w+', body, re.M)); n_enums = len(re.findall(r'^\s*enum\s+\w+', body, re.M))
    r = subprocess.run(['npx', 'prisma', 'generate', '--schema', f'{OUT}/{name}.prisma'], cwd=GEN, capture_output=True, text=True)
    ok = os.path.exists(f'{OUT}/{name}.mmd') and 'Generated' in (r.stdout + r.stderr)
    print(f'{name:12s} {provider:11s} files={len(paths):2d} models={n_models:3d} enums={n_enums:3d}', 'OK' if ok else 'FAILED')
    if not ok: print(re.sub(r'\x1b\[[0-9;]*m', '', (r.stdout + r.stderr))[-700:])
