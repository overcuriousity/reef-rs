// A body from a mask of cells (body.js): the rounded outline, the height, the shade, and the
// sampling of per-cell quantities.
import { test } from "node:test";
import assert from "node:assert/strict";

import { bodyOf, shadeOf, sampleCells } from "../client/js/body.js";

// A mask of `cw` x `ch` cells, solid where `f(i, j)` is true.
function maskOf(cw, ch, f) {
  const m = new Uint8Array(cw * ch);
  for (let j = 0; j < ch; j++) for (let i = 0; i < cw; i++) m[j * cw + i] = f(i, j) ? 1 : 0;
  return m;
}

// A lumpy mask with holes and thin parts, the same every run.
function lumpy(cw, ch) {
  const blobs = [[8, 10, 5], [16, 12, 4], [24, 9, 3.5], [12, 4, 2.5], [28, 14, 2]];
  return maskOf(cw, ch, (i, j) => {
    let f = 0;
    for (const [a, b, r] of blobs) f += Math.exp(-((i + 0.5 - a) ** 2 + (j + 0.5 - b) ** 2) / (r * r));
    f += 0.15 * Math.sin(i * 1.7) * Math.sin(j * 1.3);
    return f > 0.5;
  });
}

// The distance (in cells) from the point (u, v) to the nearest cell whose solidity is `want`,
// with the grid's outside counted as the body does: empty at the sides and the top, `below`
// beneath the bottom. Looks two cells around, which is enough for distances up to a cell.
function distTo(mask, cw, ch, below, u, v, want) {
  let best = Infinity;
  const i0 = Math.floor(u), j0 = Math.floor(v);
  for (let j = j0 - 2; j <= j0 + 2; j++) for (let i = i0 - 2; i <= i0 + 2; i++) {
    const solid = i < 0 || i >= cw || j < 0 ? 0 : j >= ch ? below : mask[j * cw + i];
    if (solid !== want) continue;
    const dx = Math.max(i - u, 0, u - i - 1), dy = Math.max(j - v, 0, v - j - 1);
    best = Math.min(best, Math.hypot(dx, dy));
  }
  return best;
}

const noNaN = (arr) => arr.every((v) => Number.isFinite(v));

test("no_stair_remains", () => {
  // A diagonal staircase of cells: solid on and below the diagonal (y grows downward).
  const cw = 24, ch = 24, px = 4;
  const mask = maskOf(cw, ch, (i, j) => j >= i);
  const b = bodyOf(mask, cw, ch, px);
  const at = (x, y) => (x < 0 || y < 0 || x >= b.w || y >= b.h ? 0 : b.inside[y * b.w + x]);
  const limit = px / 2 + 1, lo = 4 * px, hi = (cw - 4) * px;
  let checked = 0;
  // Along each row, runs of inside pixels with an outside pixel above (a level edge); along
  // each column, runs of inside pixels with an outside pixel to the right (an upright edge).
  for (let y = lo; y < hi; y++) {
    let run = 0;
    for (let x = lo; x < hi; x++) {
      if (at(x, y) && !at(x, y - 1)) { run++; checked++; assert.ok(run <= limit, `a level run of ${run} at ${x}, ${y}`); } else run = 0;
    }
  }
  for (let x = lo; x < hi; x++) {
    let run = 0;
    for (let y = lo; y < hi; y++) {
      if (at(x, y) && !at(x + 1, y)) { run++; assert.ok(run <= limit, `an upright run of ${run} at ${x}, ${y}`); } else run = 0;
    }
  }
  assert.ok(checked > 40, "the outline was found");
  // The staircase drawn cell by cell would fail: the check itself is sharp.
  const blocky = (x, y) => (x < 0 || y < 0 ? 0 : mask[Math.floor(y / px) * cw + Math.floor(x / px)]);
  let longest = 0;
  for (let y = lo; y < hi; y++) {
    let run = 0;
    for (let x = lo; x < hi; x++) { run = blocky(x, y) && !blocky(x, y - 1) ? run + 1 : 0; longest = Math.max(longest, run); }
  }
  assert.ok(longest > limit);
});

test("the_outline_is_within_half_a_cell", () => {
  const cw = 34, ch = 20;
  const mask = lumpy(cw, ch);
  for (const px of [4, 2.5, 2]) {
    for (const below of [0, 1]) {
      const b = bodyOf(mask, cw, ch, px, { below, seed: 7 });
      const sx = cw / b.w, sy = ch / b.h;
      let deep = 0;
      for (let y = 0; y < b.h; y++) for (let x = 0; x < b.w; x++) {
        const u = (x + 0.5) * sx, v = (y + 0.5) * sy;
        const ins = b.inside[y * b.w + x];
        if (ins) assert.ok(distTo(mask, cw, ch, below, u, v, 1) <= 0.5 + 1e-9, `pixel ${x}, ${y} at ${px} px is too far out`);
        if (distTo(mask, cw, ch, below, u, v, 0) > 0.5) { deep++; assert.ok(ins, `pixel ${x}, ${y} at ${px} px is deep inside but not inside`); }
      }
      assert.ok(deep > 100);
    }
  }
});

