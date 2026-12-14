#!/bin/sh
# Differential fuzzing for the state diagram front end: mutate the corpus, ask Mermaid's parser
# what it makes of each mutant, and compare with diagrid's. Needs Mermaid 13 (see
# scripts/mermaid_oracle_state.mjs).
#   MERMAID_NODE_DIR=<dir with node_modules/mermaid13> MERMAID_REPO=<mermaid checkout> \
#     scripts/fuzz_parity_state.sh [seed=1] [per_case=8] [max_edits=3]
# FUZZ_KIND=structure checks random statements built from the grammar (composites, regions,
# notes, classes, clicks, ...) instead of mutated corpus sources; per_case is then the count.
set -e
seed=${1:-1}; per=${2:-8}; edits=${3:-3}
tmp=$(mktemp -d)
if [ "$FUZZ_KIND" = structure ]; then python3 scripts/fuzz_sources_state.py structure "$per" "$seed" > "$tmp/sources.json"; else python3 scripts/fuzz_sources_state.py "$per" "$seed" "$edits" > "$tmp/sources.json"; fi
SOURCES_JSON="$tmp/sources.json" MERMAID_PKG=${MERMAID_PKG:-mermaid13} node scripts/mermaid_oracle_state.mjs "$tmp/oracle.json"
DIAGRID_SHOW=100000 DIAGRID_CORPUS="$tmp/oracle.json" cargo test --release --test conformance_state > "$tmp/test.txt" 2>&1 || true
grep -E '^fuzz/|^   (ours|mermaid)' "$tmp/test.txt" > "$tmp/fails.txt" || true
# a panic in the parser would stop the run without listing cases
if grep -q "panicked at src/" "$tmp/test.txt"; then grep "panicked at src/" "$tmp/test.txt" | head -5; echo "(details in $tmp/test.txt)"; exit 1; fi
if ! grep -q "^test result" "$tmp/test.txt"; then tail -20 "$tmp/test.txt"; exit 1; fi
n=$(grep -c '^fuzz/' "$tmp/fails.txt" || true)
echo "seed $seed: $n differences"
if [ "$n" != 0 ]; then grep -A2 '^fuzz/' "$tmp/fails.txt" | head -60; echo "(details in $tmp/fails.txt)"; exit 1; fi
