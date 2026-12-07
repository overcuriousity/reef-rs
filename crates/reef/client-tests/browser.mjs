// The page in a real browser (Playwright, Chromium).
//
//   node browser.mjs <url> <outdir> <screenshot name> <scene WxH> <least mean brightness> [<viewport WxH@R> [<key>]]
//
// (The url may carry the page's test hook `?adapt=D`, see main.js.)
// Opens the page in a window of the given size in CSS pixels at device pixel ratio R (default
// 1920x1080@2), waits until the status line is empty (the tank is live and drawn) and the
// lamp's channels have come, and checks:
// - the canvas covers the window exactly, its backing store is the window in device pixels
//   (to under one device pixel, for ratios that are not whole), and nothing scrolls;
// - the scale is the largest whole number of device pixels per art pixel that fits the
//   window's height, the tank lies inside the window, and what the scale leaves over is above
//   and below it;
// - every art pixel of the tank on the screen is one flat square of scale × scale device
//   pixels (nothing smoothed, nothing stretched), read from the canvas's own pixels;
// - `image-rendering` is `pixelated`;
// - the menu offers the key holder the shop (placing a frag) in a window wider than 600 CSS
//   pixels only;
// - the mean brightness of the tank as shown, 0 to 255, is at least the given least;
// - the room is ROOM (surround.js) all over above the lamp; where there are 20 art pixels
//   above the tank the lamp's fixture hangs there, its glow one colour along its length, not
//   black when a least brightness above 0 is asked (the tank is lit);
// - a view with fewer than 16 art pixels to pan over stands in the middle;
// - below the tank the cabinet shows only its greys (surround.js);
// - where the tank is longer than the window, a drag of 100 CSS pixels moves the view
//   100 × R / scale art pixels the other way (or to the tank's end), and the picture changes;
// - the menu and the hover text on the tank are not seen at rest and are seen after the
//   pointer moved, the hover text with a pH between 7 and 9 and letting the pointer through;
// - the readouts panel, opened with the keyboard, shows a pH between 7 and 9 and a chart of 7
//   days with at least one point (screenshot `readouts-<name>`), and Escape closes it;
// - a layer (the phototrophs), chosen from the menu, comes with its legend (screenshot
//   `layer-<name>`); a click on the sand opens the cell's sheet, and a strain from it the
//   inspector with a line of descent and the network drawn with one node per input
//   (screenshot `inspector-<name>`);
// - a visitor sees no keeper's entry (Care, Lamp, Shop, Fast forward, Aquarium); with the
//   server's key given through the lock they show, Care feeds 1 g and is answered "accepted"
//   (screenshot `care-<name>`); the key is in no storage, not in the page's address and in no
//   request's address;
// - no request went to another host; the console has no errors (and not the page's warning
//   that the lamp's channels could not be read).
// Prints `mean_brightness=X` and saves a screenshot of the window in <outdir>, taken before
// the drag. Exits 1 on a failed check.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

import {
  lampHeight, ROOM, RIM_ART_PX, LAMP_GAP_ART_PX, LAMP_GLOW_ART_PX, CABINET_TOP, CABINET_DOOR, CABINET_PLINTH,
} from "../client/js/surround.js";

// Playwright is installed globally; `require` finds it through NODE_PATH, `import` would not.
const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [url, outdir, name, sceneArg, leastArg, viewportArg = "1920x1080@2", key = ""] = process.argv.slice(2);
const viewportParts = /^(\d+)x(\d+)@(\d+(?:\.\d+)?)$/.exec(viewportArg);
// (A window lower than the tank at scale 1 is not opened here: fit.test.mjs alone covers it.)
if (!url || !outdir || !name || !sceneArg || leastArg === undefined || !viewportParts) {
  console.error("usage: browser.mjs <url> <outdir> <screenshot name> <scene WxH> <least mean brightness> [<viewport WxH@R>]");
  process.exit(2);
}
const [sceneW, sceneH] = sceneArg.split("x").map(Number);
const least = Number(leastArg);
const VIEWPORT = { width: Number(viewportParts[1]), height: Number(viewportParts[2]) };
const DPR = Number(viewportParts[3]);
const DRAG_CSS_PX = 100;
// fit.js: MIN_DRIFT_ART_PX
const MIN_DRIFT_ART_PX = 16;
// what measure needs of surround.js in the page: where the glow strip lies
const SURROUND = { gapArtPx: LAMP_GAP_ART_PX, glowArtPx: LAMP_GLOW_ART_PX, rimArtPx: RIM_ART_PX, room: ROOM };
// "#rrggbb" as the canvas's bytes "r,g,b"
const bytes = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(",");

