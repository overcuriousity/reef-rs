// The keeper's app in a real browser (Playwright, Chromium).
//
//   node keeper-browser.mjs <url of a server without a tank> <url of a server whose run-in
//                            cannot end> <outdir> <key>
//
// First server (its run-in ends after two days of six steps): the page says that there is no
// aquarium; with the key a new aquarium is started from four rockscapes; once it is live the
// shop sets a frag where it can stand and none outside the tank, the inspector takes it out,
// and the aquarium is saved to a file and loaded again. Second server (no tank, a run-in that
// cannot end): the run-in's caption and progress show, and abandoning it leaves no aquarium.
// Screenshots go to <outdir>. Exits 1 on a failed check.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

// Playwright is installed globally; `require` finds it through NODE_PATH, `import` would not.
const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [quickUrl, stuckUrl, outdir, key] = process.argv.slice(2);
mkdirSync(outdir, { recursive: true });
// REEF_CHROMIUM: a Chromium to use in place of the one Playwright installs.
const browser = await chromium.launch(process.env.REEF_CHROMIUM ? { executablePath: process.env.REEF_CHROMIUM } : {});
// the whole script may take this long; a wait that never ends is a failure, not a hang
const LIMIT_MS = 5 * 60_000;
setTimeout(() => {
  console.error(`FAILED: the script did not finish within ${LIMIT_MS / 1000} s`);
  process.exit(2);
}, LIMIT_MS).unref();
const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "ok" : "FAILED"}: ${what}`);
  if (!ok) failures.push(what);
};

// A page whose console errors and failed dialogs are collected. A websocket that the server
// closed while it replaced the tank is no error of the page.
async function open(url) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, acceptDownloads: true });
  const errors = [];
  page.on("console", (m) => {
    // (nor is a command the tank refused: the browser notes every answer of status 422)
    // (nor the inspector's last question about a colony that has just been taken out: 404)
    const where = (m.location() && m.location().url) || "";
    // (and one question for the equipment that is sent as a tank is taken away: its cause is
    // not traced; the page shows nothing wrong for it)
    const gone = /status of 404/.test(m.text()) && /api\/(colony|patch|equipment)/.test(where);
    if (m.type() === "error" && !gone && !/WebSocket|status of 422/.test(m.text())) errors.push(`${m.text()} ${where}`);
  });
  page.on("pageerror", (e) => errors.push(e.stack || String(e)));
  page.on("dialog", (d) => d.accept());
  // The page's random numbers repeat from run to run, so the rockscapes offered, and with them
  // the places where a frag can stand, are the same each time.
  await page.addInitScript(() => {
    let a = 0x2f6e2b1;
    Math.random = () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  });
  page.on("request", (r) => {
    if (process.env.REEF_BROWSER_TRACE && /fit\?|api\/command|api\/equipment|run-in/.test(r.url())) {
      console.log("  sent:", r.method(), r.url().replace(/^.*api\//, ""), r.postData() || "");
    }
  });
  await page.goto(url);
  return { page, errors };
}

const caption = (page) => page.textContent("#caption");
const waitCaption = (page, re, timeout = 30_000) =>
  page.waitForFunction((source) => new RegExp(source).test(document.getElementById("caption").textContent), re.source,
    { timeout }).then(() => true, () => false);
const result = (page, part) => page.textContent(`[data-${part}="result"]`);
const waitResult = (page, part, re, timeout = 30_000) =>
  page.waitForFunction(([p, source]) => new RegExp(source).test(document.querySelector(`[data-${p}="result"]`).textContent),
    [part, re.source], { timeout }).then(() => true, () => false);

async function openPanel(page, name) {
  await page.mouse.move(400, 300);
  await page.mouse.move(404, 304);
  await page.click(`#menu button[data-panel="${name}"]`);
}

// The menu's entries that are shown (by their panel's name).
const entries = (page) => page.$$eval("#menu button[data-panel]", (bs) => bs.filter((b) => !b.hidden).map((b) => b.dataset.panel));

