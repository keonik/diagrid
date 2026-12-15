# Third-party material in the test corpora

`er.json` and `flowchart.json` hold test diagrams from Mermaid (https://github.com/mermaid-js/mermaid):
its conformance corpus (`packages/conformance/corpus`), its end-to-end fixtures (`e2e/diagrams`),
its development diagrams (`dev-diagrams`), the examples in its documentation (`docs`) and its
error corpus, each next to the model that Mermaid 13's own parser builds for it. `src/er.rs` and
`src/flowchart/` are ports of Mermaid's parsers (`packages/diagram-er`, `packages/diagram-flowchart`,
`packages/shared/src/parser`, `packages/core/src/preprocess` and `packages/core/src/parser-kit`),
and `scripts/mermaid_oracle*.mjs` run Mermaid to produce the expected side. Mermaid is distributed
under the following licence.

The MIT License (MIT)

Copyright (c) 2014 - 2022 Knut Sveidqvist

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

`class.json` holds the same kind of material for class diagrams: Mermaid's conformance corpus
(`class-cases.json`, `class-v12-specs.json`), its end-to-end fixtures (`e2e/diagrams`), its
development diagrams and the examples in its documentation, each next to the model that Mermaid
13's own parser builds for it. `src/class/` is a port of Mermaid's class diagram parser
(`packages/diagram-class`, with the shared `packages/shared/src/parser` and
`packages/core/src/preprocess` pieces) and `scripts/mermaid_oracle_class.mjs` runs Mermaid to
produce the expected side. The licence above applies.

`state.json` holds the same kind of material for state diagrams: the cases of `packages/conformance/corpus/state-cases.json` and `state-v12-specs.json`, the e2e fixtures and development diagrams that Mermaid detects as state diagrams, the examples in its documentation and its state error corpus, each next to the model that Mermaid 13's parser builds for it (`scripts/mermaid_oracle_state.mjs`). `src/state/` is a port of `packages/diagram-state` (with the shared `packages/shared/src/parser`, `packages/core/src/preprocess` and `packages/core/src/parser-kit`), under the same licence as above.

`sankey.json`, `packet.json` and `block.json` hold the same kind of material for sankey, packet and block diagrams: the cases of `packages/conformance/corpus/{sankey,packet,block}-cases.json` and `-v12-specs.json`, the e2e fixtures and development diagrams that Mermaid detects as such, the examples in its documentation and its error corpus, each next to the model that Mermaid 13's parser builds for it (`scripts/mermaid_oracle_{sankey,packet,block}.mjs`). `sankey-layout.json` holds where Mermaid's own drawing puts every node and link of the accepted sankey cases (`scripts/mermaid_layout_sankey.mjs`). `src/sankey/`, `src/packet/` and `src/block/` are ports of `packages/diagram-sankey` (its parser, and its d3-sankey layout, d3-sankey being Copyright 2015 Mike Bostock under the BSD 3-Clause licence), `packages/diagram-packet` and `packages/diagram-block`, with the shared `packages/shared/src/parser`, `packages/core/src/preprocess` and `packages/core/src/parser-kit` pieces, under the same licence as above.