const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
};

// In the page: the layout the view wrote down, the page's sizes, and what the canvas holds.
function measure({ gapArtPx, glowArtPx, rimArtPx, room }) {
  const c = document.getElementById("tank");
  const box = c.getBoundingClientRect();
  const n = (key) => Number(c.dataset[key]);
  const lay = {
    scale: n("scale"), pan: n("pan"), viewW: n("viewW"), tankLeft: n("tankLeft"),
    tankTop: n("tankTop"), above: n("above"), below: n("below"), lampH: n("lampH"), lamp: n("lamp"),
  };
  const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
  const tankH = (c.height - lay.above - lay.below) / lay.scale;
  // the tank, art pixel by art pixel: each a flat square; their mean brightness; a sum that
  // changes when the picture does
  let sum = 0;
  let ragged = 0;
  let hash = 0;
  for (let ay = 0; ay < tankH; ay++) {
    for (let ax = 0; ax < lay.viewW; ax++) {
      const x0 = lay.tankLeft + ax * lay.scale;
      const y0 = lay.tankTop + ay * lay.scale;
      const first = (y0 * c.width + x0) * 4;
      const r = d[first];
      const g = d[first + 1];
      const b = d[first + 2];
      sum += (r + g + b) / 3;
      hash = (Math.imul(hash, 31) + r * 65536 + g * 256 + b) | 0;
      let flat = true;
      for (let j = 0; j < lay.scale && flat; j++) {
        for (let i = 0; i < lay.scale; i++) {
          const at = ((y0 + j) * c.width + x0 + i) * 4;
          if (d[at] !== r || d[at + 1] !== g || d[at + 2] !== b) {
            flat = false;
            break;
          }
        }
      }
      if (!flat) ragged++;
    }
  }
  // the room: what is above the lamp's fixture (or, without one, above the glass rim) is the
  // room's colour all over; where the tank reaches the window's top there is no room to see
  const roomColour = [1, 3, 5].map((i) => parseInt(room.slice(i, i + 2), 16)).join(",");
  const roomRows = Math.max(0, lay.tankTop - Math.max(lay.lampH, rimArtPx * lay.scale));
  let roomOff = 0;
  for (let y = 0; y < roomRows; y++) {
    for (let x = 0; x < c.width; x++) {
      const at = (y * c.width + x) * 4;
      if (`${d[at]},${d[at + 1]},${d[at + 2]}` !== roomColour) roomOff++;
    }
  }
  // the colours along a row over the tank's length, the room's left out
  const rowColours = (y) => {
    const seen = [];
    for (let x = lay.tankLeft; x < lay.tankLeft + lay.viewW * lay.scale; x++) {
      const at = (y * c.width + x) * 4;
      const colour = `${d[at]},${d[at + 1]},${d[at + 2]}`;
      if (colour !== roomColour && seen[seen.length - 1] !== colour) seen.push(colour);
    }
    return seen;
  };
  // the glow's middle row
  const glowY = lay.tankTop - gapArtPx * lay.scale + Math.floor((glowArtPx * lay.scale) / 2);
  const root = document.documentElement;
  return {
    ...lay,
    backingW: c.width,
    backingH: c.height,
    box: { left: box.left, top: box.top, width: box.width, height: box.height },
    inner: { width: window.innerWidth, height: window.innerHeight },
    scroll: { width: root.scrollWidth, height: root.scrollHeight, x: window.scrollX, y: window.scrollY },
    dpr: window.devicePixelRatio,
    rendering: getComputedStyle(c).imageRendering,
    mean: sum / (tankH * lay.viewW),
    tankH,
    ragged,
    hash,
    roomColour,
    roomOff,
    lampColours: lay.lampH > 0 ? rowColours(glowY) : [],
    // (the cabinet stands under the glass rim: the row halfway down what is left below it)
    cabinetH: Math.max(0, lay.below - rimArtPx * lay.scale),
    cabinetColours: lay.below > rimArtPx * lay.scale ? rowColours(c.height - Math.ceil((lay.below - rimArtPx * lay.scale) / 2)) : [],
  };
}

