import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const ready = async (page: Page) => {
  await page.waitForSelector("html[data-ready]");
  await expect(page.locator("#preview svg")).toBeVisible();
};
const open = async (page: Page, sample: string) => {
  await page.goto("/");
  await ready(page);
  await page.selectOption("#sample", sample);
  await expect(page.locator("#preview .line-hit").first()).toBeAttached();
};
const hit = (page: Page, id: string) => page.locator(`#preview .line-hit[data-line="${id}"]`);
/** the route of a line as the page has it drawn */
const route = (page: Page, id: string) => hit(page, id).getAttribute("d");
const points = (d: string | null) => (d ?? "").replace("M", "").split("L").map((p) => p.split(",").map(Number) as [number, number]);

/** a spot on the line in screen pixels: `at` of the way along its `leg`th leg */
const spot = (page: Page, id: string, leg: number, at = 0.5) =>
  hit(page, id).evaluate(
    (el: SVGPathElement, [leg, at]) => {
      const pts = el.getAttribute("d")!.replace("M", "").split("L").map((p) => p.split(",").map(Number));
      const [a, b] = [pts[Math.min(leg, pts.length - 2)], pts[Math.min(leg, pts.length - 2) + 1]];
      const p = new DOMPoint(a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at).matrixTransform(el.ownerSVGElement!.getScreenCTM()!);
      return { x: p.x, y: p.y };
    },
    [leg, at] as [number, number],
  );

const mouseDrag = async (page: Page, from: { x: number; y: number }, dx: number, dy: number) => {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + dx / 2, from.y + dy / 2, { steps: 5 });
  await page.mouse.move(from.x + dx, from.y + dy, { steps: 5 });
  await page.mouse.up();
};

/** a finger: touch events straight from the browser (the page sees pointer events of type touch) */
const touchDrag = async (page: Page, from: { x: number; y: number }, dx: number, dy: number) => {
  const cdp = await page.context().newCDPSession(page);
  const at = (t: number) => [{ x: from.x + dx * t, y: from.y + dy * t, id: 1 }];
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: at(0) });
  for (let i = 1; i <= 10; i++) await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: at(i / 10) });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
};

const drag = (page: Page, isMobile: boolean, from: { x: number; y: number }, dx: number, dy: number) => (isMobile ? touchDrag(page, from, dx, dy) : mouseDrag(page, from, dx, dy));

const axisAligned = (pts: [number, number][]) => pts.slice(1).every((p, i) => Math.abs(p[0] - pts[i][0]) < 0.6 || Math.abs(p[1] - pts[i][1]) < 0.6);

const pick = async (page: Page, id: string, isMobile: boolean) => {
  const p = await spot(page, id, 0, 0.5);
  if (isMobile) await page.touchscreen.tap(p.x, p.y);
  else await page.mouse.click(p.x, p.y);
  await expect(page.locator("#linebar")).toBeVisible();
};

const download = async (page: Page, btn: string) => {
  await page.click("#export summary");
  const [dl] = await Promise.all([page.waitForEvent("download"), page.click(btn)]);
  return readFileSync((await dl.path())!, "utf8");
};

