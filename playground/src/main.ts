import init, { render_svg, render_svg_with_layout, to_excalidraw_svg, to_excalidraw_svg_with_layout } from "../pkg/eel.js";
import wasmUrl from "../pkg/eel_bg.wasm?url";
import { SAMPLES } from "./samples";
import { decode, encode, type Doc, type Pins } from "./state";
import "./style.css";

const THEMES = ["paper", "midnight", "blueprint", "sage", "ember", "mono", "base", "default", "forest", "dark", "neutral"];
const DRAGGABLE = "g.node[data-id], g.entity[data-id]";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const srcEl = $<HTMLTextAreaElement>("src");
const themeEl = $<HTMLSelectElement>("theme");
const sampleEl = $<HTMLSelectElement>("sample");
const previewEl = $("preview");
const errorEl = $("error");
const hintEl = $("hint");
const resetEl = $<HTMLButtonElement>("reset");
const toastEl = $("toast");

const doc: Doc = { src: SAMPLES.flowchart, theme: "paper", pins: {} };
let svg = "";
let draggable = false;
/** where eel put each box in the drawing now showing: the starting point of a drag */
let boxes = new Map<string, [number, number]>();

for (const t of THEMES) themeEl.add(new Option(t, t));
for (const k of Object.keys(SAMPLES)) sampleEl.add(new Option(k, k));

// ---- rendering -------------------------------------------------------------------------------

function layoutJson(pins: Pins): string {
  const list = Object.entries(pins).map(([id, [x, y]]) => ({ id, x, y }));
  // ER diagrams read `entities`, the rest read `nodes`
  return JSON.stringify({ nodes: list, entities: list });
}

function readBoxes(svgText: string): Map<string, [number, number]> {
  const m = new Map<string, [number, number]>();
  const hit = /<metadata id="(?:eel|erd)-layout"><!\[CDATA\[([\s\S]*?)\]\]><\/metadata>/.exec(svgText);
  if (!hit) return m;
  try {
    const v = JSON.parse(hit[1]);
    for (const n of v.nodes ?? v.entities ?? []) m.set(String(n.id), [n.x, n.y]);
  } catch {}
  return m;
}

/** draw `doc`; keeps the last good drawing (dimmed) on a parse error and says what went wrong */
function draw(): void {
  let out: string | null = null;
  let err = "";
  try {
    out = render_svg_with_layout(doc.src, doc.theme, layoutJson(doc.pins));
    draggable = true;
  } catch {
    // not a type that takes a layout (or a layout that no longer fits): draw it plainly
    try {
      out = render_svg(doc.src, doc.theme);
      draggable = false;
    } catch (e) {
      err = e instanceof Error ? e.message : String(e);
    }
  }
  errorEl.hidden = !err;
  errorEl.textContent = err;
  previewEl.classList.toggle("stale", !!err);
  if (out !== null) {
    svg = out;
    previewEl.innerHTML = out;
    boxes = readBoxes(out);
  }
  previewEl.classList.toggle("drag", draggable);
  resetEl.disabled = Object.keys(doc.pins).length === 0;
  hintEl.textContent = err ? "Showing the last drawing that worked." : draggable ? "Drag a box to move it; lines re-route. Your link keeps the positions." : "This diagram type is drawn as laid out (boxes can't be moved).";
}

// ---- the link --------------------------------------------------------------------------------

let saveTimer = 0;
function scheduleSave(): void {
  clearTimeout(saveTimer);
  saveTimer = window.setTimeout(async () => history.replaceState(null, "", await encode(doc)), 250);
}

function toast(msg: string): void {
  toastEl.textContent = msg;
  toastEl.hidden = false;
  clearTimeout((toast as any).t);
  (toast as any).t = setTimeout(() => (toastEl.hidden = true), 1800);
}

$("copy").addEventListener("click", async () => {
  const hash = await encode(doc);
  history.replaceState(null, "", hash);
  try {
    await navigator.clipboard.writeText(location.href);
    toast("Link copied");
  } catch {
    prompt("Copy this link", location.href);
  }
});

// ---- editing ---------------------------------------------------------------------------------

function changed(): void {
  draw();
  scheduleSave();
}

srcEl.addEventListener("input", () => {
  doc.src = srcEl.value;
  changed();
});
themeEl.addEventListener("change", () => {
  doc.theme = themeEl.value;
  changed();
});
sampleEl.addEventListener("change", () => {
  if (!sampleEl.value) return;
  doc.src = SAMPLES[sampleEl.value];
  doc.pins = {};
  srcEl.value = doc.src;
  sampleEl.value = "";
  changed();
});
resetEl.addEventListener("click", () => {
  doc.pins = {};
  changed();
});

