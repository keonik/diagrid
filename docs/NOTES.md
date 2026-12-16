# Development notes and measurements

These are the working notes from the spike that became erd-rs. They are a log, not a spec; the README is current.
The question was whether a native, purpose-built ER renderer is worth it compared with the `mermaid-v13` renderer in
[prisma-erd-generator](https://github.com/keonik/prisma-erd-generator/pull/349).
Gate set beforehand: it has to clearly beat v13's *layout* on a large real schema, not just be faster.

## What it is (1,153 lines of Rust, 2 crates)

`.mmd` (the generator's output) -> parse -> size boxes from real Arimo metrics (`ttf-parser`) -> layout -> route
-> flat-attribute SVG -> optional PNG (`resvg`, 2x capped at 50 MP, one embedded font, no system-font scan).

- **Layout** (`src/layout.rs`): stress majorization with size-aware target lengths (hubs central), box overlap
  removal, per-component shelf packing, then a greedy local search that moves tables to cut straight-line
  crossings and pass-throughs, run from several seeds (12 for <=80 relations, 3 for <=300, else 1), keeping the best.
- **Routing** (`src/render.rs`): straight lines clipped to box borders, parallel relations fanned out; a straight
  line that would cut through a third table is replaced by an A* path through a visibility graph of inflated box corners.
- **Output**: crow's-foot / bar / circle markers, dashed identifying lines, labels drawn last. Key and nullable
  marks are drawn as `PK` / `UK` / `?` text, so no emoji font is needed.
- `bench/metrics.py` scores any layout the same way: our JSON geometry or a Mermaid v13 SVG.

## Results (cal.com's public Prisma schema, via the generator's own `.mmd`; macOS arm64)

Metrics are computed identically on both layouts. v13 draws bigger boxes (48 px rows vs our 26), so raw canvas size
is not comparable: use density and the normalised lengths.

| 148 entities, 234 relations | erd-rs | Mermaid v13 |
|---|---|---|
| canvas | 6832 x 6073 | 43161 x 17146 |
| box density (box area / canvas) | 24.5 % | 3.0 % |
| edge length / sqrt(total box area) | 38 | 603 |
| edge crossings | **515** | 1046 |
| edges through a third table | 0 | 0 |
| aspect (w/h) | 1.12 | 2.52 |

| 22 entities, 52 relations (slice) | erd-rs | Mermaid v13 |
|---|---|---|
| canvas | 3281 x 2350 | 4500 x 13083 |
| box density | 43.4 % | 12.5 % |
| edge length / sqrt(box area) | 11.6 | 72.2 |
| edge crossings | **57** | 62 |

Without the seeded restarts the slice had 68 crossings (worse than v13); restarts moved it to 57 and cal.com 688 -> 515.

Speed, cold process wall clock, median of 5: cal.com SVG 275 ms, PNG 903 ms; slice SVG 33 ms, PNG 364 ms.
(The JS branch through `prisma generate`: cal.com SVG ~0.22 s, PNG ~1.4 s. Rasterising is resvg in both, so PNG time is
mostly shared.) Layout is the cost here: 244 ms of the 275 ms for cal.com, because of the restarts.
Binary: 2.94 MB with the font embedded (`resvg` with only the `fontdb` feature, LTO, strip, panic=abort).

## Eight real schemas

Public Prisma schemas fetched with `scripts/fetch_schemas.py` (multi-file ones concatenated, passed through the generator branch to get
`.mmd`), benchmarked with `bench/`; both layouts scored by `bench/metrics.py`.

| schema | entities | relations | crossings erd-rs / v13 | box density % | edge length (normalised) | through-table edges |
|---|---|---|---|---|---|---|
| hoppscotch | 27 | 30 | **1** / 8 | 22.05 / 15.97 | 2.25 / 22.38 | 0 / 0 |
| dub | 51 | 67 | **40** / 117 | 32.75 / 7.14 | 11.05 / 95.26 | 0 / 0 |
| rallly | 62 | 82 | **24** / 78 | 25.95 / 7.71 | 9.26 / 85.2 | 0 / 0 |
| documenso | 89 | 112 | **30** / 86 | 38.02 / 6.55 | 10.11 / 110.29 | 0 / 0 |
| papermark | 98 | 195 | **740** / 1261 | 25.85 / 4.22 | 41.66 / 341.07 | 0 / 0 |
| calcom | 148 | 234 | **515** / 1046 | 24.53 / 3.0 | 38.31 / 602.86 | 0 / 0 |
| formbricks | 152 | 218 | **599** / 665 | 21.81 / 3.68 | 48.66 / 320.24 | 0 / 0 |
| triggerdev | 164 | 276 | **1044** / 1693 | 29.19 / 3.38 | 63.13 / 517.1 | 0 / 0 |

erd-rs has fewer crossings on all eight (10 % fewer on formbricks, 38-88 % fewer on the rest), 1.4-8.6x the box density (the
smallest schema is the 1.4x) and edges 6.6-15.7x shorter, with no edge through a third table in either. Cold-process wall time for erd-rs (SVG): 26 ms (27 entities)
to ~560 ms (164 entities); it is the layout search that scales, not parsing or drawing. v13's in-process render is 3-40 ms.
Sources: documenso/documenso, formbricks/formbricks, hoppscotch/hoppscotch, lukevella/rallly, triggerdotdev/trigger.dev,
dubinc/dub (MySQL), mfts/papermark, calcom/cal.com. Not tried: schemas with composite types / MongoDB, views-heavy schemas,
or anything under ~25 or over ~165 entities.

## The layout as data (for manual or AI adjustment)

Every SVG carries its own layout, three ways:

1. `data-*` attributes: `<g class="entity" data-id="users" data-x data-y data-w data-h>` and
   `<g class="relation" data-id="r3" data-from data-to data-route="x,y x,y ...">`; labels carry `data-for="r3"`.
2. A JSON block in `<metadata id="erd-layout"><![CDATA[ ... ]]></metadata>`, the same document `--json` writes.
3. `--json FILE` writes that document on its own.

```json
{ "format": "erd-layout", "version": 1, "units": "px",
  "origin": "top-left of each box; +x right, +y down; same coordinate space as the SVG viewBox",
  "canvas": {"x": -89.7, "y": -118.3, "w": 3328.6, "h": 2398.3},
  "entities":  [{"id": "Account", "x": 849.7, "y": 245.0, "w": 225.4, "h": 344.0, "rows": 12}],
  "relations": [{"id": "r0", "from": "Host", "to": "users", "label": "user",
                 "from_cardinality": "zero-or-many", "to_cardinality": "one", "dashed": false,
                 "route": [[989.4, 1622.0], [1528.0, 1553.9]]}] }
```

**Feeding it back:** `erd schema.mmd -o out.svg --layout edited.json` (or `--layout previous.svg`). Only `entities[].id`, `x`, `y`
are read; sizes come from the content and every route is recomputed from positions, so editing coordinates is all it takes.
Tables you leave out are placed automatically (a partial layout can therefore overlap; check it). If every table is
specified the layout search is skipped (0.2 ms instead of 35 ms on a 22-table schema). Unknown ids give a warning,
non-numeric coordinates an error. Positions are snapped to 0.1 px, so `svg -> svg` and `json -> svg` reproduce
byte-identical output (tested).

**Checking an edit:** add `--check` and a JSON report goes to stdout: `overlaps` (pairs and by how much), `through_tables`
(relation ids crossing a table that is not an endpoint), `crossings`, `box_density_pct`, `canvas`. That is enough for a
loop with no image in it. `bench/adjust_demo.py` is a stand-in "AI": it drags three tables onto the biggest one (6 overlaps,
19 pass-throughs), then reads only the report and edits only `x`/`y`; 8 edits later it is back to 0 overlaps and 0
pass-throughs, with crossings 63 -> 61 (the original layout had 57). Naive repair, not good repair: it does not try to
reduce crossings. Whether a real model makes good edits from this is untested.

## Honest caveats

- **Eight real schemas now** (27-164 entities), all open source, mostly web-app SaaS shapes. Still a narrow sample.
- **Metrics are not readability.** I looked at the images (side-by-side renders, not committed):
  at the same viewing size ours is clearly easier to read, partly because v13 produces a very tall, sparse canvas.
  Known flaws in ours: label pills stack up around hubs (`schedule`/`instantMeetingSchedule`/...), parallel edges
  bunch near large tables, diagonal edges look busier than orthogonal ones to some eyes, and there is no top-down
  parent -> child reading order as in a layered layout.
- `shared_trunk_len` shows 0.0 for v13 only because it offsets bundled segments by a few px; do not read it as
  "v13 has no shared trunks" (its picture clearly does).
- **Parser covers the generator's output, not all of Mermaid.** 167 of the 239 Mermaid ER fixtures parse; the 72
  failures are Mermaid-only syntax (25 `subgraph`, 17 aliases/quoted labels, 13 bare entity names, 10 inline
  blocks, 4 word cardinalities, 3 `1--1`/`u--o{`). Not checked: whether any generator option emits these.
- Not done: Prisma generator protocol (it would read the DMMF JSON-RPC directly, no `.mmd`), themes (one fixed
  palette), PDF, label collision avoidance, orthogonal routing option, Windows/Linux builds.

## Run

    cargo build --release
    ./target/release/erd schema.mmd -o out.svg [--json layout.json] [--layout layout.json|prev.svg] [--check]   # or out.png
    python3 metrics.py rs=geometry.json v13=some-v13.svg


## As a Prisma generator (no `.mmd`, no Node)

`erd` with no arguments speaks the Prisma generator protocol (JSON-RPC 2.0 on stdio; responses go to **stderr**, which is where
`@prisma/generator-helper` writes them). It reads `dmmf.datamodel` and builds the diagram directly, mirroring what
`prisma-erd-generator`'s `renderDml` emits (same relations, cardinalities, `PK` / `?` marks, `@@map` names, enums first).

```prisma
generator erd {
  provider = "/path/to/erd"      // the binary itself
  output   = "../docs/ERD.svg"   // .svg or .png
  // optional: layout = "../docs/ERD.svg"   pin positions from a previous SVG or an erd-layout JSON
  //           layoutOut = "../docs/layout.json"   also write the layout as JSON
}
```

Supported config (same names as the JS generator): `tableOnly`, `ignoreEnums`, `ignoreViews`, `ignorePattern` (globs),
`includeRelationFromFields`, `sortFields`, `usePrismaNames`, `showIndexes` (only the `UK` mark; `@@index` is not on the DMMF
and the schema text is not parsed for it), `disabled` / `DISABLE_ERD`. Not supported: `theme`, `mermaidConfig`, `.md` / `.mmd` / `.pdf`
output, `includeComments`, composite types are mapped but untested.

Tested through real `prisma generate` (Prisma 7.x) on the 7 schemas that exist as `.prisma` files here (cal.com is `.mmd` only):
entity count, relation count, ids, labels and cardinalities are identical to the `.mmd` route on all 7. Row counts are identical on 4;
on rallly, formbricks and triggerdev the Rust path shows 1-2 fewer rows on some entities. Cause (checked on rallly `subscriptions`):
the JS generator renames fields to their `@map` names *before* it filters out foreign-key columns, and the filter compares against
the Prisma names, so `@map`ped FK columns (`user_id`, `space_id`) stay visible in the JS output. The Rust path hides them, which is
what `includeRelationFromFields = false` says. Probably an upstream bug, not fixed here.

Generation inside `prisma generate`: 40-55 ms for the SVG on 51 entities, 490 ms for a 6734x5548 PNG. Binary 3.2 MB.
Pinned run (`layout = previous.svg`) is byte-identical to the original and skips the layout search (0.2 ms).
`.pdf` and other extensions fail with a one-line error. `cargo test` has 4 unit tests for the DMMF mapping.


## Excalidraw export and round trip

`erd schema.mmd -o ERD.excalidraw` (or `output = "ERD.excalidraw"` in the Prisma generator block) writes a native Excalidraw file:
per table a group of body rectangle, header rectangle, header text and one text per column (Helvetica = Liberation Sans, Arimo-metric,
so boxes keep the widths the layout was computed for); per relation an arrow *bound* to both body rectangles, crow's-foot heads
(`crowfoot_one`, `crowfoot_many`, `crowfoot_one_or_many`; zero-or-one is a hollow circle; "zero" on the many side is not
drawn, the exact cardinality is in the arrow's `customData.erd`), and the label as bound arrow text. Arrows sit under the tables.

**Round trip:** `erd schema.mmd -o ERD.svg --layout edited.excalidraw`. Each body rectangle carries `customData.erd.entity`; only its
x/y are read, so dragging a table (which moves its whole group), adding notes or sketches, or deleting a table all work. Tables
missing from the file are placed automatically; unknown ones warn.

Verified by loading the files into real `@excalidraw/excalidraw` 0.18.1 (bundled, headless Chrome, `restoreElements` + `exportToSvg`):
no errors on all 7 schemas (216 to 1,466 elements), restored positions identical to the written ones. Round trip on all 7:
unchanged file -> byte-identical SVG to the direct output; 3 tables dragged by (250.5, -130.3) as groups -> all 3 land exactly;
one table deleted + a foreign rectangle added -> table re-placed, foreign element ignored.

Not verified: dragging in the live editor (that arrows re-route from their bindings; I only checked the data is bound),
Excalidraw's hosted app, other versions. Labels sit on the arrow midpoint and can be hidden behind a short arrow's table.


## Generic box-and-edge input

`erd graph.json -o out.svg|png|excalidraw` (or `-` for stdin) draws any boxes-and-lines graph, not just tables.

```json
{ "format": "erd-graph",
  "nodes": [ "db", { "id": "api", "rows": ["GET /users", {"name": "orders", "marks": "table"}] } ],
  "edges": [ ["api", "db", "reads"], { "from": "db", "to": "api", "directed": false, "dashed": true } ] }
```

`id` is the title drawn in the header; rows are optional strings or `{type, name, marks}`; edges naming an undeclared node create it;
edges are arrows by default (`"directed": false` for plain lines; `from_cardinality` / `to_cardinality` take `none`, `arrow` or the four ER values).
Self-edges are dropped. Same pipeline as the ER path, so `--layout`, `--json`, `--check`, the embedded layout and the Excalidraw round trip all work.
`graphs/` has three examples: a hand-written 12-node service diagram, the Cargo dependency graph of this crate (74 nodes / 129 edges,
78 ms) and the Mermaid monorepo's workspace packages (58 / 317, 0 overlaps and 0 edges through boxes but 5,309 crossings: nearly every package
depends on nearly every other).

Limits, seen on those three: the layout ignores edge direction, so a dependency graph comes out as a tangle with its root mid-canvas
rather than layered top-down; edge labels can sit on a box border (the "webhook" label on the architecture example). Not compared
against Graphviz/dagre/ELK (none installed here), so there is no crossings baseline for these. Excalidraw output of the first two loads
in real Excalidraw 0.18.1 with no errors; a moved node round-trips exactly.


## Themes

`--theme default|forest|dark|neutral` (generator config `theme`, same names as `prisma-erd-generator`; unset = `forest`, which is the JS generator's default).
Palettes were sampled from Mermaid v13's own output per theme (`default` is a colour per table from a hash of its name, `forest` green, `neutral` grey,
`dark` navy background). Applies to SVG, PNG and Excalidraw. `cargo test` checks WCAG contrast over 2,000 table names (every hue) in all four
themes: text 7:1 or better, PK/?/UK marks 4.5:1 or better, lines 4.5:1 on the background. Looked at all four by eye on hoppscotch (`themes/`).
Not supported: Mermaid `themeVariables` / `mermaidConfig`, `handDrawn`, custom CSS.

## Performance (`perf/bench.py`, `perf/results.json`)

Cold process per run, macOS arm64, medians of 7 (erd-rs), 5 (v13) and 3 (mmdc) runs. The three pipelines: **mmdc** = mermaid-cli 12.2 + Chromium (what the
generator uses today); **v13+resvg** = the JS branch (Mermaid 13, flatten, resvg; node start-up included); **erd-rs** = this binary. mmdc PNG is `-s 2`.
Peak memory: `/usr/bin/time -l` for the first two; for mmdc the sum over its process tree, sampled every 20 ms (a lower bound).

| schema | entities | SVG erd-rs | SVG v13+resvg | SVG mmdc | erd-rs vs mmdc | PNG erd-rs | PNG v13+resvg | PNG mmdc |
|---|---|---|---|---|---|---|---|---|
| hoppscotch | 27 | 24 ms | 82 ms | 674 ms | 28x | 200 ms | 599 ms | 656 ms |
| dub | 51 | 98 ms | 95 ms | 887 ms | 9x | 448 ms | 703 ms | 870 ms |
| rallly | 62 | 38 ms | 99 ms | 970 ms | 26x | 482 ms | 758 ms | 955 ms |
| documenso | 89 | 79 ms | 110 ms | 1130 ms | 14x | 596 ms | 874 ms | 1035 ms |
| papermark | 98 | 138 ms | 113 ms | 1563 ms | 11x | 679 ms | 986 ms | 1416 ms |
| cal.com | 148 | 287 ms | 131 ms | 1895 ms | 6.6x | 872 ms | 1247 ms | 1685 ms |
| formbricks | 152 | 325 ms | 122 ms | 1754 ms | 5.4x | 886 ms | 1100 ms | 1511 ms |
| trigger.dev | 164 | 445 ms | 146 ms | 2213 ms | 5.0x | 1080 ms | 1411 ms | 1969 ms |

Peak memory (SVG): erd-rs 3-4 MB, v13 80-124 MB, mmdc 657-1065 MB. PNG: erd-rs 185-431 MB, v13+resvg 482-555 MB, mmdc 682-1101 MB (PNG memory is the pixmap).
Disk: erd-rs binary 3.2 MB; JS branch about 20 MB (Mermaid 13 16 MB + resvg 3.4 MB, plus 2.5 MB of fonts); mmdc path about 449 MB of packages + about 600 MB Chromium.

Honest reading:
- Against what ships today (mmdc) the win is large and consistent: 5-28x for SVG, 1.7-3.3x for PNG, 100-300x less memory.
- Against the *JS branch* (Mermaid 13, no browser) erd-rs is faster only on small schemas (up to ~100 entities, roughly even at 51 and 98). From ~100 entities up it is
  **slower** for SVG (287 vs 131 ms at 148, 445 vs 146 ms at 164): its layout search (restarts + polish + routing) costs more than Mermaid's single pass.
  That time buys the crossing reduction in the table above (10-88% fewer). A `--fast` mode (one restart, no polish) is the obvious knob and is not built.
- PNG is dominated by rasterising (resvg in both), so the gap narrows.
- In-process and warm, v13 renders a typical fixture in about 0.2 ms (median over the 239 fixtures), which no process-spawning tool can match; erd-rs cold per fixture
  is 2.1 ms median (4.9 ms max) on the 167 fixtures it can parse (72 use Mermaid-only syntax).
- Not measured: Linux/Windows, `.pdf`, warm in-process erd-rs (it has no library API yet), a mmdc run reusing one browser (a long-lived Chromium does about 11 ms median per fixture).

## Fast mode

`--fast` (or `"fast": true` in the Prisma generator block) uses one layout start and a 4-pass polish instead of up to 12 starts and 14 passes. The router also searches nearby corners first (this applies in both modes). Cold-process SVG, median of 7:

| schema | default | `--fast` | crossings default → fast |
|---|---|---|---|
| hoppscotch (27) | 22 ms | 4 ms | 1 → 1 |
| rallly (62) | 37 ms | 13 ms | 24 → 24 |
| cal.com (148) | 242 ms | 66 ms | 515 → 689 |
| trigger.dev (164) | 336 ms | 92 ms | 1045 → 1054 |

Overlaps and through-table lines stay at 0 in both modes. Fast gives up crossings on big schemas (cal.com +34%) in return for about 3.5× the speed; on small ones it loses nothing.

### Benchmark with fast mode (cold process, median)

SVG, ms (peak memory: erd-rs 3–5 MB, v13 81–123 MB, mmdc 657–1069 MB):

| schema | mmdc | v13 JS | erd default | erd `--fast` |
|---|---|---|---|---|
| hoppscotch | 684 | 93 | 8 | 5 |
| dub | 902 | 93 | 14 | 10 |
| rallly | 987 | 99 | 16 | 12 |
| documenso | 1139 | 105 | 29 | 23 |
| papermark | 1543 | 114 | 51 | 35 |
| cal.com | 1923 | 127 | 98 | 62 |
| formbricks | 1744 | 119 | 105 | 71 |
| trigger.dev | 2266 | 145 | 135 | 85 |

Default mode got 2–3× faster from two changes that leave the layouts byte-identical: the restarts run on separate threads (so the gain depends on core count; this machine has 16), and the stress loop uses precomputed weights. PNG (`--fast`) is 197–744 ms against v13's 574–1407 ms and mmdc's 705–1965 ms; it is dominated by rasterising and PNG encoding. `--scale N` sets the PNG zoom (default 2).

Tried and rejected: an x-sweep for the overlap push (cal.com crossings doubled), and fast PNG compression (1.5× quicker, 3× bigger files).


## 2026-12-13: labels and syntax coverage

- **Syntax:** the parser went from 167 to 235 of the 239 Mermaid ER fixtures: `id[alias]` entities, bare entity names, one-line blocks, `subgraph`/`end` (entities drawn ungrouped), word cardinalities, `1--1`, `1.-1`, and `:::class` suffixes.
- **Labels:** the label pill used to sit on the middle of the line between two tables, which for close tables covers their text. The layout now reserves horizontal room for the label between related tables, and the label picks the least-covered point along its line. That room made cal.com 3x slower and trigger.dev's crossings 1045 to 1619, so it applies only up to 60 relations.
- **Not built:** an automatic `--fast` switch. With threaded restarts the default mode already beats the Node Mermaid 13 path on all 8 schemas on a 16-core machine, so there was no gap left to close; on a machine with few cores that may differ.

## Subgraph layout (layered engine), 2026-12-16

Subgraphs used to come out wide: Brandes-Koepf places x without knowing about clusters, and the cluster fix only pushed
rectangles apart, so sibling subgraphs were staggered diagonally and edges detoured around them. Three changes, measured
with `bench/layered_vs_mermaid.mjs` (same node sizes and edges fed to both engines; crossings, polyline length and bounding
box area computed by the same code):

1. A dummy of an edge that leaves or enters a cluster belongs to that cluster on the ranks the cluster covers, as if the
   edge ran through a port in the border, so the cluster no longer makes room beside the edge bundle.
2. x is refined per cluster, innermost first, as Mermaid's group layout does: a cluster's direct items and child blocks
   minimise the length of the edges inside it under the separation constraints (half Jacobi steps with FISTA momentum,
   projected with a VPSC block solver), then the cluster becomes a rigid block of its parent. Edges between blocks pull
   near the block's middle (keeping 15 % of the real offset); pulling exact endpoints made blocks drift into a staircase.
3. A weak pull toward each level's middle packs parts of a cluster that have no edge between them.

| graphs | crossings ours / Mermaid 13 | edge length ours / Mermaid | area ours / Mermaid |
|---|---|---|---|
| 28 graphs, 20-150 nodes (`subgraphs` and `clusters`) | 662 / 686 | 0.60 | 0.50 |
| `subgraphs` 1,000 nodes | 342 / 391 | 0.62 | 0.42 |
| `subgraphs` 3,000 nodes | 1,156 / 1,148 | 0.65 | 0.58 |
| `clusters` 1,000 nodes (dense cross-cluster edges) | 6,555 / 7,358 | 0.49 | 0.23 |
| `clusters` 3,000 nodes | 43,362 / 41,325 | 0.49 | 1.09 |
| `subgraphs` 10,000 nodes (24,000 items) vs eel before | 3,574 / 5,882 | 0.32 | 0.28 |

Before: `subgraphs` 1,000 had 588 crossings, 1.9x Mermaid's length and 2.1x its area; `clusters` 1,000 had 8.0x the
length and 4.5x the area. On the 219 corpus flowcharts with two or more subgraphs no drawing got bigger and 97 got more
than 5 % smaller (up to 3.5x). The cost is time: `subgraphs` 1,000 went from 2.0 to 3.4 ms and `clusters` 1,000 from 4 to
9 ms (Mermaid's layout alone: 9.7 and 17 ms); the worst case is `clusters` 3,000 (19,500 items) at 50 ms against 14 ms
before and Mermaid's 78 ms. Past 30,000 items (nodes plus long-edge dummies) the refinement would cost several times the
rest of the layout, so such graphs keep the old cluster fix and come out exactly as before. Graphs without subgraphs are
unchanged. Some small graphs got more crossings
(one 25-node case 6 -> 16) because edges entering a subgraph now take part in ordering its inside; summed over sizes it
is fewer.