// REEF_CHROMIUM: a Chromium to use in place of the one Playwright installs.
const browser = await chromium.launch(process.env.REEF_CHROMIUM ? { executablePath: process.env.REEF_CHROMIUM } : {});
try {
  const page = await browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: DPR });
  const host = new URL(url).host;
  const foreign = [];
  const errors = [];
  const urls = [];
  const note = (u) => {
    urls.push(u);
    const p = new URL(u);
    if (p.protocol !== "data:" && p.host !== host) foreign.push(u);
  };
  page.on("request", (r) => note(r.url()));
  page.on("websocket", (ws) => note(ws.url()));
  page.on("console", (m) => {
    // the page's own warning (main.js) counts; the browser's hints about this test's reading
    // of the canvas do not
    if (m.type() === "error" || (m.type() === "warning" && m.text().includes("lamp"))) errors.push(m.text());
  });
  page.on("pageerror", (e) => errors.push(String(e)));
  const equipment = page.waitForResponse((r) => new URL(r.url()).pathname.endsWith("/api/equipment"), {
    timeout: 60_000,
  });

  const opened = Date.now();
  await page.goto(url);
  await page.waitForFunction(() => document.getElementById("status").textContent === "", null, {
    timeout: 60_000,
  });
  const firstPictureMs = Date.now() - opened;
  await equipment;
  // two more animation frames, so that what was drawn last is on the canvas
  const settle = () =>
    page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r()))));
  await settle();
  const opacities = () =>
    page.evaluate(() => ["menu", "hover"].map((id) => getComputedStyle(document.getElementById(id)).opacity));
  // (the browser may send a pointer move of its own when the page is laid out: left alone,
  // the menu is gone a few seconds later at the latest)
  await page.waitForFunction(
    () => ["menu", "hover"].every((id) => getComputedStyle(document.getElementById(id)).opacity === "0"), null,
    { timeout: 6000 }).catch(() => {});
  check((await opacities()).join() === "0,0", `at rest the menu and the hover text have opacity ${await opacities()}`);
  // the drift stands still while the page is measured: a touch of the tank pauses it
  const middle = { x: VIEWPORT.width / 2, y: VIEWPORT.height / 2 };
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await page.mouse.up();
  await settle();
  await page.waitForFunction(
    () => ["menu", "hover"].every((id) => getComputedStyle(document.getElementById(id)).opacity === "1"), null,
    { timeout: 5000 }).catch(() => check(false, "the menu and the hover text did not appear with a pointer move"));
  const hoverPh = Number(await page.textContent('#hover [data-key="ph"] .figure'));
  check(hoverPh > 7 && hoverPh < 9, `the hover text's pH is ${hoverPh}`);
  check(await page.evaluate(() => {
    const box = document.getElementById("hover").getBoundingClientRect();
    return document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2).id === "tank";
  }), "the hover text takes the pointer from the tank");
  const m = await page.evaluate(measure, SURROUND);
  const { hash, ...shown } = m;
  console.log(JSON.stringify(shown));
  console.log(`mean_brightness=${m.mean.toFixed(3)}`);
  const took = await page.evaluate(() => ({ ...document.getElementById("tank").dataset }));
  console.log(`measured ${name} ${viewportArg}: first picture ${firstPictureMs} ms after opening, ` +
    `scene rebuilt in ${took.sceneMs} ms, redraw ${took.paintMs} ms`);

  const devW = Math.round(VIEWPORT.width * DPR);
  const devH = Math.round(VIEWPORT.height * DPR);
  const best = Math.max(1, Math.floor(devH / sceneH));
  check(m.dpr === DPR, `the device pixel ratio is ${m.dpr}, not ${DPR}`);
  check(m.inner.width === VIEWPORT.width && m.inner.height === VIEWPORT.height,
    `the window is ${m.inner.width} x ${m.inner.height}`);
  // under one device pixel off: at a ratio that is not whole the window's size in device
  // pixels need not be whole
  check(Math.abs(m.backingW - VIEWPORT.width * DPR) < 1 && Math.abs(m.backingH - VIEWPORT.height * DPR) < 1,
    `the canvas holds ${m.backingW} x ${m.backingH} pixels, the window has ${VIEWPORT.width * DPR} x ${VIEWPORT.height * DPR} device pixels`);
  check(m.box.left === 0 && m.box.top === 0 && Math.abs(m.box.width - VIEWPORT.width) < 0.01 &&
    Math.abs(m.box.height - VIEWPORT.height) < 0.01, `the canvas lies at ${JSON.stringify(m.box)}`);
  check(m.scroll.width <= VIEWPORT.width && m.scroll.height <= VIEWPORT.height && m.scroll.x === 0 &&
    m.scroll.y === 0, `the page scrolls: ${JSON.stringify(m.scroll)}`);
  check(Number.isInteger(m.scale) && m.scale === best, `the scale is ${m.scale}, not ${best}`);
  check(m.tankH === sceneH && m.above === Math.floor((devH - sceneH * best) / 3) && m.tankTop === m.above,
    `the tank is ${m.tankH} art pixels high at ${m.tankTop}, with ${m.above} above and ${m.below} below`);
  check(m.viewW === Math.min(sceneW, Math.floor(devW / best)), `${m.viewW} art pixels are shown`);
  check(Number.isInteger(m.tankLeft) && m.tankLeft >= 0 && m.tankLeft + m.viewW * m.scale <= devW &&
    2 * m.tankLeft + m.viewW * m.scale >= devW - 1, `the tank's left edge is at ${m.tankLeft}`);
  check(Number.isInteger(m.pan) && m.pan >= 0 && m.pan + m.viewW <= sceneW, `the pan is ${m.pan}`);
  check(m.ragged === 0, `${m.ragged} art pixels are not flat squares of ${m.scale} device pixels`);
  check(m.rendering === "pixelated", `image-rendering is ${m.rendering}`);
  check(m.mean >= least, `mean brightness ${m.mean.toFixed(2)} is below ${least}`);
  check(m.lampH === lampHeight(m.above, m.scale), `the lamp's fixture takes ${m.lampH} device pixels`);
  check(m.roomOff === 0, `the room above the tank has ${m.roomOff} pixels in other colours than its own`);
  check(m.lamp === (m.lampH > 0 ? 1 : 0), `the lamp is drawn: ${m.lamp}, its height ${m.lampH}`);
  if (m.lampH > 0) {
    // one glow along the fixture, no segment per channel
    check(m.lampColours.length === 1, `the lamp's glow shows ${m.lampColours.length} colours: ${m.lampColours.join(" ")}`);
    if (least > 0) check(!m.lampColours.includes("0,0,0"), `the lamp over a lit tank: ${m.lampColours.join(" ")}`);
  }
  if (m.cabinetH > 0) {
    const greys = [CABINET_TOP, CABINET_DOOR, CABINET_PLINTH].map(bytes);
    check(m.cabinetColours.length >= 1 && m.cabinetColours.every((c) => greys.includes(c)),
      `the cabinet shows colours other than its greys: ${m.cabinetColours.join(" ")}`);
  }
  check(foreign.length === 0, `requests to other hosts: ${foreign.join(", ")}`);

  mkdirSync(outdir, { recursive: true });
  await page.screenshot({ path: join(outdir, name) });
  console.log(`saved ${join(outdir, name)}`);

  // the readouts, by keyboard: Tab reaches the menu's first entry, Enter opens its panel
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  const panelPh = Number(await page.textContent('#readouts dd[data-key="ph"]', { timeout: 5000 }).catch(() => NaN));
  check(panelPh > 7 && panelPh < 9, `the readouts' pH is ${panelPh}`);
  await page.click('#readouts button[data-days="7"]');
  await page.waitForFunction(() => {
    const chart = document.querySelector('#readouts [data-r="chart"]');
    return Number(chart.dataset.points) >= 1 && /^M[\d. ]+L/.test(chart.querySelector("path").getAttribute("d"));
  }, null, { timeout: 5000 }).catch(() => check(false, "the chart of 7 days has no line"));
  await settle();
  await page.screenshot({ path: join(outdir, `readouts-${name}`) });
  await page.keyboard.press("Escape");
  check(await page.evaluate(() => document.getElementById("readouts").hidden), "Escape did not close the readouts");

  // a layer over the tank; a click on the sand bed, a few art pixels above the tank's floor
  await page.mouse.move(middle.x + 3, middle.y + 3);
  // the shop is the key holder's
  check(!(await page.isVisible('#menu button[data-panel="shop"]')), `at ${VIEWPORT.width} CSS pixels across a visitor is offered the shop`);
  await page.click('#menu button[data-panel="layers"]');
  // (the rock layer lies back in the tank: its bed is drawn a little above the picture's floor)
  const sand = { x: Math.round(VIEWPORT.width / 3), y: (m.tankTop + (sceneH - 30) * m.scale) / DPR };
  await page.click('#layers button[data-layer="phototrophs"]');
  const layerShown = await page.waitForFunction(() => !document.querySelector('#layers [data-l="legend"]').hidden &&
    / mol C$/.test(document.querySelector('#layers [data-l="hi"]').textContent), null, { timeout: 8000 }).catch(() => null);
  check(layerShown !== null, "the phototrophs' layer did not come with its legend");
  await page.waitForTimeout(300);
  await page.screenshot({ path: join(outdir, `layer-${name}`) });
  // the sand's cell sheet, and from it a strain
  // (deep in a new tank's sand nothing lives yet: cell by cell upward to the bed's top)
  for (let up = 0; up < 16; up++) {
    await page.mouse.click(sand.x, sand.y - (up * 4 * m.scale) / DPR);
    const found = await page.waitForSelector("#inspector ul.legend button", { timeout: 1500 }).catch(() => null);
    if (found) break;
  }
  await page.click("#inspector ul.legend button", { timeout: 5000 }).catch(() => {});
  const inspected = await page.waitForFunction(() => {
    const root = document.getElementById("inspector");
    const inputs = root.querySelectorAll('.network circle[data-layer="in"]').length;
    return !root.hidden && root.querySelectorAll('[data-i="descent"] li').length >= 1 &&
      inputs > 0 && inputs === root.querySelectorAll(".numbers")[0].children.length;
  }, null, { timeout: 8000 }).catch(() => null);
  check(inspected !== null, "the inspector did not show a strain's descent and network");
  await page.screenshot({ path: join(outdir, `inspector-${name}`) });
  // Escape closes the open panel first (the layers), then the inspector
  await page.keyboard.press("Escape");
  check(await page.evaluate(() => !document.getElementById("inspector").hidden && document.getElementById("layers").hidden),
    "the first Escape did not close the layers alone");
  await page.keyboard.press("Escape");
  check(await page.evaluate(() => document.getElementById("inspector").hidden), "the second Escape did not close the inspector");

  const keeperShown = () => page.$$eval("#menu button.keeper", (bs) => bs.filter((b) => !b.hidden).map((b) => b.dataset.panel));
  check((await keeperShown()).length === 0, `a visitor sees no keeper's entry (${await keeperShown()})`);
  if (key) {
    await page.mouse.move(middle.x - 3, middle.y - 3);
    await page.click('#menu [data-k="lock"]');
    await page.fill('#keyform [data-k="input"]', key);
    await page.keyboard.press("Enter");
    const unlocked = await page.waitForSelector('#menu [data-k="lock"][aria-pressed="true"]', { timeout: 8000 }).catch(() => null);
    if (!unlocked) throw new Error(`the key was not accepted: "${await page.textContent('#keyform [data-k="result"]')}"`);
    check((await keeperShown()).length === 5, `with the key the keeper's entries show (${await keeperShown()})`);
    // placing is for a desktop's window: a window as narrow as a phone's offers no shop
    const shopOffered = await page.isVisible('#menu button[data-panel="shop"]');
    check(shopOffered === (VIEWPORT.width > 600), `at ${VIEWPORT.width} CSS pixels across the shop is ${shopOffered ? "" : "not "}offered`);
    await page.click('#menu button[data-panel="care"]');
    await page.waitForSelector('#care [data-care="feed-mg"]', { state: "visible", timeout: 8000 });
    await page.fill('#care [data-care="feed-mg"]', "1000");
    await page.press('#care [data-care="feed-mg"]', "Enter");
    const fed = await page.waitForFunction(
      () => /^accepted/.test(document.querySelector('#care [data-care="result"]').textContent), null,
      { timeout: 8000 }).catch(() => null);
    check(fed !== null, `feeding was answered: ${await page.textContent('#care [data-care="result"]')}`);
    // the temperature's target was filled from the equipment
    await page.waitForFunction(
      () => Number(document.querySelector('#care [data-care="t-temp"]').value) > 0, null, { timeout: 8000 })
      .catch(() => check(false, "the settings were not read from the equipment"));
    await page.screenshot({ path: join(outdir, `care-${name}`) });
    const kept = await page.evaluate((k) => JSON.stringify([{ ...localStorage }, { ...sessionStorage }, location.href,
      document.cookie]).includes(k), key);
    check(!kept, "the key is in the page's storage or address");
    check(!urls.some((u) => u.includes(key)), "the key is in a request's address");
    await page.keyboard.press("Escape");
  }

  const maxPan = sceneW - m.viewW;
  if (maxPan < MIN_DRIFT_ART_PX) check(m.pan === Math.floor(maxPan / 2), `the view stands at ${m.pan} of ${maxPan}`);
  if (maxPan > 0) {
    // toward the end of the tank that is farther away; the view stops at the tank's ends
    const by = Math.round((DRAG_CSS_PX * DPR) / m.scale);
    const toLeft = maxPan - m.pan >= m.pan;
    const want = toLeft ? Math.min(m.pan + by, maxPan) : Math.max(m.pan - by, 0);
    await page.mouse.move(middle.x, middle.y);
    await page.mouse.down();
    await page.mouse.move(middle.x + (toLeft ? -DRAG_CSS_PX : DRAG_CSS_PX), middle.y, { steps: 10 });
    await page.mouse.up();
    await settle();
    const after = await page.evaluate(measure, SURROUND);
    console.log(`drag: pan ${m.pan} -> ${after.pan} of ${maxPan}`);
    check(after.pan !== m.pan && Math.abs(after.pan - want) <= 1,
      `a drag of ${DRAG_CSS_PX} px moved the view from ${m.pan} to ${after.pan}, not to ${want}`);
    // (a tank in full darkness is black wherever the view is)
    check(after.hash !== m.hash || m.mean === 0, "the picture did not change with the drag");
    check(after.ragged === 0, `after the drag ${after.ragged} art pixels are not flat squares`);
  }
  check(errors.length === 0, `console errors: ${errors.join(" | ")}`);
} finally {
  await browser.close();
}
if (failures.length > 0) {
  for (const f of failures) console.error("FAILED: " + f);
  process.exit(1);
}