test("a_hole_stays_open", () => {
  const cw = 12, ch = 12, px = 4;
  const mask = maskOf(cw, ch, (i, j) => !((i === 5 || i === 6) && (j === 5 || j === 6)));
  const b = bodyOf(mask, cw, ch, px);
  // the hole's centre is the corner shared by its four cells, at pixel 24
  for (const [x, y] of [[23, 23], [24, 23], [23, 24], [24, 24]]) assert.equal(b.inside[y * b.w + x], 0, `pixel ${x}, ${y}`);
  // and the rock around it is there
  assert.equal(b.inside[24 * b.w + 12], 1);
});

test("a_one_cell_bridge_is_kept", () => {
  // two 5 x 5 blocks, joined by a straight bridge one cell thick and six cells long
  const cw = 20, ch = 9;
  const mask = maskOf(cw, ch, (i, j) => (j >= 2 && j < 7 && (i < 5 || (i >= 11 && i < 16))) || (j === 4 && i >= 5 && i < 11));
  for (const px of [4, 2, 1.5]) {
    const b = bodyOf(mask, cw, ch, px, { below: 0 });
    const seen = new Uint8Array(b.w * b.h);
    const start = Math.floor(4.5 * px) * b.w + Math.floor(2.5 * px), goal = Math.floor(4.5 * px) * b.w + Math.floor(13.5 * px);
    assert.equal(b.inside[start], 1);
    const stack = [start];
    seen[start] = 1;
    while (stack.length) {
      const o = stack.pop(), x = o % b.w, y = (o - x) / b.w;
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const xx = x + dx, yy = y + dy, oo = yy * b.w + xx;
        if (xx < 0 || yy < 0 || xx >= b.w || yy >= b.h || seen[oo] || !b.inside[oo]) continue;
        seen[oo] = 1;
        stack.push(oo);
      }
    }
    assert.equal(seen[goal], 1, `the bridge is broken at ${px} px per cell`);
  }
});

test("thick_parts_bulge", () => {
  const cw = 20, ch = 20, px = 4;
  const mask = maskOf(cw, ch, (i, j) => i >= 5 && i < 15 && j >= 5 && j < 15);
  const b = bodyOf(mask, cw, ch, px, { below: 0, rough: 0 });
  const mid = 10 * px, near = 5 * px + 1;
  assert.equal(b.inside[mid * b.w + near], 1);
  assert.ok(b.height[mid * b.w + mid] > b.height[mid * b.w + near] + 0.3, `${b.height[mid * b.w + mid]} against ${b.height[mid * b.w + near]}`);
});

test("the_shade_averages_one", () => {
  const cw = 34, ch = 20;
  for (const strength of [1, 0.5]) {
    const b = bodyOf(lumpy(cw, ch), cw, ch, 4, { seed: 3 });
    const s = shadeOf(b, { strength });
    let sum = 0, n = 0;
    for (let o = 0; o < s.length; o++) {
      if (b.inside[o]) { sum += s[o]; n++; } else assert.equal(s[o], 0);
    }
    assert.ok(n > 0);
    assert.ok(Math.abs(sum / n - 1) < 0.02, `mean ${sum / n}`);
  }
});

test("undersides_are_darker_than_tops", () => {
  const cw = 20, ch = 20, px = 4;
  const mask = maskOf(cw, ch, (i, j) => i >= 4 && i < 16 && j >= 7 && j < 13);
  const b = bodyOf(mask, cw, ch, px, { below: 0, rough: 0 });
  const s = shadeOf(b);
  const x = 10 * px, top = 7 * px + 1, bottom = 13 * px - 2;
  assert.equal(b.inside[top * b.w + x], 1);
  assert.equal(b.inside[bottom * b.w + x], 1);
  assert.ok(s[top * b.w + x] > s[bottom * b.w + x] * 1.2, `${s[top * b.w + x]} against ${s[bottom * b.w + x]}`);
  assert.ok(b.ny[top * b.w + x] < 0 && b.ny[bottom * b.w + x] > 0, "the top faces up, the underside down");
});

test("the_same_seed_gives_the_same_body", () => {
  const cw = 34, ch = 20, mask = lumpy(cw, ch);
  const a = bodyOf(mask, cw, ch, 4, { seed: 11 }), b = bodyOf(mask, cw, ch, 4, { seed: 11 });
  for (const k of ["inside", "height", "nx", "ny", "nz"]) assert.deepEqual(a[k], b[k], k);
  assert.deepEqual(shadeOf(a), shadeOf(b));
  const c = bodyOf(mask, cw, ch, 4, { seed: 12 });
  assert.notDeepEqual(a.height, c.height, "another seed gives another surface");
});

