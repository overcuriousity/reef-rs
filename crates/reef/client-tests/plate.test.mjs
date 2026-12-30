// The plating coral's look: plate.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { plateBody } from "../client/js/plate.js";

// Two tiers 15 and 9 cells long on a stem, in a mask of 25 x 16 cells, 2 pixels a cell.
const CW = 25, CH = 16;
function tiers() {
  const mask = new Uint8Array(CW * CH);
  for (let x = 5; x < 20; x++) mask[10 * CW + x] = 1;
  for (let x = 8; x < 17; x++) mask[4 * CW + x] = 1;
  for (let y = 4; y < 14; y++) mask[y * CW + 12] = 1;
  return mask;
}
const tall = (b, x) => { let n = 0; for (let y = 0; y < b.h; y++) n += b.inside[y * b.w + x]; return n; };

test("a_plate_is_a_shelf_widest_in_its_middle", () => {
  const mask = new Uint8Array(CW * CH);
  for (let x = 3; x < 22; x++) mask[8 * CW + x] = 1;
  const b = plateBody(mask, CW, CH, 2);
  assert.ok(tall(b, 24) >= 8, `${tall(b, 24)} pixels in the middle`);
  assert.ok(tall(b, 7) < tall(b, 24), "narrower at its margin");
  assert.equal(tall(b, 1), 0);
});

test("every_cell_of_a_plate_is_drawn_and_its_pixels_come_from_its_cells", () => {
  const mask = tiers(), b = plateBody(mask, CW, CH, 2);
  for (let y = 0; y < CH; y++) for (let x = 0; x < CW; x++) {
    if (!mask[y * CW + x]) continue;
    let hit = false;
    for (let j = -1; j <= 2; j++) for (let i = -1; i <= 2; i++) if (b.inside[(2 * y + j) * b.w + 2 * x + i]) hit = true;
    assert.ok(hit, `cell ${x}, ${y}`);
  }
  for (let o = 0; o < b.inside.length; o++) {
    if (!b.inside[o]) continue;
    const x = Math.floor((b.source[o] % b.w) / 2), y = Math.floor(Math.floor(b.source[o] / b.w) / 2);
    let near = false;
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) if (mask[(y + j) * CW + x + i]) near = true;
    assert.ok(near, `pixel ${o} is lit by a cell of the colony`);
  }
});

test("a_plates_brightness_averages_one", () => {
  const b = plateBody(tiers(), CW, CH, 2);
  let sum = 0, n = 0;
  for (let o = 0; o < b.inside.length; o++) if (b.inside[o]) { sum += b.factor[o]; n++; }
  assert.ok(Math.abs(sum / n - 1) < 1e-4, `${sum / n}`);
});

test("an_upper_tier_shades_the_one_below", () => {
  const mean = (mask) => {
    const b = plateBody(mask, CW, CH, 2, { living: false });
    // under the upper tier's front edge against the same tier's open end
    let under = 0, open = 0;
    for (let y = 19; y < 22; y++) { under += b.factor[y * b.w + 21]; open += b.factor[y * b.w + 34]; }
    return under / open;
  };
  const close = new Uint8Array(CW * CH);
  for (let x = 2; x < 23; x++) close[10 * CW + x] = 1;
  for (let x = 6; x < 15; x++) close[7 * CW + x] = 1;
  const alone = new Uint8Array(CW * CH);
  for (let x = 2; x < 23; x++) alone[10 * CW + x] = 1;
  assert.ok(mean(close) < 0.9 * mean(alone), `${mean(close)} against ${mean(alone)}`);
});
