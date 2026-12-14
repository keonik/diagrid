# diagrid

A small, fast diagram engine in a single 3 MB binary, for Mermaid flowcharts, class, state and entity-relationship diagrams. No Node, no Puppeteer, no Chromium. Today it draws entity-relationship diagrams from a Prisma schema or Mermaid `erDiagram` text, and any boxes-and-arrows graph from JSON; the layout and routing core is not tied to ER diagrams.

![shop schema, default theme](docs/images/shop-default.png)

```sh
diagrid schema.mmd -o ERD.svg          # also .png, .excalidraw, .drawio and .tldr
```

It exists because the usual path to a rendered Mermaid diagram is a headless browser: about 450 MB of packages plus about 600 MB of Chromium, 0.7 to 2.3 s per diagram and 650 MB to 1 GB of memory. This does the same job in 4 to 135 ms and 3 to 5 MB for SVG.

## Install

Prebuilt binaries for Linux, macOS and Windows are attached to each [release](https://github.com/keonik/diagrid/releases). Or build from source:

```sh
cargo install --git https://github.com/keonik/diagrid
```

## Use

```sh
diagrid <in.mmd | in.json | -> -o <out.svg | out.png | out.excalidraw | out.drawio | out.tldr> [options]
```

| option | |
|---|---|
| `--theme default\|forest\|dark\|neutral` | colours, named after Mermaid 13's themes (default `forest`) |
| `--fast` | one layout start and a short polish: about 3x quicker on big schemas, somewhat more crossings |
| `--scale N` | PNG zoom, default 2 (capped near 50 megapixels) |
| `--layout FILE` | pin table positions from a layout JSON, a previous SVG or an `.excalidraw` file |
| `--json FILE` | also write the layout as JSON |
| `--check` | print a JSON report: overlaps, edges through tables, crossings, density |

### As a Prisma generator

`diagrid` with no arguments speaks the Prisma generator protocol, so it reads your datamodel directly with no `.mmd` step:

```prisma
generator diagrid {
  provider = "/path/to/diagrid"
  output   = "../docs/ERD.svg"   // .svg, .png, .excalidraw, .drawio or .tldr
  theme    = "dark"
}
```

Config names follow [prisma-erd-generator](https://github.com/keonik/prisma-erd-generator): `tableOnly`, `ignoreEnums`, `ignoreViews`, `ignorePattern`, `includeRelationFromFields`, `sortFields`, `usePrismaNames`, `showIndexes`, `disabled`, plus `theme`, `layout`, `layoutOut`, `fast` and `scale`.

### Layout as data

Every SVG carries its own layout: `data-*` attributes on each table and relation, and a JSON block in `<metadata id="erd-layout">`. Edit the x/y of a table and feed it back with `--layout`; only positions are read, so a person, a script or a model can adjust a diagram and the routes are recomputed. `--check` tells you whether an edit made things worse. The same works through Excalidraw: write `ERD.excalidraw`, drag tables around, then `--layout ERD.excalidraw`.

**Opening it in other tools.** Pick the format by the extension of `-o`:

| format | opens in | notes |
|---|---|---|
| `.svg` | browsers, Figma, Inkscape, Illustrator, Canva, Miro and most others | text stays text; carries its own layout |
| `.png` | anywhere | 2x by default (`--scale`) |
| `.excalidraw` | [Excalidraw](https://excalidraw.com) | tables are groups and relations are arrows bound to them, so dragging a table drags its lines; round-trips with `--layout` |
| `.drawio` | [draw.io / diagrams.net](https://app.diagrams.net), Confluence, VS Code, and tools that import its files | each table is one container with a cell per row and column; relations use draw.io's own ER arrow heads. Export only, no `--layout` round trip yet |
| `.tldr` | [tldraw](https://tldraw.com) | each table is a group; relations are arrows following the routed path, bound to their tables at both ends. Colours are the nearest of tldraw's 13 and the heads are tldraw's (`bar`, `dot`, `inverted`), not crow's feet; the exact cardinality is in each arrow's `meta`. Export only. Written for tldraw 5.7's schema, which older versions migrate |

The `.drawio` output was checked by rendering it with draw.io's own viewer, and every file in the test corpus is checked for unique ids and resolved references. It has not been opened in the draw.io desktop app, Confluence or Lucidchart. The `.tldr` output is checked with tldraw's own schema (`scripts/validate_tldraw.mjs`, which needs `npm i tldraw`) and was rendered in tldraw itself.

### Not just tables

`diagrid graph.json -o graph.svg` draws any boxes-and-arrows graph. See [docs/NOTES.md](docs/NOTES.md#generic-box-and-edge-input) for the format.

## How it compares

Cold process, one run per invocation, macOS arm64 (16 cores), SVG, median. Schemas are real open-source Prisma schemas; peak memory in brackets.

| schema | entities | mmdc (Chromium) | Mermaid 13 + resvg (Node) | diagrid |
|---|---|---|---|---|
| hoppscotch | 27 | 684 ms (657 MB) | 93 ms (81 MB) | 8 ms (3 MB) |
| rallly | 62 | 987 ms | 99 ms | 16 ms |
| cal.com | 148 | 1923 ms (997 MB) | 127 ms (123 MB) | 98 ms (4 MB) |
| trigger.dev | 164 | 2266 ms (1069 MB) | 145 ms (123 MB) | 135 ms (5 MB) |

With `--fast`, cal.com is 62 ms and trigger.dev 85 ms. Layout restarts run on separate threads, so the default mode is slower on machines with few cores. PNG is dominated by rasterising: 200 to 750 ms here, against 570 to 1400 ms for Mermaid 13 and 700 to 1970 ms for `mmdc`.

The layout is usually less tangled as well. On 8 real schemas it has fewer edge crossings than Mermaid 13's layout (10 to 88 percent fewer), with no edge passing through an unrelated table. Full tables, methodology and the things that did not work are in [docs/NOTES.md](docs/NOTES.md); the raw numbers are in `bench/`. These are numbers from one machine and one family of schemas (web-app SaaS), so treat them as a signal.

## Flowcharts

```sh
diagrid flow.mmd -o flow.svg          # `flowchart` / `graph`; also .png, .excalidraw, .drawio, .tldr
```

The type is read from the header, so the same command draws `erDiagram` and `flowchart`/`graph` text. Flowcharts use a layered (Sugiyama-style) layout written for speed: ranking, crossing minimisation, Brandes–Köpf coordinates, and subgraphs as contiguous blocks, in `LR`, `RL`, `TB` and `BT`. The parser is a port of Mermaid's own flowchart grammar and builds the same model as Mermaid 13 on all 1,209 cases of its test corpus (`tests/conformance_flowchart.rs`). Drawn: every classic shape and most of the `@{ shape: ... }` names, solid, thick, dotted and invisible links, arrow, circle and cross heads at either end, link labels, subgraphs (nested, with titles, and links to them), and `style`, `classDef`, `class`, `:::` and `linkStyle` for fill, stroke, stroke-width, color and dash. Not yet drawn: icons, images and click handlers, shapes with no drawing here (they fall back to a rectangle), `direction` inside a subgraph, and `config` in front matter. Excalidraw, draw.io and tldraw files hold the flowchart as the tool's own shapes with arrows bound to them; they are export only, with no `--layout` round trip.

Cold process, SVG, one run per invocation (`python3 bench/flow_bench.py`, macOS arm64, 16 cores), against Mermaid 13 in Node:

| nodes | diagrid | Mermaid 13 |
|---|---|---|
| 50 | 2 ms | 85 ms |
| 200 | 3 ms | 95 ms |
| 1,000 | 8 to 12 ms | 139 to 175 ms |

Most of Mermaid's time at small sizes is Node and library startup; in process, Mermaid 13 takes about 53 ms for the 1,000-node random graph where diagrid's parse, layout and drawing together take about 12 ms. On the same kind of graph with 5,000 nodes diagrid takes about 40 ms in all (25 ms of it layout) and with 20,000 about 280 ms; the cost there is the dummy nodes that long edges need. Layout quality is within a few percent of Mermaid's on plain graphs and weaker with many cross-linked subgraphs; see `docs/NOTES.md`.

## Class and state diagrams

```sh
diagrid classes.mmd -o classes.svg    # classDiagram; also .png
diagrid states.mmd -o states.svg      # stateDiagram / stateDiagram-v2; also .png
```

Both parsers are ports of Mermaid 13's own and build the same model on every case of its corpus (830 class, 445 state; `tests/conformance_class.rs`, `tests/conformance_state.rs`), with differential fuzzing against Mermaid finding no differences. Both use the layered layout.

- **Class:** boxes with annotation, generics, attribute and method compartments, visibility, static and abstract members; every relation with Mermaid's markers (inheritance, composition, aggregation, association, dependency, realization, links, lollipop), labels and cardinalities; notes; nested namespaces; `direction`; `classDef`, `style`, `cssClass`, `:::`.
- **State:** states with descriptions, `[*]` start and end, nested composite states with title bars, concurrent regions, fork/join, choice, notes, labelled transitions (into and out of composites too), styles.
- **Not yet:** Excalidraw, draw.io and tldraw export (SVG and PNG only); `direction` inside a composite state (it follows the diagram's); links, callbacks and tooltips are not drawn for classes.

Cold process, SVG, generated diagrams, against Mermaid 13 in Node (`bench/class_bench.py`, `bench/state_bench.py`):

| size | class: diagrid / Mermaid | state: diagrid / Mermaid |
|---|---|---|
| 20 | 3 / 91 ms | 2 / 79 ms |
| 100 | 4 / 121 ms | 3 / 84 ms |
| 500 | 17 / 202 ms | 6 / 119 ms |
| 2,000 | 53 / 384 ms | 19 / 180 ms |

The 2,000 rows were measured after a layout speed-up, the smaller rows before it. In process and warm, Mermaid 13 takes about 32 ms for the 2,000-state machine; diagrid takes about 19 ms including process start.

## Limits

- The Mermaid parser is a port of Mermaid's own ER grammar. It builds the same model as Mermaid 13's parser on all 861 cases of Mermaid's test corpus (accepting and rejecting the same text), and on about 33,000 mutated inputs, except that front matter is not validated as YAML: it reads only `title`. It draws everything Mermaid's ER diagrams contain except what is listed here.
- Drawn: entities, aliases, attributes with `PK`, `FK`, `UK` keys and comments, every cardinality and line form, relationship labels, and the `fill`, `stroke`, `stroke-width` and `color` of `classDef`, `class`, `style` and `:::`. Read but not drawn (the command says so): `direction` (the layout has no direction), subgraph grouping (tables are drawn ungrouped; relations to a subgraph are skipped), the front matter `title`, `accTitle`/`accDescr`, other style properties, and `config`.
- No PDF, `themeVariables` or `mermaidConfig`.
- The layout ignores edge direction, so it is not a layered top-down layout. On diagrams up to 60 relations the layout leaves room for each relation's label; bigger ones do not, so labels there can sit on a table's edge.
- Tested on macOS locally; CI builds and smoke-tests Linux and Windows.

## Development

```sh
cargo test --release                  # unit tests, and the conformance tests below
cargo build --release
python3 scripts/fetch_schemas.py   # real schemas for benchmarking, into schemas/ (needs gh, and a prisma-erd-generator checkout to make .mmd)
```

**Conformance.** `tests/conformance.rs` parses every case in `tests/corpus/er.json` and compares the result with what Mermaid 13's own parser built for it; `tests/render_corpus.rs` draws every accepted case and fails on an overlap or an edge through a table. For more than the corpus, `scripts/fuzz_parity.sh` mutates the corpus and compares against a live Mermaid install (see `tests/corpus/NOTICE.md`).

The Mermaid 13 comparison lives in the [prisma-erd-generator](https://github.com/keonik/prisma-erd-generator) `mermaid-v13` renderer ([#349](https://github.com/keonik/prisma-erd-generator/pull/349), tracked in [#348](https://github.com/keonik/prisma-erd-generator/issues/348)).

MIT. The bundled Arimo font is under the SIL Open Font License (`assets/Arimo-OFL.txt`).
