const { chromium } = require("playwright");
(async () => {
  const b = await chromium.launch({ executablePath: "/usr/lib64/ungoogled-chromium/chromium-browser" });
  const p = await b.newPage({ viewport: { width: 1600, height: 900 } });
  const errs = [];
  p.on("pageerror", e => errs.push(String(e)));
  p.on("console", m => { if (m.type() === "error") errs.push(m.text()); });
  await p.goto("http://127.0.0.1:53712/");
  await p.waitForTimeout(6000);
  await p.screenshot({ path: process.argv[2] + "-full.png" });
  const c = await p.$("canvas");
  const box = await c.boundingBox();
  console.log(JSON.stringify({ box, data: await c.evaluate(e => ({...e.dataset})) }));
  // zoom in on the corals: fine (326,47) of 432x180 -> share of the tank
  const x = box.x + box.width * (322 / 432), y = box.y + box.height * (55 / 180);
  await p.mouse.move(x, y);
  for (let i = 0; i < 3; i++) { await p.mouse.wheel(0, -120); await p.waitForTimeout(300); }
  await p.waitForTimeout(1500);
  await p.screenshot({ path: process.argv[2] + "-zoom.png" });
  console.log("errors:", errs.slice(0, 8));
  await b.close();
})();
