// Drags a shop card (CARD, the first by default) onto the middle of the largest rock face drawn
// right of picture column MIN_PX in a real Chromium, takes screenshots of the frag being placed
// and of the place after, and prints the label and the colonies before and after (api/state can
// lag a few seconds behind). Usage: node drag.cjs URL KEY OUTPREFIX [MIN_PX] [CARD]
const { chromium } = require("playwright");
const [url, key, out, minPx = "0", cardN = "0"] = process.argv.slice(2);
const colonies = async () => ((await (await fetch(new URL("api/state", url))).json()).colonies || []).length;
(async () => {
  const b = await chromium.launch({ executablePath: "/usr/lib64/ungoogled-chromium/chromium-browser" });
  const p = await b.newPage({ viewport: { width: 1600, height: 900 } });
  const errs = [];
  p.on("pageerror", (e) => errs.push(String(e)));
  p.on("console", (m) => { if (m.type() === "error" || m.type() === "warning") errs.push(m.text()); });
  // the page's module scope, reachable for this check only
  await p.route("**/js/main.js", async (route) => {
    const r = await route.fetch();
    const body = (await r.text()) + "\nwindow.__reef = { get shown() { return shown; }, view, shop };\n";
    await route.fulfill({ response: r, body, headers: { ...r.headers(), "content-type": "text/javascript" } });
  });
  await p.goto(url);
  await p.waitForFunction(() => window.__reef && window.__reef.shown && window.__reef.view.layout, null, { timeout: 30000 });
  await p.waitForTimeout(3000);
  // the lamp on, so the picture can be seen
  await fetch(new URL("api/command", url), { method: "POST", headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
    body: JSON.stringify({ SetSchedule: { points: [[0, [1, 1, 1, 1]]] } }) }).catch(() => {});
  // the key
  const open = async (name) => { await p.mouse.move(400, 300); await p.mouse.move(404, 304); await p.click(`#menu button[data-panel="${name}"]`); };
  await open("controls");
  await p.fill('#controls [data-c="key"]', key);
  await p.press('#controls [data-c="key"]', "Enter");
  await p.waitForTimeout(1500);
  await open("shop");
  await p.waitForSelector("#shop .card.draggable", { timeout: 20000 });
  // the middle of the largest rock face: the rockface pixel farthest from anything else
  const target = await p.evaluate((MINPX) => {
    const { shown, view } = window.__reef;
    const s = shown.scene;
    const { scale, tankLeft, tankTop, viewW } = view.layout;
    const dpr = view.dpr;
    const off = view.pan.offset, offY = view.pan.offsetY;
    let best = null, bestR = -1;
    for (let py = 0; py < s.height; py += 2) for (let px = Math.max(off, MINPX); px < off + viewW; px += 2) {
      if (s.faceAt(px, py) !== "rockface") continue;
      let r = 1;
      for (; r < 60; r++) {
        const ok = [[r, 0], [-r, 0], [0, r], [0, -r], [r, r], [-r, -r], [r, -r], [-r, r]].every(([dx, dy]) => s.faceAt(px + dx, py + dy) === "rockface");
        if (!ok) break;
      }
      if (r > bestR) { bestR = r; best = [px, py]; }
    }
    const [px, py] = best;
    return { px, py, r: bestR, x: (tankLeft + (px - off) * scale) / dpr, y: (tankTop + (py - offY) * scale) / dpr };
  }, Number(minPx));
  console.log("target", JSON.stringify(target));
  const before = await colonies();
  const card = p.locator("#shop .card.draggable").nth(Number(cardN));
  const box = await card.boundingBox();
  await p.mouse.move(box.x + box.width / 2, box.y + 30);
  await p.mouse.down();
  await p.mouse.move(target.x, target.y, { steps: 12 });
  await p.waitForTimeout(2000);
  const label = await p.textContent(".ghost-label").catch(() => null);
  const away = await p.evaluate(() => document.getElementById("shop").classList.contains("away"));
  await p.screenshot({ path: `${out}-ghost.png` });
  await p.screenshot({ path: `${out}-ghost-zoom.png`, clip: { x: target.x - 160, y: target.y - 120, width: 320, height: 240 } });
  await p.mouse.up();
  await p.waitForTimeout(2500);
  const after = await colonies();
  const result = await p.textContent('[data-shop="result"]');
  await p.screenshot({ path: `${out}-placed.png`, clip: { x: target.x - 160, y: target.y - 120, width: 320, height: 240 } });
  const state = await (await fetch(new URL("api/state", url))).json();
  const last = (state.colonies || []).slice(-1)[0];
  console.log(JSON.stringify({ label, away, before, after, result, last }));
  console.log("errors:", errs.slice(0, 8));
  await b.close();
})();