test("dragging a flowchart line bends it, a link keeps the bend, exports draw it", async ({ page, context, isMobile }) => {
  await open(page, "flowchart");
  const before = await route(page, "A>B");
  expect(points(before)).toHaveLength(2);
  await expect(page.locator("#reset")).toBeDisabled();
  await page.screenshot({ path: `test-results/${test.info().project.name}-flowchart-before.png` });

  await pick(page, "A>B", !!isMobile);
  await expect(page.locator("#preview .h.mid").first()).toBeAttached();
  const from = await spot(page, "A>B", 0, 0.5);
  await drag(page, !!isMobile, from, 0, 70);
  const after = await route(page, "A>B");
  expect(after).not.toBe(before);
  const pts = points(after);
  expect(pts.length).toBeGreaterThanOrEqual(3);
  await expect(page.locator("#reset")).toBeEnabled();
  await expect(page.locator("#preview .h.via")).toHaveCount(1);
  await page.screenshot({ path: `test-results/${test.info().project.name}-flowchart-after.png` });

  // the link reproduces it
  await page.waitForFunction(() => location.hash.startsWith("#v1="));
  await page.waitForTimeout(500);
  const other = await context.newPage();
  await other.goto(page.url());
  await ready(other);
  expect(await route(other, "A>B")).toBe(after);

  // the exports draw the same bend: the SVG has its path, the .excalidraw.svg is made with it
  const svg = await download(page, "#x-svg");
  const bend = pts[1].map((v) => v.toFixed(1)).join(",");
  expect(svg).toContain(bend);
  expect(svg).not.toContain('class="line-hit"');
  const exc = await download(page, "#x-exc");
  expect(exc).toContain("excalidraw");
  const png = await download(page, "#x-png").catch(() => "");
  expect(png.slice(1, 4)).toBe("PNG");

  await page.click("#reset");
  expect(await route(page, "A>B")).toBe(before);
  await expect(page.locator("#reset")).toBeDisabled();
});

test("dragging a class line keeps it right-angled", async ({ page, isMobile }) => {
  await open(page, "class");
  const before = await route(page, "Animal>Dog");
  expect(axisAligned(points(before))).toBe(true);
  await pick(page, "Animal>Dog", !!isMobile);
  await expect(page.locator("#preview .h.seg").first()).toBeAttached();
  const legs = points(before).length - 1;
  const mid = await spot(page, "Animal>Dog", Math.floor(legs / 2), 0.5);
  await page.screenshot({ path: `test-results/${test.info().project.name}-class-before.png` });
  await drag(page, !!isMobile, mid, 0, legs > 1 ? 18 : 0);
  // sideways for the leg that runs up and down, up and down for the one that runs across
  const p = points(await route(page, "Animal>Dog"));
  expect(axisAligned(p)).toBe(true);
  await drag(page, !!isMobile, await spot(page, "Animal>Dog", 0, 0.5), 30, 0);
  const after = points(await route(page, "Animal>Dog"));
  expect(axisAligned(after)).toBe(true);
  expect(JSON.stringify(after)).not.toBe(JSON.stringify(points(before)));
  await page.screenshot({ path: `test-results/${test.info().project.name}-class-after.png` });
  await expect(page.locator("#reset")).toBeEnabled();
});

test("dragging an ER line bends it", async ({ page, isMobile }) => {
  await open(page, "er");
  const before = await route(page, "CUSTOMER>ORDER");
  await pick(page, "CUSTOMER>ORDER", !!isMobile);
  await drag(page, !!isMobile, await spot(page, "CUSTOMER>ORDER", 0, 0.5), 80, 0);
  const after = await route(page, "CUSTOMER>ORDER");
  expect(after).not.toBe(before);
  expect(points(after).length).toBeGreaterThanOrEqual(3);
});

test("picking a flowchart line changes its kind in the text", async ({ page, isMobile }) => {
  await open(page, "flowchart");
  await pick(page, "A>B", !!isMobile);
  await page.screenshot({ path: `test-results/${test.info().project.name}-menu-flowchart.png` });
  await page.selectOption('#linebar select[aria-label="Line"]', "thick");
  await expect(page.locator("#src")).toHaveValue(/A\[Start\] ==> B\{Ready\?\}/);
  await page.selectOption('#linebar select[aria-label="End"]', "none");
  await expect(page.locator("#src")).toHaveValue(/A\[Start\] === B\{Ready\?\}/);
  await page.selectOption('#linebar select[aria-label="End"]', "circle");
  await page.selectOption('#linebar select[aria-label="Line"]', "dotted");
  await expect(page.locator("#src")).toHaveValue(/A\[Start\] -\.-o B\{Ready\?\}/);
  // only that line changed
  await expect(page.locator("#src")).toHaveValue(/B -->\|yes\| C\[Ship it\]/);
  // still picked, drawn dotted, and the SVG export has it
  await expect(page.locator("#linebar")).toBeVisible();
  expect(await download(page, "#x-svg")).toContain("stroke-dasharray");
});

