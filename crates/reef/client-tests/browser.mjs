// The page in a real browser (Playwright, Chromium).
//
//   node browser.mjs <url> <outdir> <screenshot name> <scene WxH> <least mean brightness>
//
// (The url may carry the page's test hook `?adapt=D`, see main.js.)
// Opens the page at 1920 × 1080 CSS pixels and a device scale factor of 2, waits until the
// status line is empty (the tank is live and drawn), and checks: the canvas holds a whole
// multiple of the scene size; it is shown at the largest whole number of device pixels per
// art pixel that fits the window's height; `image-rendering` is `pixelated`; the mean
// brightness of the canvas, 0 to 255, is at least the given least; no request went to
// another host; the console has no errors. Prints `mean_brightness=X` and saves a screenshot
// of the window in <outdir>. Exits 1 on a failed check.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

// Playwright is installed globally; `require` finds it through NODE_PATH, `import` would not.
const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [url, outdir, name, sceneArg, leastArg] = process.argv.slice(2);
if (!url || !outdir || !name || !sceneArg || leastArg === undefined) {
  console.error("usage: browser.mjs <url> <outdir> <screenshot name> <scene WxH> <least mean brightness>");
  process.exit(2);
}
const [sceneW, sceneH] = sceneArg.split("x").map(Number);
const least = Number(leastArg);
const VIEWPORT = { width: 1920, height: 1080 };
const DPR = 2;

const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
};

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: DPR });
  const host = new URL(url).host;
  const foreign = [];
  const errors = [];
  const note = (u) => {
    const p = new URL(u);
    if (p.protocol !== "data:" && p.host !== host) foreign.push(u);
  };
  page.on("request", (r) => note(r.url()));
  page.on("websocket", (ws) => note(ws.url()));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  page.on("pageerror", (e) => errors.push(String(e)));

  await page.goto(url);
  await page.waitForFunction(() => document.getElementById("status").textContent === "", null, {
    timeout: 60_000,
  });
  // one more animation frame, so that what was drawn is on the screen
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
  const m = await page.evaluate(() => {
    const c = document.getElementById("tank");
    const box = c.getBoundingClientRect();
    const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let sum = 0;
    for (let i = 0; i < d.length; i += 4) sum += (d[i] + d[i + 1] + d[i + 2]) / 3;
    return {
      backingW: c.width,
      backingH: c.height,
      cssW: box.width,
      cssH: box.height,
      dpr: window.devicePixelRatio,
      rendering: getComputedStyle(c).imageRendering,
      mean: sum / (c.width * c.height),
    };
  });
  console.log(JSON.stringify(m));
  console.log(`mean_brightness=${m.mean.toFixed(3)}`);

  check(m.backingW % sceneW === 0 && m.backingH % sceneH === 0 && m.backingW / sceneW === m.backingH / sceneH,
    `canvas ${m.backingW} x ${m.backingH} is not a whole multiple of the scene ${sceneW} x ${sceneH}`);
  const perArtPixel = (m.cssH * m.dpr) / sceneH;
  const best = Math.floor((VIEWPORT.height * DPR) / sceneH);
  check(perArtPixel === best && (m.cssW * m.dpr) / sceneW === best,
    `shown at ${(m.cssW * m.dpr) / sceneW} x ${perArtPixel} device pixels per art pixel, not ${best}`);
  check(m.rendering === "pixelated", `image-rendering is ${m.rendering}`);
  check(m.mean >= least, `mean brightness ${m.mean.toFixed(2)} is below ${least}`);
  check(foreign.length === 0, `requests to other hosts: ${foreign.join(", ")}`);
  check(errors.length === 0, `console errors: ${errors.join(" | ")}`);

  mkdirSync(outdir, { recursive: true });
  await page.screenshot({ path: join(outdir, name) });
  console.log(`saved ${join(outdir, name)}`);
} finally {
  await browser.close();
}
if (failures.length > 0) {
  for (const f of failures) console.error("FAILED: " + f);
  process.exit(1);
}
