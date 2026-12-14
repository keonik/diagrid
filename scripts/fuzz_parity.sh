#!/bin/sh
# Differential fuzzing: mutate the corpus, ask Mermaid's parser what it makes of each mutant,
# and compare with diagrid's. Needs Mermaid 13 (see scripts/mermaid_oracle.mjs).
#   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
#     scripts/fuzz_parity.sh [seed=1] [per_case=8]
# Mermaid also validates the YAML of a front matter block; diagrid reads only its `title`, so
# cases Mermaid rejects as "Invalid YAML" are listed apart and do not fail the run.
set -e
seed=${1:-1}; per=${2:-8}
tmp=$(mktemp -d)
python3 scripts/fuzz_sources.py "$per" "$seed" > "$tmp/sources.json"
SOURCES_JSON="$tmp/sources.json" MERMAID_PKG=${MERMAID_PKG:-mermaid13} node scripts/mermaid_oracle.mjs "$tmp/oracle.json"
DIAGRID_SHOW=100000 DIAGRID_CORPUS="$tmp/oracle.json" cargo test --release --test conformance 2>&1 | grep -E '^fuzz/|^   (ours|mermaid)' > "$tmp/fails.txt" || true
yaml=$(grep -c 'Invalid YAML' "$tmp/fails.txt" || true)
other=$(grep '^fuzz/' "$tmp/fails.txt" | grep -vc 'Invalid YAML' || true)
echo "seed $seed: $yaml differ only in YAML validation, $other other differences"
if [ "$other" != 0 ]; then grep -A2 '^fuzz/' "$tmp/fails.txt" | grep -v 'Invalid YAML' | head -40; echo "(details in $tmp/fails.txt)"; exit 1; fi