test("picking a class relation changes its kind in the text", async ({ page, isMobile }) => {
  await open(page, "class");
  await pick(page, "Animal>Dog", !!isMobile);
  await page.selectOption('#linebar select[aria-label="Relation"]', "composition");
  await expect(page.locator("#src")).toHaveValue(/Animal \*-- Dog/);
  await expect(page.locator("#src")).toHaveValue(/Animal <\|-- Cat/);
  await page.selectOption('#linebar select[aria-label="Line"]', "dashed");
  await expect(page.locator("#src")).toHaveValue(/Animal \*\.\. Dog/);
  await page.screenshot({ path: `test-results/${test.info().project.name}-menu-class.png` });
});

test("picking an ER line changes its cardinality in the text", async ({ page, isMobile }) => {
  await open(page, "er");
  await pick(page, "CUSTOMER>ORDER", !!isMobile);
  await page.selectOption('#linebar select[aria-label="To"]', "o|");
  await expect(page.locator("#src")).toHaveValue(/CUSTOMER \|\|--o\| ORDER : places/);
  await page.selectOption('#linebar select[aria-label="Line"]', "non");
  await expect(page.locator("#src")).toHaveValue(/CUSTOMER \|\|\.\.o\| ORDER : places/);
  await page.selectOption('#linebar select[aria-label="From"]', "}o");
  await expect(page.locator("#src")).toHaveValue(/CUSTOMER \}o\.\.o\| ORDER : places/);
  await expect(page.locator("#src")).toHaveValue(/ORDER \|\|--\|\{ LINE_ITEM/);
});

test("a state line can be straightened but has no kind to change", async ({ page, isMobile }) => {
  await open(page, "state");
  const id = (await page.locator("#preview .line-hit").first().getAttribute("data-line"))!;
  await pick(page, id, !!isMobile);
  await expect(page.locator("#linebar select")).toHaveCount(0);
  await expect(page.locator("#linereset")).toBeDisabled();
});

test("a kind change and a bend both come back from the link", async ({ page, context, isMobile }) => {
  await open(page, "flowchart");
  await pick(page, "A>B", !!isMobile);
  await page.selectOption('#linebar select[aria-label="Line"]', "dotted");
  await drag(page, !!isMobile, await spot(page, "A>B", 0, 0.5), 0, -50);
  await page.waitForTimeout(500);
  const shaped = await route(page, "A>B");
  const src = await page.inputValue("#src");
  const other = await context.newPage();
  await other.goto(page.url());
  await ready(other);
  expect(await other.inputValue("#src")).toBe(src);
  expect(await route(other, "A>B")).toBe(shaped);
});

test("links from before lines were editable still open", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  // the hash the previous page wrote: text, theme and positions, no lines
  const hash = await page.evaluate(async () => {
    const json = JSON.stringify({ s: "flowchart LR\n  A --> B\n", t: "paper", p: { A: [0, 0], B: [200, 40] } });
    const cs = new CompressionStream("deflate-raw");
    const w = cs.writable.getWriter();
    void w.write(new TextEncoder().encode(json));
    void w.close();
    const bytes = new Uint8Array(await new Response(cs.readable).arrayBuffer());
    let s = "";
    for (const b of bytes) s += String.fromCharCode(b);
    return "#v1=" + btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  });
  await page.goto("/" + hash);
  await ready(page);
  expect(await page.inputValue("#src")).toBe("flowchart LR\n  A --> B\n");
  await expect(page.locator("#reset")).toBeEnabled();
  await expect(hit(page, "A>B")).toBeAttached();
});