test("an_empty_mask_gives_nothing", () => {
  const b = bodyOf(new Uint8Array(10 * 8), 10, 8, 4, { below: 0 });
  assert.equal(b.w, 40);
  assert.equal(b.h, 32);
  assert.ok(b.inside.every((v) => v === 0));
  const s = shadeOf(b);
  assert.ok(s.every((v) => v === 0));
  for (const k of ["height", "nx", "ny", "nz"]) assert.ok(noNaN(b[k]), k);
  const none = bodyOf(new Uint8Array(0), 0, 0, 4);
  assert.equal(none.w * none.h, 0);
  assert.equal(shadeOf(none).length, 0);
});

test("a_full_mask_gives_a_flat_body", () => {
  const cw = 30, ch = 30, px = 4;
  const b = bodyOf(new Uint8Array(cw * ch).fill(1), cw, ch, px, { rough: 0 });
  // all inside but the rounded corners at the top (the sides and the top count as empty)
  for (let y = 0; y < b.h; y++) for (let x = 0; x < b.w; x++) {
    if (y >= 2 * px || (x >= 2 * px && x < b.w - 2 * px)) assert.equal(b.inside[y * b.w + x], 1, `pixel ${x}, ${y}`);
  }
  for (const k of ["height", "nx", "ny", "nz"]) assert.ok(noNaN(b[k]), k);
  const s = shadeOf(b);
  assert.ok(noNaN(s));
  // away from the sides and the top (which count as empty), the surface is level
  const h0 = b.height[(20 * px) * b.w + 15 * px];
  for (let y = 12 * px; y < ch * px; y++) for (let x = 12 * px; x < 18 * px; x++) {
    const o = y * b.w + x;
    assert.ok(Math.abs(b.height[o] - h0) < 1e-6 && Math.abs(b.nz[o] - 1) < 1e-6, `pixel ${x}, ${y}`);
  }
});

test("a_sample_takes_only_the_bodys_cells", () => {
  // two cells: solid (10, 1) and empty (99, 9); every pixel takes the solid cell's values
  const mask = Uint8Array.of(1, 0), values = Float32Array.of(10, 1, 99, 9), out = new Float32Array(2);
  for (let x = 0; x < 8; x++) {
    sampleCells(values, 2, mask, 2, 1, 4, x, 1, out);
    assert.deepEqual([...out], [10, 1]);
  }
  // between two solid cells it is the bilinear blend: half way at the shared border
  const two = Uint8Array.of(1, 1), lin = Float32Array.of(0, 4), one = new Float32Array(1);
  const at = (x) => (sampleCells(lin, 1, two, 2, 1, 4, x, 1, one), one[0]);
  assert.equal(at(1), 0);
  assert.equal(at(3), 1.5);
  assert.equal(at(4), 2.5);
  assert.equal(at(6), 4);
  // a pixel with no solid cell near gets zeros
  sampleCells(values, 2, Uint8Array.of(0, 0), 2, 1, 4, 3, 1, out);
  assert.deepEqual([...out], [0, 0]);
});

test("the_detail_shade_keeps_the_relief_and_drops_the_tilt", () => {
  const cw = 30, ch = 30, px = 4;
  // a block 12 cells tall: within three cells of its top it faces up, of its bottom down
  const mask = maskOf(cw, ch, (i, j) => i >= 5 && i < 25 && j >= 5 && j < 17);
  const smooth = bodyOf(mask, cw, ch, px, { below: 0, rough: 0 });
  const full = shadeOf(smooth), fine = shadeOf(smooth, { detail: 1.5 * px });
  const x = 15 * px;
  for (const c of [0.25, 1.25, 2.25]) {
    const upper = Math.round((5 + c) * px), lower = Math.round((17 - c) * px) - 1;
    const tilt = (s) => s[upper * smooth.w + x] / s[lower * smooth.w + x];
    assert.ok(tilt(full) > 2, `${c} cells in, the full shade lights the top more: ${tilt(full)}`);
    assert.ok(Math.abs(tilt(fine) - 1) < 1e-3, `${c} cells in, the detail shade does not: ${tilt(fine)}`);
  }
  // the outline falls off: darker at the edge than inside
  assert.ok(fine[(5 * px) * smooth.w + x] < fine[(11 * px) * smooth.w + x]);
  // it still averages one, and a rough body keeps its bumps
  const rough = bodyOf(lumpy(34, 20), 34, 20, px, { seed: 3 });
  const s = shadeOf(rough, { detail: 1.5 * px });
  const vals = [...s].filter((_, o) => rough.inside[o]);
  const mean = vals.reduce((a, b) => a + b, 0) / vals.length;
  const spread = Math.sqrt(vals.reduce((a, b) => a + (b - mean) ** 2, 0) / vals.length);
  assert.ok(Math.abs(mean - 1) < 0.02, `mean ${mean}`);
  assert.ok(spread > 0.03, `the relief shows: spread ${spread}`);
  assert.ok(noNaN(s));
});
