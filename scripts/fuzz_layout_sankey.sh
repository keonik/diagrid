#!/bin/sh
# Random sankey diagrams laid out by Mermaid 13 and by diagrid, compared node by node and link by
# link (the layout is a port of d3-sankey). Needs Mermaid 13 (see scripts/mermaid_oracle_sankey.mjs).
#   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> scripts/fuzz_layout_sankey.sh [seed=1] [count=600]
set -e
seed=${1:-1}; count=${2:-600}
tmp=$(mktemp -d)
python3 scripts/fuzz_layout_sankey.py "$count" "$seed" > "$tmp/sources.json"
SOURCES_JSON="$tmp/sources.json" node scripts/mermaid_layout_sankey.mjs "$tmp/layout.json"
DIAGRID_LAYOUT="$tmp/layout.json" cargo test --release --test layout_sankey 2>&1 | grep -E "compared|test result|differ" 
