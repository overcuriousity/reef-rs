// The bed's surface: sandform.js (the cast shadow, ripples, grains, the face at the glass).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene, FACE } from "../client/js/scene.js";
import { castShadow } from "../client/js/sandform.js";

const W = 40, H = 90, B = 16, CP = 4, BED = 10;
function hello() {
  return {
    protocol: 11, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.54, seed: 7 }, width: W, height: H,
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
const sceneOf = (k) => new Scene(hello(), k, { grain: 0 });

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

// ---- the bed's top: ripples, grains, the lip ----

import { rippleShade, sandGrain } from "../client/js/sandform.js";
import { LIP_HIGHLIGHT } from "../client/js/palette.js";

test("ripples_get_closer_toward_the_back", () => {
  // across the same 200 picture pixels, the tank's x spans more at the back: more crests
  const crossings = (d) => {
    const k = 1 - 0.14 * d;
    let n = 0, last = null;
    for (let px = 0; px < 200; px++) {
      const v = rippleShade(7, 300 + px / k, d * 400) - 1;
      if (last !== null && Math.sign(v) !== Math.sign(last)) n++;
      last = v;
    }
    return n;
  };
  assert.ok(crossings(0.9) > crossings(0.1), `${crossings(0.9)} at the back, ${crossings(0.1)} in front`);
  assert.ok(crossings(0.1) >= 6, `${crossings(0.1)} crests in front`);
});

test("the_ripples_average_one", () => {
  let s = 0, n = 0;
  for (let x = 0; x < 2000; x += 3) for (let z = 0; z < 600; z += 7) { s += rippleShade(7, x, z); n++; }
  assert.ok(Math.abs(s / n - 1) < 0.02, `${s / n}`);
});

test("sand_grains_average_one_and_fade_toward_the_back", () => {
  const stats = (d) => {
    let s = 0, s2 = 0, n = 0;
    for (let y = 0; y < 200; y++) for (let x = 0; x < 200; x++) { const g = sandGrain(7, x, y, d); s += g; s2 += g * g; n++; }
    return [s / n, Math.sqrt(s2 / n - (s / n) ** 2)];
  };
  const [m0, sd0] = stats(0), [m1, sd1] = stats(1);
  assert.ok(Math.abs(m0 - 1) < 0.02 && Math.abs(m1 - 1) < 0.02, `${m0}, ${m1}`);
  assert.ok(sd1 < sd0 * 0.85, `${sd1} at the back, ${sd0} in front`);
});

test("sand_on_the_beds_top_changes_lightness_only", () => {
  const s = new Scene(hello(), kindsOf(pillar), { haze: 0 });
  const B16 = new Uint8Array(W * H * B).fill(200);
  s.update(B16, new Uint8Array(s.kinds.reduce((n, v) => (v ? n + 1 : n), 0) * B).fill(255));
  const lin = (v) => ((v / 255 + 0.055) / 1.055) ** 2.4;
  let checked = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.bed) continue;
    const [r, g, b] = [0, 1, 2].map((c) => s.pixels[4 * p + c]);
    if (Math.min(r, g, b) < 40 || Math.max(r, g, b) > 250) continue;
    const ratio = lin(r) / lin(b);
    if (checked === 0) var first = ratio;
    assert.ok(Math.abs(ratio / first - 1) < 0.06, `pixel ${p}: ${ratio} against ${first}`);
    checked++;
  }
  assert.ok(checked > 100);
});

test("the_lip_shows_where_the_top_meets_the_glass", () => {
  const s = new Scene(hello(), kindsOf(), { grain: 0, haze: 0, ripples: false, face: false });
  let lips = 0;
  for (let px = 2; px < s.width - 2; px++) {
    let top = 0;
    while (top < s.height && s.face[top * s.width + px] !== FACE.cut) top++;
    if (top >= s.height - 2) continue;
    const at = (y) => s.factor[y * s.width + px];
    assert.ok(Math.abs(at(top) / at(top + 2) - LIP_HIGHLIGHT) < 0.01, `column ${px}: the lip's highlight`);
    assert.ok(at(top - 1) < at(top - 3) * 0.9, `column ${px}: the shade above the lip`);
    lips++;
  }
  assert.ok(lips > 100);
});

// ---- the sand against the front glass ----

import { faceGrain } from "../client/js/sandform.js";

const FACE_PX = 40;
function faceRows() {
  const rows = [];
  for (let below = 0; below < FACE_PX; below++) {
    let s = 0;
    for (let px = 0; px < 400; px++) s += faceGrain(7, px, 300 + below, below, FACE_PX);
    rows.push(s / 400);
  }
  return rows;
}

test("the_face_darkens_toward_the_bottom", () => {
  const rows = faceRows();
  const third = (a, b) => rows.slice(a, b).reduce((x, y) => x + y, 0) / (b - a);
  assert.ok(third(0, 13) > third(27, 40) * 1.15, `${third(0, 13)} at the top, ${third(27, 40)} at the bottom`);
});

test("the_face_has_grains_bigger_than_a_pixel", () => {
  const corr = (lag) => {
    let s = 0, n = 0;
    const m = 1;
    for (let py = 0; py < 30; py++) for (let px = 0; px < 300; px++) {
      s += (faceGrain(7, px, py, 10, FACE_PX) - m) * (faceGrain(7, px + lag, py, 10, FACE_PX) - m);
      n++;
    }
    return s / n;
  };
  assert.ok(corr(1) > corr(3) * 1.5 && corr(1) > 0, `lag 1 ${corr(1)}, lag 3 ${corr(3)}`);
});

test("the_face_has_no_layers", () => {
  // row means, the linear darkening taken out, stay within 3 %
  const rows = faceRows();
  const n = rows.length;
  const xm = (n - 1) / 2, ym = rows.reduce((a, b) => a + b, 0) / n;
  let sxy = 0, sxx = 0;
  rows.forEach((y, x) => { sxy += (x - xm) * (y - ym); sxx += (x - xm) ** 2; });
  const slope = sxy / sxx;
  for (let x = 0; x < n; x++) {
    const r = rows[x] - (ym + slope * (x - xm));
    assert.ok(Math.abs(r) < 0.03 * ym, `row ${x}: ${r}`);
  }
});

test("the_softened_cast_shadow_stays_out_of_covered_columns", () => {
  // an overhang: rock over the top sand of columns 26 to 29, right of the pillar, in its shadow
  const s = sceneOf(kindsOf((x, y) => pillar(x, y) || (x >= 24 && x < 30 && y >= 30 && y < 34)));
  const cast = castShadow(s);
  let n = 0;
  for (let p = 0; p < cast.length; p++) {
    if (s.face[p] !== FACE.bed) continue;
    const col = Math.floor(s.litX[p] / CP);
    if (col < 24 || col >= 30) continue;
    assert.equal(cast[p], 1, `pixel ${p}`);
    n++;
  }
  assert.ok(n > 0);
});
