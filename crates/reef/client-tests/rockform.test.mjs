// The rock's form and shade: rockform.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { bodyOf } from "../client/js/body.js";
import { formOf } from "../client/js/rockform.js";

// The rock layer's pixels per cell on the reference grid (4 art pixels × its depth's scale).
const PPC = 4 * (1 - 0.14 * 0.55);
import { ROCK_SHADE_WINDOW } from "../client/js/palette.js";
const OPTS = { seed: 7, pxPerCell: PPC, window: ROCK_SHADE_WINDOW, steps: 0, strength: 1 };

function maskOf(cw, ch, solid) {
  const m = new Uint8Array(cw * ch);
  for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) m[y * cw + x] = solid(x, y) ? 1 : 0;
  return m;
}
const bodyFor = (m, cw, ch) => bodyOf(m, cw, ch, PPC, { seed: 7, below: 0 });

// An irregular lump of 30 × 24 cells, floating (nothing below), with a notch from the top.
const LUMP = [30, 24, (x, y) => ((x - 15) / 12) ** 2 + ((y - 12) / 9) ** 2 < 1 && !(Math.abs(x - 15) < 2 && y < 7)];

function meanWhere(f, body, pick) {
  let s = 0, n = 0;
  for (let y = 0; y < body.h; y++) for (let x = 0; x < body.w; x++) {
    const o = y * body.w + x;
    if (body.inside[o] && pick(x, y, o)) { s += f[o]; n++; }
  }
  return n ? s / n : NaN;
}

test("the_shade_averages_one_over_every_window", () => {
  // a wide body, so that windows as wide as the shade's fit inside it
  const [cw, ch] = [80, 40];
  const solid = (x, y) => x > 2 && x < 77 && y > 2 && y < 37 && Math.sin(x / 6) + Math.cos(y / 5) > -1.2;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, OPTS);
  const win = Math.round(ROCK_SHADE_WINDOW * PPC);
  let checked = 0;
  for (let y0 = 0; y0 + win <= body.h; y0 += win) for (let x0 = 0; x0 + win <= body.w; x0 += win) {
    let n = 0;
    for (let y = y0; y < y0 + win; y++) for (let x = x0; x < x0 + win; x++) n += body.inside[y * body.w + x];
    if (n < win * win) continue; // windows inside the body: at the outline the form darkens on purpose
    const m = meanWhere(f.shade, body, (x, y) => x >= x0 && x < x0 + win && y >= y0 && y < y0 + win);
    assert.ok(Math.abs(m - 1) < 0.15, `window at ${x0}, ${y0}: mean ${m}`);
    checked++;
  }
  assert.ok(checked >= 2, `${checked} windows`);
  assert.ok(Math.abs(meanWhere(f.shade, body, () => true) - 1) < 0.03);
});

test("tops_are_lighter_than_undersides", () => {
  // between one and two cells in from the outline above against the same band below (the
  // outermost cell is the rim's, darker on both; and the shade averages 1 over ROCK_SHADE_WINDOW
  // cells, so the whole rock's top and underside differ by the simulated light, not by this)
  const [cw, ch, solid] = LUMP;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, OPTS);
  const { w, h, inside } = body;
  const band = (dir) => {
    let s = 0, n = 0;
    for (let x = 0; x < w; x++) {
      let y = dir > 0 ? 0 : h - 1;
      while (y >= 0 && y < h && !inside[y * w + x]) y += dir;
      for (let k = Math.round(PPC); k < Math.round(2 * PPC); k++) {
        const yy = y + dir * k;
        if (yy < 0 || yy >= h || !inside[yy * w + x]) break;
        s += f.shade[yy * w + x];
        n++;
      }
    }
    return s / n;
  };
  const top = band(1), bottom = band(-1);
  assert.ok(top > bottom * 1.08, `top ${top}, bottom ${bottom}`);
});

test("a_crevice_is_darker_than_the_faces_around_it", () => {
  // two round lumps overlapping deeply: the fold between them, in its middle, is a crevice,
  // darker than the faces two to three cells to either side
  const [cw, ch] = [40, 24];
  const solid = (x, y) => (x - 13) ** 2 + (y - 12) ** 2 < 81 || (x - 26) ** 2 + (y - 12) ** 2 < 81;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, OPTS);
  const at = (cx) => meanWhere(f.shade, body, (x, y) => Math.abs(x + 0.5 - cx * PPC) < PPC && Math.abs(y + 0.5 - 12 * PPC) < PPC);
  const sides = (at(16) + at(23)) / 2;
  assert.ok(at(19.5) < 0.95 * sides, `fold ${at(19.5)}, its sides ${sides}`);
});

test("the_shade_takes_at_most_steps_levels", () => {
  const [cw, ch, solid] = LUMP;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, { ...OPTS, steps: 6 });
  const levels = new Set();
  for (let o = 0; o < body.inside.length; o++) if (body.inside[o]) levels.add(f.shade[o]);
  assert.ok(levels.size <= 6 && levels.size >= 4, `${levels.size} levels`);
  // dithering keeps the mean
  assert.ok(Math.abs(meanWhere(f.shade, body, () => true) - 1) < 0.03);
});

