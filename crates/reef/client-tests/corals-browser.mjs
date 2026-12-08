// The corals in a real browser (Playwright, Chromium).
//
//   node corals-browser.mjs <url with corals> <url of the same tank without> <url at night> <outdir> <colonies.json>
//
// The three servers hold the same small tank: at its noon with corals (one frag of each species
// and one of Pocillopora's green form), at its noon without them, and with the corals at night
// under a full moon. `colonies.json` lists the colonies (tests/client.rs: colonies_json). In a
// window of 1280 x 720 CSS pixels at device pixel ratio 1 (the tank stands still: it is
// shorter than the window), with the corals' art loaded, checks:
// - at most of each colony's cells the canvas shows other pixels than the tank without
//   corals at the same place;
// - xenia's polyps are out (at least BUD_BELOW) and pulse at CROWN_BEATS or more (the test
//   tank sets them out: tests/client.rs), its current is under LEAN_SLIGHT_M_S (no lean, no
//   flutter: only the beat can move the crown), and two readings of the canvas a second apart differ
//   inside its crown (the frame must change within the second; screenshots
//   `corals-crown-1.png`, `corals-crown-2.png`). That a crown stands still at pulse 0 or with
//   its polyps in is not seen here (the tank's xenia pulses throughout): the node test
//   `still_xenia_shows_one_pulse_frame` (coralscene.test.mjs) checks it on the coral scene;
// - a click on each colony selects it and opens its sheet, which names its species; without the
//   key no bar shows (screenshots `corals-selected.png`, `corals-inspector.png`);
// - the Species panel lists two species; a sheet opens with its needs, and a click on the tank
//   then judges the place (screenshot `corals-sheet.png`);
// - no console errors, no request to another host.
// Saves `corals-noon.png` and `corals-night.png`. Exits 1 on a failed check.
import { createRequire } from "node:module";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { BUD_BELOW, LEAN_SLIGHT_M_S } from "../client/js/palette.js";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [withUrl, withoutUrl, nightUrl, outdir, coloniesPath] = process.argv.slice(2);
if (!withUrl || !withoutUrl || !nightUrl || !outdir || !coloniesPath) {
  console.error("usage: corals-browser.mjs <url with corals> <url without> <url at night> <outdir> <colonies.json>");
  process.exit(2);
}
const colonies = JSON.parse(readFileSync(coloniesPath, "utf8"));
const VIEWPORT = { width: 1280, height: 720 };
// XENIA_BEATS_PER_MIN at full pulse, 6 frames a beat: a polyp changes frame at least once a
// second from a pulse of 60 / (36 × 6) = 0.28
const CROWN_BEATS = 0.3;
// art pixels of the crown that may change in a second without a beat (a mote passing)
const CROWN_STILL_PX = 12;

const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
};

// In the page: the RGB of the canvas at each art pixel asked, as [r, g, b] per pixel.
function artPixels(points) {
  const c = document.getElementById("tank");
  const n = (k) => Number(c.dataset[k]);
  const [scale, pan, left, top] = [n("scale"), n("pan"), n("tankLeft"), n("tankTop")];
  const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
  return points.map(([ax, ay]) => {
    const at = ((top + ay * scale) * c.width + left + (ax - pan) * scale) * 4;
    return [d[at], d[at + 1], d[at + 2]];
  });
}

// The window (CSS pixels) point at the middle of art pixel (ax, ay).
async function clientPoint(page, ax, ay) {
  return page.evaluate(([x, y]) => {
    const c = document.getElementById("tank");
    const n = (k) => Number(c.dataset[k]);
    return {
      x: (n("tankLeft") + (x - n("pan") + 0.5) * n("scale")) / devicePixelRatio,
      y: (n("tankTop") + (y + 0.5) * n("scale")) / devicePixelRatio,
    };
  }, [ax, ay]);
}

// A page on `url`, live and drawn; its console errors and foreign requests are collected.
async function open(browser, url, errors) {
  const page = await browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: 1 });
  const host = new URL(url).host;
  page.on("request", (r) => {
    const u = new URL(r.url());
    if (u.protocol !== "data:" && u.host !== host) errors.push(`a request to another host: ${r.url()}`);
  });
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(url);
  await page.waitForFunction(() => document.getElementById("status").textContent === "", null, { timeout: 60_000 });
  return page;
}

const settle = (page) =>
  page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r()))));

// the middle art pixel of each fine cell of a colony
// The art pixels of the box round a colony's cells (a fine cell is 2 × 2 art pixels), with a
// margin: a coral is drawn as a rounded body with polyps, not cell by cell.
const BOX_MARGIN = 6;
function boxPoints(col) {
  const xs = col.cells.map((c) => 2 * c[0]), ys = col.cells.map((c) => 2 * c[1]);
  const out = [];
  for (let y = Math.max(0, Math.min(...ys) - BOX_MARGIN); y <= Math.max(...ys) + 1 + BOX_MARGIN; y++) {
    for (let x = Math.max(0, Math.min(...xs) - BOX_MARGIN); x <= Math.max(...xs) + 1 + BOX_MARGIN; x++) out.push([x, y]);
  }
  return out;
}