// ---- dragging --------------------------------------------------------------------------------

interface Drag { id: string; from: [number, number]; x0: number; y0: number; scale: number }
let drag: Drag | null = null;
let raf = 0;

previewEl.addEventListener("pointerdown", (ev) => {
  if (!draggable || !ev.isPrimary || ev.button > 0) return;
  const g = (ev.target as Element).closest(DRAGGABLE);
  const root = previewEl.querySelector("svg");
  if (!g || !root) return;
  const id = g.getAttribute("data-id")!;
  const from = boxes.get(id);
  const ctm = root.getScreenCTM();
  if (!from || !ctm) return;
  // pin every box where it is now, so only the dragged one moves (the rest would re-flow around it)
  for (const [k, pos] of boxes) doc.pins[k] ??= pos;
  drag = { id, from, x0: ev.clientX, y0: ev.clientY, scale: ctm.a || 1 };
  previewEl.setPointerCapture(ev.pointerId);
  previewEl.classList.add("dragging");
  ev.preventDefault();
});

previewEl.addEventListener("pointermove", (ev) => {
  if (!drag) return;
  const d = drag;
  doc.pins[d.id] = [round(d.from[0] + (ev.clientX - d.x0) / d.scale), round(d.from[1] + (ev.clientY - d.y0) / d.scale)];
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(() => {
    draw();
    previewEl.classList.add("dragging");
  });
});

function endDrag(): void {
  if (!drag) return;
  drag = null;
  cancelAnimationFrame(raf);
  draw();
  previewEl.classList.remove("dragging");
  scheduleSave();
}
previewEl.addEventListener("pointerup", endDrag);
previewEl.addEventListener("pointercancel", endDrag);

const round = (v: number) => Math.round(v * 10) / 10;

// ---- export ----------------------------------------------------------------------------------

function download(name: string, blob: Blob): void {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}

function pngOf(svgText: string): Promise<Blob> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const k = 2;
      const c = document.createElement("canvas");
      c.width = img.naturalWidth * k;
      c.height = img.naturalHeight * k;
      const cx = c.getContext("2d")!;
      cx.scale(k, k);
      cx.drawImage(img, 0, 0);
      c.toBlob((b) => (b ? resolve(b) : reject(new Error("PNG export failed"))), "image/png");
    };
    img.onerror = () => reject(new Error("PNG export failed"));
    img.src = URL.createObjectURL(new Blob([svgText], { type: "image/svg+xml" }));
  });
}

function exportAs(kind: "svg" | "png" | "exc"): Promise<void> | void {
  $<HTMLDetailsElement>("export").open = false;
  try {
    if (kind === "svg") return download("diagram.svg", new Blob([svg], { type: "image/svg+xml" }));
    if (kind === "png") return pngOf(svg).then((b) => download("diagram.png", b)).catch((e) => toast(e.message));
    const text = draggable && Object.keys(doc.pins).length ? to_excalidraw_svg_with_layout(doc.src, doc.theme, layoutJson(doc.pins)) : to_excalidraw_svg(doc.src, doc.theme);
    download("diagram.excalidraw.svg", new Blob([text], { type: "image/svg+xml" }));
  } catch (e) {
    toast(e instanceof Error ? e.message : String(e));
  }
}
$("x-svg").addEventListener("click", () => exportAs("svg"));
$("x-png").addEventListener("click", () => exportAs("png"));
$("x-exc").addEventListener("click", () => exportAs("exc"));

// ---- small screens: one pane at a time -------------------------------------------------------

const main = document.querySelector("main")!;
document.querySelectorAll<HTMLButtonElement>("#tabs button").forEach((b) =>
  b.addEventListener("click", () => {
    main.dataset.view = b.dataset.view;
    document.querySelectorAll("#tabs button").forEach((o) => o.setAttribute("aria-pressed", String(o === b)));
  }),
);

// ---- start -----------------------------------------------------------------------------------

async function load(): Promise<void> {
  const fromLink = await decode(location.hash);
  if (fromLink) Object.assign(doc, fromLink);
  if (!THEMES.includes(doc.theme)) doc.theme = "paper";
  srcEl.value = doc.src;
  themeEl.value = doc.theme;
  draw();
}

await init({ module_or_path: wasmUrl });
await load();
addEventListener("hashchange", async () => {
  const d = await decode(location.hash);
  if (d && JSON.stringify(d) !== JSON.stringify(doc)) {
    Object.assign(doc, d);
    srcEl.value = doc.src;
    themeEl.value = THEMES.includes(doc.theme) ? doc.theme : "paper";
    draw();
  }
});
document.documentElement.dataset.ready = "1";
