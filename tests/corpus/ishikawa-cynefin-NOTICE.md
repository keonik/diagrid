# Third-party material in the ishikawa and cynefin corpora

`ishikawa.json` and `cynefin.json` hold test diagrams from Mermaid (https://github.com/mermaid-js/mermaid):
the cases of `packages/conformance/corpus/ishikawa-cases.json`, `ishikawa-v12-specs.json`,
`cynefin-cases.json` and `cynefin-v12-specs.json`, its end-to-end fixtures (`e2e/diagrams/ishikawa`,
`e2e/diagrams/cynefin`), the grammars' sample files, development diagrams and the examples in its
documentation that Mermaid detects as such diagrams, each next to what Mermaid 13's own parser makes
of it: rejected, or the model. `src/ishikawa/` and `src/cynefin/` are ports of
`packages/diagram-ishikawa` and `packages/diagram-cynefin` (with the shared `packages/shared/src/parser`,
`packages/core/src/preprocess` and `packages/core/src/parser-kit` pieces), and
`scripts/mermaid_oracle_ishikawa.mjs` and `scripts/mermaid_oracle_cynefin.mjs` run Mermaid to produce
the expected side. Mermaid is distributed under the MIT licence reproduced in `NOTICE.md`.