// REEF_CHROMIUM: a Chromium to use in place of the one Playwright installs.
const browser = await chromium.launch(process.env.REEF_CHROMIUM ? { executablePath: process.env.REEF_CHROMIUM } : {});
const errors = [];
try {
  mkdirSync(outdir, { recursive: true });
  const bare = await open(browser, withoutUrl, errors);
  await settle(bare);
  const page = await open(browser, withUrl, errors);

  // the corals are drawn once their art has loaded: wait until every colony shows. A colony
  // shows where the picture differs from the bare tank's; it covers at least half the area of
  // its cells (two art pixels a cell).
  const drawnOf = async (col) => {
    const pts = boxPoints(col);
    const [a, b] = [await page.evaluate(artPixels, pts), await bare.evaluate(artPixels, pts)];
    return pts.filter((_, i) => a[i].join() !== b[i].join());
  };
  let drawn = [];
  for (let tries = 0; tries < 40; tries++) {
    drawn = [];
    for (const col of colonies) drawn.push(await drawnOf(col));
    if (drawn.every((d, i) => d.length >= 2 * colonies[i].cells.length)) break;
    await page.waitForTimeout(250);
  }
  colonies.forEach((col, i) => {
    console.log(`colony ${col.id} (${col.species}): ${col.cells.length} cells, ${drawn[i].length} art pixels drawn other than the bare tank`);
    check(drawn[i].length >= 2 * col.cells.length, `colony ${col.id} (${col.species}) of ${col.cells.length} cells is drawn on only ${drawn[i].length} art pixels`);
  });
  await page.screenshot({ path: join(outdir, "corals-noon.png") });

  // xenia's crown: the stalk's top, the crown's 12 rows above it and its polyps either side
  const xenia = colonies.find((c) => c.stalks.length > 0);
  check(xenia !== undefined, "no colony has a stalk");
  if (xenia) {
    const stalk = xenia.stalks[0];
    const [sx, topY] = stalk.steps[stalk.steps.length - 1];
    const width = 3;
    const left = sx - 1;
    const box = [];
    for (let ay = 2 * topY - 12; ay <= 2 * topY + 1; ay++) {
      for (let ax = 2 * left - 12; ax < 2 * (left + width) + 12; ax++) if (ay >= 0) box.push([ax, ay]);
    }
    const patch = await page.evaluate(async (q) => (await fetch(q)).json(), `api/patch?layer=rock&x=${sx}&y=${topY}`);
    const colony = await page.evaluate(async (q) => (await fetch(q)).json(), `api/colony/${xenia.id}`);
    const first = await page.evaluate(artPixels, box);
    await page.screenshot({ path: join(outdir, "corals-crown-1.png") });
    await page.waitForTimeout(1000);
    const second = await page.evaluate(artPixels, box);
    await page.screenshot({ path: join(outdir, "corals-crown-2.png") });
    const changed = first.filter((p, i) => p.join() !== second[i].join()).length;
    const vx = colony.flow ? colony.flow[0] : 0;
    console.log(`xenia: pulse ${patch.pulse}, polyps out ${patch.ext}, current ${vx.toFixed(3)} m/s along; ` +
      `${changed} of ${box.length} crown pixels changed in a second`);
    // (a crown whose polyps are in is drawn as buds, which do not beat: the beat would go unchecked)
    const beats = patch.pulse >= CROWN_BEATS && patch.ext >= BUD_BELOW;
    check(beats, `xenia's polyps are out ${patch.ext} and pulse ${patch.pulse}: the crown's beat is not checked`);
    check(Math.abs(vx) < LEAN_SLIGHT_M_S, `xenia stands in a current of ${vx} m/s: its crown may move by its flutter`);
    if (beats) {
      check(changed > CROWN_STILL_PX, `xenia pulses (${patch.pulse}) but its crown changed at ${changed} pixels`);
    }
    if ((patch.pulse === 0 || patch.ext < BUD_BELOW) && Math.abs(vx) < LEAN_SLIGHT_M_S) {
      check(changed <= CROWN_STILL_PX, `xenia does not pulse, yet its crown changed at ${changed} pixels`);
    }
  }

  // a click on each colony opens its sheet, which names its species; without the key no bar shows
  for (const [i, col] of colonies.entries()) {
    // Where to click: a pixel of the colony itself. A colony also shades the rock and sand
    // round it, so not every pixel that differs from the bare tank is the colony, and a xenia
    // stalk sways and is thin. Tried in turn, the first that opens a sheet is taken:
    // of the art pixels of its own cells that differ from the bare tank, the one nearest the
    // middle of its cells; of all that differ, the one nearest the middle of its cells; and the
    // one nearest the middle of all that differs.
    const differs = drawn[i];
    const differsSet = new Set(differs.map((q) => q.join()));
    const ownCells = col.cells.flatMap(([x, y]) => [[2 * x, 2 * y], [2 * x + 1, 2 * y], [2 * x, 2 * y + 1], [2 * x + 1, 2 * y + 1]])
      .filter((q) => differsSet.has(q.join()));
    const nearest = (pts, mx, my) => pts.reduce((best, q) => (best === null || (q[0] - mx) ** 2 + (q[1] - my) ** 2 < (best[0] - mx) ** 2 + (best[1] - my) ** 2 ? q : best), null);
    const cx = col.cells.reduce((n, c) => n + 2 * c[0] + 1, 0) / col.cells.length;
    const cy = col.cells.reduce((n, c) => n + 2 * c[1] + 1, 0) / col.cells.length;
    const dx = differs.reduce((n, q) => n + q[0], 0) / Math.max(1, differs.length);
    const dy = differs.reduce((n, q) => n + q[1], 0) / Math.max(1, differs.length);
    const tries = [nearest(ownCells, cx, cy), nearest(differs, cx, cy), nearest(differs, dx, dy)].filter((q) => q !== null);
    let named = null, at = null;
    for (const [ax, ay] of tries) {
      const p = await clientPoint(page, ax, ay);
      await page.mouse.click(p.x, p.y);
      named = await page.waitForFunction(([id, latin]) => {
        const sheet = document.getElementById("inspector");
        const sp = sheet.querySelector('[data-i="species"]');
        return !sheet.hidden && sheet.querySelector('[data-i="title"]').textContent === `Colony ${id}` &&
          sp !== null && sp.textContent.includes(latin) && sheet.querySelector("dl") !== null;
      }, [col.id, col.latin], { timeout: 4000 }).catch(() => null);
      at = [ax, ay];
      if (named !== null) break;
    }
    console.log(`colony ${col.id}: clicked at art ${at}, ${named !== null ? "its sheet opened" : "no sheet"}`);
    check(named !== null, `a click on colony ${col.id} did not open the sheet of ${col.latin}: "${await page.textContent("#inspector")}"`);
  }
  check(!(await page.isVisible("#selection")), "without the key a bar shows over the selected colony");
  await page.screenshot({ path: join(outdir, "corals-inspector.png") });
  await page.keyboard.press("Escape");

  // the Species panel: two species; a sheet; a click on the tank judges the place
  await page.mouse.move(VIEWPORT.width - 20, 20);
  await page.click('#menu button[data-panel="species"]');
  const listed = await page.waitForFunction(() => document.querySelectorAll("#species [data-species]").length, null,
    { timeout: 8000 }).catch(() => null);
  const n = listed ? await listed.jsonValue() : 0;
  check(n === 2, `the Species panel lists ${n} species`);
  if (n > 0) {
    await page.click("#species [data-species]");
    const rows = await page.waitForFunction(() => document.querySelectorAll('#species [data-s="rows"] li').length, null,
      { timeout: 15_000 }).catch(() => null);
    check(rows !== null && (await rows.jsonValue()) >= 4, "the sheet shows no needs");
    const portraits = await page.evaluate(() =>
      [...document.querySelectorAll("#species img")].map((i) => i.complete && i.naturalWidth > 0));
    check(portraits.length > 0 && portraits.every(Boolean), `the sheet's pictures did not load: ${portraits}`);
    // a place in the water above the first colony
    const [x, y] = colonies[0].cells[0];
    const p = await clientPoint(page, 2 * x, Math.max(0, 2 * y - 30));
    await page.mouse.click(p.x, p.y);
    const judged = await page.waitForFunction(
      () => /Fits(yes|no)/.test(document.querySelector('#species [data-s="fit"]').textContent), null,
      { timeout: 8000 }).catch(() => null);
    check(judged !== null, `a click with the sheet open was not judged: ${await page.textContent('#species [data-s="fit"]')}`);
    console.log(`fit: ${await page.textContent('#species [data-s="fit"]')}`);
    await page.screenshot({ path: join(outdir, "corals-sheet.png") });
  }

  // at night under the full moon
  const night = await open(browser, nightUrl, errors);
  await night.waitForTimeout(4000);
  await settle(night);
  const at = await night.evaluate(artPixels, colonies.flatMap((col) => col.cells.map(([x, y]) => [2 * x, 2 * y])));
  const mean = at.reduce((s, p) => s + (p[0] + p[1] + p[2]) / 3, 0) / at.length;
  console.log(`night: mean brightness at the colonies' cells ${mean.toFixed(2)}`);
  await night.screenshot({ path: join(outdir, "corals-night.png") });
  check(errors.length === 0, `console errors: ${errors.join(" | ")}`);
} finally {
  await browser.close();
}
if (failures.length > 0) {
  for (const f of failures) console.error("FAILED: " + f);
  process.exit(1);
}