test("the_shade_is_nothing_outside_the_body", () => {
  const [cw, ch, solid] = LUMP;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, { ...OPTS, steps: 6 });
  for (let o = 0; o < body.inside.length; o++) if (!body.inside[o]) assert.equal(f.shade[o], 0);
});

test("a_hole_changes_the_shade_only_near_it", () => {
  const [cw, ch] = [36, 30];
  const blockMask = maskOf(cw, ch, (x, y) => x >= 3 && x < 33 && y >= 3 && y < 27);
  const holedMask = maskOf(cw, ch, (x, y) => x >= 3 && x < 33 && y >= 3 && y < 27 && !(x >= 16 && x < 20 && y >= 13 && y < 17));
  const a = formOf(bodyFor(blockMask, cw, ch), OPTS);
  const bodyB = bodyFor(holedMask, cw, ch);
  const b = formOf(bodyB, OPTS);
  // pixels at least four cells from the hole are shaded as without it
  let diff = 0, n = 0;
  for (let y = 0; y < bodyB.h; y++) for (let x = 0; x < bodyB.w; x++) {
    const o = y * bodyB.w + x;
    if (!bodyB.inside[o]) continue;
    const dx = Math.max(16 * PPC - x, 0, x - 20 * PPC), dy = Math.max(13 * PPC - y, 0, y - 17 * PPC);
    if (Math.hypot(dx, dy) < 4 * PPC) continue;
    diff += Math.abs(a.shade[o] - b.shade[o]);
    n++;
  }
  assert.ok(n > 0 && diff / n < 0.03, `mean difference ${diff / n}`);
  // and right around the hole (within a cell of it) nothing is darkened through it on average
  let holed = 0, filled = 0;
  for (let y = 0; y < bodyB.h; y++) for (let x = 0; x < bodyB.w; x++) {
    const o = y * bodyB.w + x;
    if (!bodyB.inside[o]) continue;
    const dx = Math.max(16 * PPC - x, 0, x - 20 * PPC), dy = Math.max(13 * PPC - y, 0, y - 17 * PPC);
    const dd = Math.hypot(dx, dy);
    if (dd === 0 || dd > PPC) continue;
    holed += b.shade[o];
    filled += a.shade[o];
  }
  assert.ok(filled > 0 && holed / filled > 0.97, `around the hole ${holed / filled} of the shade without it`);
});

test("a_one_cell_bridge_is_shaded_not_lost", () => {
  const [cw, ch] = [40, 20];
  const solid = (x, y) => (x - 8) ** 2 + (y - 10) ** 2 < 36 || (x - 31) ** 2 + (y - 10) ** 2 < 36 || (y === 10 && x >= 8 && x <= 31);
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const f = formOf(body, { ...OPTS, steps: 6 });
  let n = 0;
  for (let y = 0; y < body.h; y++) for (let x = Math.ceil(17 * PPC); x < 22 * PPC; x++) {
    const o = y * body.w + x;
    if (!body.inside[o]) continue;
    assert.ok(f.shade[o] > 0.3, `bridge pixel ${x}, ${y}: ${f.shade[o]}`);
    n++;
  }
  assert.ok(n > 0, "the bridge is drawn");
});

test("the_form_is_the_same_for_the_same_seed", () => {
  const [cw, ch, solid] = LUMP;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  assert.deepEqual(formOf(body, OPTS).shade, formOf(body, OPTS).shade);
  assert.notDeepEqual(formOf(body, OPTS).shade, formOf(body, { ...OPTS, seed: 8 }).shade);
});

test("forming_the_longest_tank_takes_under_half_a_second", () => {
  const [cw, ch] = [417, 90];
  const solid = (x, y) => y > 30 && Math.sin(x / 9) + Math.cos(y / 7) + Math.sin((x + y) / 13) > 0.3;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const t0 = performance.now();
  formOf(body, { ...OPTS, steps: 6 });
  const ms = performance.now() - t0;
  assert.ok(ms < 500, `${ms} ms`);
});

test("rock_at_the_pictures_top_edge_gets_no_bright_line", () => {
  // a block running out of the picture's top: the rock goes on above, so its first row is shaded
  // like the rows below it
  const [cw, ch] = [30, 20];
  const body = bodyFor(maskOf(cw, ch, (x, y) => x >= 5 && x < 25 && y < 15), cw, ch);
  const f = formOf(body, OPTS);
  const row = (y) => meanWhere(f.shade, body, (x, yy) => yy === y);
  const below = (row(1) + row(2) + row(3)) / 3;
  assert.ok(row(0) < below * 1.1, `top row ${row(0)}, the rows below ${below}`);
});

test("the_finished_shade_averages_one_over_the_body", () => {
  // the floor and the finish's clamp give their light back
  const [cw, ch, solid] = LUMP;
  const body = bodyFor(maskOf(cw, ch, solid), cw, ch);
  const m = meanWhere(formOf(body, { ...OPTS, steps: 6 }).shade, body, () => true);
  assert.ok(Math.abs(m - 1) < 0.005, `${m}`);
});
