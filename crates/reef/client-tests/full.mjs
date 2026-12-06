// A full server in a real browser (Playwright, Chromium).
//
//   node full.mjs <url> <outdir>
//
// The server at <url> has one seat. The first page takes it and goes live; the second says
// that the tank has all the viewers it can take and when it tries again, and does not go
// live. Saves `full.png` of the second page. Exits 1 on a failed check.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

// Playwright is installed globally; `require` finds it through NODE_PATH, `import` would not.
const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [url, outdir] = process.argv.slice(2);
// REEF_CHROMIUM: a Chromium to use in place of the one Playwright installs.
const browser = await chromium.launch(process.env.REEF_CHROMIUM ? { executablePath: process.env.REEF_CHROMIUM } : {});
let failed = false;
try {
  const first = await browser.newPage();
  await first.goto(url);
  await first.waitForFunction(() => document.getElementById("status").textContent === "", null, { timeout: 60_000 });
  const second = await browser.newPage();
  await second.goto(url);
  const said = await second
    .waitForFunction(() => /all the viewers it can take; trying again in \d+ s/.test(document.getElementById("status").textContent),
      null, { timeout: 30_000 })
    .catch(() => null);
  const status = await second.textContent("#status");
  console.log(`the second page says: ${status}`);
  if (said === null) {
    console.error("FAILED: the second page does not say that the server is full");
    failed = true;
  }
  mkdirSync(outdir, { recursive: true });
  await second.screenshot({ path: join(outdir, "full.png") });
} finally {
  await browser.close();
}
if (failed) process.exit(1);
