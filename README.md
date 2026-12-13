# diagrid

A small, fast diagram engine in a single 3 MB binary. No Node, no Puppeteer, no Chromium. Today it draws entity-relationship diagrams from a Prisma schema or Mermaid `erDiagram` text, and any boxes-and-arrows graph from JSON; the layout and routing core is not tied to ER diagrams.

![shop schema, default theme](docs/images/shop-default.png)

```sh
diagrid schema.mmd -o ERD.svg          # also .png and .excalidraw
```

It exists because the usual path to a rendered Mermaid diagram is a headless browser: about 450 MB of packages plus about 600 MB of Chromium, 0.7 to 2.3 s per diagram and 650 MB to 1 GB of memory. This does the same job in 4 to 135 ms and 3 to 5 MB for SVG.

## Install

Prebuilt binaries for Linux, macOS and Windows are attached to each [release](https://github.com/keonik/diagrid/releases). Or build from source:

```sh
cargo install --git https://github.com/keonik/diagrid
```

## Use

```sh
diagrid <in.mmd | in.json | -> -o <out.svg | out.png | out.excalidraw> [options]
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
  output   = "../docs/ERD.svg"   // .svg, .png or .excalidraw
  theme    = "dark"
}
```

Config names follow [prisma-erd-generator](https://github.com/keonik/prisma-erd-generator): `tableOnly`, `ignoreEnums`, `ignoreViews`, `ignorePattern`, `includeRelationFromFields`, `sortFields`, `usePrismaNames`, `showIndexes`, `disabled`, plus `theme`, `layout`, `layoutOut`, `fast` and `scale`.

### Layout as data

Every SVG carries its own layout: `data-*` attributes on each table and relation, and a JSON block in `<metadata id="erd-layout">`. Edit the x/y of a table and feed it back with `--layout`; only positions are read, so a person, a script or a model can adjust a diagram and the routes are recomputed. `--check` tells you whether an edit made things worse. The same works through Excalidraw: write `ERD.excalidraw`, drag tables around, then `--layout ERD.excalidraw`.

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

## Limits

- The Mermaid parser handles what `prisma-erd-generator` emits plus aliases, word cardinalities (`zero or more`, `optionally to`), inline blocks and subgraphs (drawn ungrouped): 235 of Mermaid's 239 ER test fixtures parse. Not supported: the `u` cardinality, operators with no spaces around them, and one fixture of exotic punctuation. Styles and `classDef` are ignored.
- No PDF, `themeVariables` or `mermaidConfig`.
- The layout ignores edge direction, so it is not a layered top-down layout. On diagrams up to 60 relations the layout leaves room for each relation's label; bigger ones do not, so labels there can sit on a table's edge.
- Tested on macOS locally; CI builds and smoke-tests Linux and Windows.

## Development

```sh
cargo test --release
cargo build --release
python3 scripts/fetch_schemas.py   # real schemas for benchmarking, into schemas/ (needs gh, and a prisma-erd-generator checkout to make .mmd)
```

The Mermaid 13 comparison lives in the [prisma-erd-generator](https://github.com/keonik/prisma-erd-generator) `mermaid-v13` renderer ([#349](https://github.com/keonik/prisma-erd-generator/pull/349), tracked in [#348](https://github.com/keonik/prisma-erd-generator/issues/348)).

MIT. The bundled Arimo font is under the SIL Open Font License (`assets/Arimo-OFL.txt`).