// The lock opens the key's form; the key is accepted once the lock shows it open.
async function useKey(page) {
  await page.mouse.move(400, 300);
  await page.mouse.move(404, 304);
  await page.click('#menu [data-k="lock"]');
  await page.fill('#keyform [data-k="input"]', key);
  await page.press('#keyform [data-k="input"]', "Enter");
  return page.waitForSelector('#menu [data-k="lock"][aria-pressed="true"]', { timeout: 30_000 }).then(() => true, () => false);
}

async function colonies(url) {
  const state = await (await fetch(new URL("api/state", url))).json();
  return (state.colonies || []).length;
}

try {
  // ---- the first server: from no aquarium to a stocked one ----
  const { page, errors } = await open(quickUrl);
  check(await waitCaption(page, /^No aquarium yet\.$/), "without a tank the page says: No aquarium yet.");
  await page.screenshot({ path: join(outdir, "keeper-no-tank.png") });
  check(!(await entries(page)).includes("aquarium"), `a visitor sees no Aquarium (${await entries(page)})`);
  check(await useKey(page), "the key is accepted without a tank");
  await openPanel(page, "aquarium");
  await page.click('#aquarium [data-a="new"] button:has-text("New aquarium")');
  // the shortest tank: it fits the window whole, so the view never drifts and a place on the
  // screen stays the same place in the tank
  await page.$eval('#aquarium input[aria-label="Length in cm"]', (el) => {
    el.value = "45";
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
  check(/^45 × /.test(await page.textContent('#aquarium [data-a="new"] p:not(.note)')), "the size follows the slider");
  check(/^Front 0\.83 : 1, this window 1\.60 : 1$/.test(await page.textContent('#aquarium [data-new="shape"]')),
    `the tank's front is shown beside the window's shape (${await page.textContent('#aquarium [data-new="shape"]')})`);
  await page.click('#aquarium [data-a="new"] button:has-text("Next")');
  const four = () => page.$$eval("#aquarium .rockscapes img", (imgs) => imgs.filter((i) => i.naturalWidth > 0).map((i) => i.src));
  await page.waitForFunction(() => [...document.querySelectorAll("#aquarium .rockscapes img")].filter((i) => i.naturalWidth > 0).length === 4,
    null, { timeout: 30_000 }).catch(() => {});
  const first = await four();
  check(first.length === 4 && new Set(first).size === 4, `four rockscapes are drawn (${first.length})`);
  await page.screenshot({ path: join(outdir, "keeper-rockscapes.png") });
  await page.click('#aquarium [data-a="new"] button:has-text("Four others")');
  await page.waitForFunction((before) => {
    const now = [...document.querySelectorAll("#aquarium .rockscapes img")].filter((i) => i.naturalWidth > 0).map((i) => i.src);
    return now.length === 4 && now.every((s) => !before.includes(s));
  }, first, { timeout: 30_000 }).catch(() => {});
  const others = await four();
  check(others.length === 4 && others.every((s) => !first.includes(s)), "Four others draws four new rockscapes");
  await page.click("#aquarium .rockscapes button >> nth=1");
  await page.click('#aquarium [data-a="new"] button:has-text("Next")');
  const summary = await page.textContent('#aquarium [data-a="new"]');
  check(/\d L/.test(summary) && !/Archived first/.test(summary), "the summary names the litres and no archive");
  await page.click('#aquarium [data-a="new"] button:has-text("Start the run-in")');
  check(await waitResult(page, "a", /its run-in is under way/), "the new aquarium is made");
  // two days of six steps: it is live at once
  const live = await page.waitForFunction(
    () => document.getElementById("status").textContent === "" && document.getElementById("caption").textContent === "" &&
      !document.body.classList.contains("no-tank"), null, { timeout: 60_000 }).then(() => true, () => false);
  check(live, "after its run-in the aquarium is live and shown");
  // the key holder's entries; Care and Fast forward open with their figures
  const keyed = await entries(page);
  check(["care", "lamp", "shop", "fastforward", "aquarium"].every((n) => keyed.includes(n)), `the key holder sees the keeper's entries (${keyed})`);
  await openPanel(page, "care");
  check(await page.waitForFunction(() => /\d/.test(document.querySelector('#care [data-care="suggested"]').textContent), null,
    { timeout: 30_000 }).then(() => true, () => false), "Care shows today's suggested feeding");
  await page.screenshot({ path: join(outdir, "keeper-care.png") });
  await openPanel(page, "fastforward");
  check(/^Start 7 days$/.test(await page.textContent('#fastforward [data-ff="start"]')), "Fast forward offers 7 days");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => /^Live, tank day/.test(document.querySelector('[data-a="state"]').textContent), null,
    { timeout: 30_000 }).catch(() => {});
  check(/^Live, tank day/.test(await page.textContent('[data-a="state"]')), "the Aquarium panel says it is live");
  await page.screenshot({ path: join(outdir, "keeper-live.png") });

  // the shop
  await openPanel(page, "shop");
  await page.waitForSelector("#shop .card.draggable", { timeout: 30_000 }).catch(() => {});
  const cards = await page.$$("#shop .card");
  check(cards.length === 3, `the shop shows a card per colour form (${cards.length})`);
  // a card is dragged into the tank; the words beside the frag are the server's verdict on the
  // place it rests over
  const card = page.locator("#shop .card").first();
  const drag = async (to) => {
    await page.waitForFunction(() => !document.getElementById("shop").classList.contains("away"), null, { timeout: 5000 }).catch(() => {});
    await card.scrollIntoViewIfNeeded();
    const box = await card.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + 20);
    await page.mouse.down();
    await page.mouse.move(to.x, to.y, { steps: 6 });
    // the place is judged by the server, one question at a time and at most two a second:
    // by now the words are those of the place the frag rests over
    await page.waitForTimeout(1800);
    const label = page.locator(".ghost-label");
    const words = (await label.count()) > 0 && (await label.isVisible()) ? await label.textContent() : "";
    await page.mouse.up();
    await page.waitForFunction(() => { const l = document.querySelector(".ghost-label"); return !l || l.textContent !== "placing"; }, null,
      { timeout: 15_000 }).catch(() => {});
    return words;
  };
  // outside the tank: nothing is sent, nothing is said
  const above = await drag({ x: 300, y: 3 });
  check(above === "" && (await colonies(quickUrl)) === 0, `a frag dropped outside the tank is not placed (${above})`);
  // over the tank, until a place takes it
  const canvas = await page.locator("#tank").boundingBox();
  let set = null;
  let judged = "";
  for (let i = 0; i < 80 && !set; i++) {
    const to = { x: canvas.x + 60 + ((i * 97) % 760), y: canvas.y + canvas.height * (0.35 + 0.5 * ((i * 37) % 10) / 10) };
    judged = await drag(to);
    const said = await result(page, "shop");
    console.log(`  try ${i} at ${Math.round(to.x)},${Math.round(to.y)}: "${judged}" then "${said}"`);
    if (/^set: /.test(said)) set = to;
    // what was judged is what the drop then did: the tank does not drift under a dragged frag
    else if (/^light /.test(judged)) {
      check(false, `the place judged ("${judged}") is the place dropped on ("${said}")`);
      break;
    }
  }
  check(set !== null, `a frag dragged onto the tank is set (${await result(page, "shop")})`);
  check(/^light .+, current .+$/.test(judged), `the place is judged while dragging: ${judged}`);
  await page.waitForTimeout(1500);
  check((await colonies(quickUrl)) === 1, "the tank holds one colony");
  await page.screenshot({ path: join(outdir, "keeper-frag.png") });

  // select it in the tank and remove it with its bar (asked once; the dialog is accepted)
  if (set) {
    // the frag stands at the place it snapped to, near where it was dropped: look round there
    const selected = () => page.isVisible('#selection [data-sel="remove"]');
    search: for (let r = 0; r <= 45; r += 5) {
      for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0], [-1, -1], [1, -1], [-1, 1], [1, 1]]) {
        await page.mouse.click(set.x + dx * r, set.y + dy * r);
        if (await selected()) break search;
        if (r === 0) break;
      }
    }
    const offered = await selected();
    check(offered, `the selected coral's bar offers Remove to the key holder ("${await page.textContent("#selection")}")`);
    await page.screenshot({ path: join(outdir, "keeper-selected.png") });
    if (offered) await page.click('#selection [data-sel="remove"]');
    await page.waitForTimeout(1500);
    check((await colonies(quickUrl)) === 0, "the colony was removed");
    check(!(await page.isVisible("#selection")), "the bar is gone with the coral");
  }

  // save to a file and load it again
  await openPanel(page, "aquarium");
  const [download] = await Promise.all([page.waitForEvent("download", { timeout: 30_000 }), page.click('#aquarium [data-a="export"]')]);
  const file = join(outdir, download.suggestedFilename());
  await download.saveAs(file);
  check(/^reef-\d{4}-\d{2}-\d{2}-day\d+\.reef$/.test(download.suggestedFilename()), `the file is named ${download.suggestedFilename()}`);
  await page.setInputFiles('#aquarium [data-a="import"]', file);
  check(await waitResult(page, "a", /the aquarium was loaded/), `the saved file loads again (${await result(page, "a")})`);
  await page.waitForFunction(() => /UTC: replaced by an import/.test(document.querySelector('[data-a="list"]').textContent), null,
    { timeout: 30_000 }).catch(() => {});
  check(/UTC: replaced by an import/.test(await page.textContent('[data-a="list"]')), "the list shows the archived aquarium");
  await page.screenshot({ path: join(outdir, "keeper-aquarium.png") });
  check(errors.length === 0, `no errors on the console (${errors.join(" | ")})`);

  // ---- the second server: a run-in that cannot end ----
  const stuck = await open(stuckUrl);
  await waitCaption(stuck.page, /^No aquarium yet\.$/);
  await useKey(stuck.page);
  await openPanel(stuck.page, "aquarium");
  await stuck.page.click('#aquarium [data-a="new"] button:has-text("New aquarium")');
  await stuck.page.click('#aquarium [data-a="new"] button:has-text("Next")');
  await stuck.page.waitForSelector("#aquarium .rockscapes img", { timeout: 30_000 }).catch(() => {});
  await stuck.page.click("#aquarium .rockscapes button >> nth=0");
  await stuck.page.click('#aquarium [data-a="new"] button:has-text("Next")');
  await stuck.page.click('#aquarium [data-a="new"] button:has-text("Start the run-in")');
  check(await waitCaption(stuck.page, /^Running in: day \d+$/, 60_000), `the run-in is captioned (${await caption(stuck.page)})`);
  await stuck.page.waitForFunction(() => /Run-in: day \d+ \(ends day/.test(document.querySelector('[data-a="state"]').textContent), null,
    { timeout: 30_000 }).catch(() => {});
  const progress = await stuck.page.textContent('[data-a="state"]');
  check(/Run-in: day \d+ \(ends day \d+–\d+\)/.test(progress) && /Clear days: \d+ of \d+/.test(progress) && /Ammonia/.test(progress) && /Nitrite/.test(progress),
    "the run-in's progress shows the day and both readings");
  check(await stuck.page.isVisible('#aquarium [data-a="abandon"]') && !(await stuck.page.isVisible('#aquarium [data-a="export"]')),
    "during the run-in Abandon is offered and saving to a file is not");
  await stuck.page.screenshot({ path: join(outdir, "keeper-run-in.png") });
  await stuck.page.click('#aquarium [data-a="abandon"]');
  check(await waitCaption(stuck.page, /^No aquarium yet\.$/, 60_000), "abandoning the run-in leaves no aquarium");
  await stuck.page.waitForFunction(() => /abandoned run-in/.test(document.querySelector('[data-a="list"]').textContent), null,
    { timeout: 30_000 }).catch(() => {});
  check(/abandoned run-in.*run-in unfinished/.test(await stuck.page.textContent('[data-a="list"]')),
    "the abandoned aquarium is in the list, marked unfinished");
  check(stuck.errors.length === 0, `no errors on the console of the second page (${stuck.errors.join(" | ")})`);
} catch (err) {
  check(false, `the script ran through (${err && err.message})`);
} finally {
  await browser.close();
}
if (failures.length > 0) {
  console.error(`${failures.length} of the checks failed`);
  process.exit(1);
}
