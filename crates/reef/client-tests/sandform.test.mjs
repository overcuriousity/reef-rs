// The bed's surface: sandform.js (the cast shadow, ripples, grains, the face at the glass).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene, FACE } from "../client/js/scene.js";
import { castShadow } from "../client/js/sandform.js";

const W = 40, H = 90, B = 16, CP = 4, BED = 10;
function hello() {
  return {
    protocol: 6, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.54, seed: 7 }, width: W, height: H,
    band_centres_nm: Array.from({ length: B }, (_, b) => 390 + 20 * b), band_full_umol: new Array(B).fill(20),
    scatter: 0.3, scatter_reach: 3,
  };
}
function kindsOf(rock = () => false) {
  const k = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) k[y * W + x] = y >= H - BED ? 2 : rock(x, y) ? 1 : 0;
  return k;
}
// a pillar of rock, columns 16 to 23, rows 30 to 79, standing on the bed
const pillar = (x, y) => x >= 16 && x < 24 && y >= 30 && y < 80;
const sceneOf = (k) => new Scene(hello(), k, { grain: 0, shafts: 0 });

function meanCast(s, cast, pick) {
  let sum = 0, n = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.bed || !pick(p)) continue;
    sum += cast[p];
    n++;
  }
  return n ? sum / n : NaN;
}

test("the_cast_shadow_falls_away_from_the_key", () => {
  // the key comes from the left, above and the front: the shadow lies right of the rock, behind it
  const s = sceneOf(kindsOf(pillar));
  const cast = castShadow(s);
  const col = (p) => s.litX[p] / CP;
  const behind = (p) => s.depth[p] > 0.85;
  const right = meanCast(s, cast, (p) => behind(p) && col(p) >= 25 && col(p) < 33);
  const left = meanCast(s, cast, (p) => behind(p) && col(p) >= 7 && col(p) < 15);
  assert.ok(right < left - 0.1, `right ${right}, left ${left}`);
  assert.ok(left > 0.97, `left ${left}`);
});

test("the_cast_shadow_only_darkens_the_bed", () => {
  const s = sceneOf(kindsOf(pillar));
  const cast = castShadow(s);
  for (let p = 0; p < cast.length; p++) {
    assert.ok(cast[p] <= 1 && cast[p] > 0);
    if (s.face[p] !== FACE.bed) assert.equal(cast[p], 1);
  }
});

test("no_cast_shadow_falls_in_front_of_the_rock", () => {
  const s = sceneOf(kindsOf(pillar));
  const cast = castShadow(s);
  assert.equal(meanCast(s, cast, (p) => s.depth[p] < 0.3), 1);
});

test("the_cast_shadow_is_soft", () => {
  const s = sceneOf(kindsOf(pillar));
  const cast = castShadow(s);
  const levels = new Set();
  for (let p = 0; p < cast.length; p++) if (cast[p] < 1) levels.add(Math.round(cast[p] * 100));
  assert.ok(levels.size >= 5, `${levels.size} levels`);
});

test("a_tank_without_rock_casts_no_shadow", () => {
  const s = sceneOf(kindsOf());
  assert.ok(castShadow(s).every((v) => v === 1));
});
