// node shot.cjs URL OUT [ext|-] [x y wheelSteps] : a screenshot of the page; with ext (0..1) the picture is
// drawn as if every polyp were that far out (the picture only; the tank is not touched); with x y
// (page pixels) the view is zoomed there by wheelSteps notches first.
const { chromium } = require("playwright");
const [url, out, ext = "-", x, y, steps = "3"] = process.argv.slice(2);
(async () => {
  const b = await chromium.launch({ executablePath: "/usr/bin/chromium", args: ["--no-sandbox"] });
  const p = await b.newPage({ viewport: { width: 1600, height: 900 } });
  const errs = [];
  p.on("pageerror", e => errs.push(String(e)));
  p.on("console", m => { if (m.type() === "error") errs.push(m.text()); });
  if (ext !== "-") await p.route("**/js/coralscene.js", async (route) => {
    const r = await route.fetch();
    let body = await r.text();
    const at = "this.state = state;";
    if (!body.includes(at)) throw new Error("coralscene.js: no place to force the extension");
    body = body.replace(at, `this.state = state; if (state && state.ext) state.ext = Float32Array.from(state.ext, () => ${Number(ext)});`);
    await route.fulfill({ response: r, body, headers: { ...r.headers(), "content-type": "text/javascript" } });
  });
  // LOCAL_JS=1: the client's scripts straight from the checkout, without a rebuild of the server
  if (process.env.LOCAL_JS) await p.route("**/js/*.js", async (route) => {
    const name = new URL(route.request().url()).pathname.split("/").pop();
    let body = require("fs").readFileSync("/home/svc-reef/reef-rs/crates/reef/client/js/" + name, "utf8");
    if (name === "coralscene.js" && ext !== "-") body = body.replace("this.state = state;", `this.state = state; if (state && state.ext) state.ext = Float32Array.from(state.ext, () => ${Number(ext)});`);
    await route.fulfill({ status: 200, body, headers: { "content-type": "text/javascript", "cache-control": "no-store" } });
  });
  await p.goto(url);
  await p.waitForTimeout(6000);
  if (x !== undefined) {
    await p.mouse.move(Number(x), Number(y));
    for (let i = 0; i < Number(steps); i++) { await p.mouse.wheel(0, -120); await p.waitForTimeout(300); }
    await p.waitForTimeout(1500);
  }
  if (process.env.CLIP) { const [cx, cy, cw, ch] = process.env.CLIP.split(",").map(Number); await p.screenshot({ path: out, clip: { x: cx, y: cy, width: cw, height: ch } }); } else await p.screenshot({ path: out });
  const c = await p.$("canvas");
  console.log(JSON.stringify(await c.evaluate(e => ({ ...e.dataset }))));
  console.log("errors:", errs.slice(0, 8));
  await b.close();
})();
