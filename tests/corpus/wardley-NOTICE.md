# Third-party material in the Wardley corpus

`wardley.json` holds test diagrams from Mermaid (https://github.com/mermaid-js/mermaid): the cases
of `packages/conformance/corpus/wardley-cases.json`, `wardley-v12-specs.json` and the recovery set
`wardley-recovery.json`, its end-to-end fixtures (`e2e/diagrams/wardley`), development diagrams
and the examples in its documentation that Mermaid detects as Wardley maps, each next to what
Mermaid 13's own parser makes of it: the model and the codes of its warnings, or the code and
line of every error it reports. `src/wardley/` is a port of `packages/diagram-wardley` (with the
shared `packages/shared/src/parser` and `packages/core` pieces) and
`scripts/mermaid_oracle_wardley.mjs` runs Mermaid to produce the expected side. Mermaid is
distributed under the MIT licence reproduced in `NOTICE.md`.
