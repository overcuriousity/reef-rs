// Screenshots of the served tank: the whole tank, then zoomed 4x on the rock with most copepods.
// node shot.cjs <prefix>
const { chromium } = require("playwright");
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 });
  const errs = [];
  p.on("pageerror", (e) => errs.push(String(e)));
  p.on("console", (m) => { if (m.type() === "error") errs.push(m.text()); });
  await p.goto("http://127.0.0.1:53712/");
  await p.waitForTimeout(8000);
  await p.screenshot({ path: process.argv[2] + "-zoom1.png" });
  const c = await p.$("canvas");
  const data = await c.evaluate((e) => ({ ...e.dataset }));
  // the cell with the most heads, from the animals layer
  const layer = await (await fetch("http://127.0.0.1:53712/api/layer/animals")).json();
  const heads = layer.species[0].heads;
  let best = 0;
  for (let i = 0; i < heads.length; i++) if (heads[i] > heads[best]) best = i;
  const cx = best % layer.w, cy = Math.floor(best / layer.w);
  // the tank's picture on the canvas, CSS pixels (device pixel ratio 1)
  const scale = Number(data.scale), left = Number(data.tankLeft), top = Number(data.tankTop);
  const x = left + scale * (cx + 0.5) * 4 - Number(data.pan) * scale, y = top + scale * (cy + 0.5) * 4;
  await p.mouse.move(x, y);
  for (let i = 0; i < 3; i++) { await p.mouse.wheel(0, -120); await p.waitForTimeout(400); }
  await p.waitForTimeout(2000);
  await p.screenshot({ path: process.argv[2] + "-zoom4.png" });
  console.log(JSON.stringify({ data, best: [cx, cy, heads[best]], at: [x, y], night: data.night }));
  console.log("errors:", errs.slice(0, 8));
  await b.close();
})();
