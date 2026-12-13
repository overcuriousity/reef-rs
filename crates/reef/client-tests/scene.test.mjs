// The lit picture of the tank: scene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene, FACE, bedHeights, rockFactor, rockPit, channelLight, lampColours, lampChannelsOf, lampRetryS } from "../client/js/scene.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";
import { REFLECTANCE, ROCK_TEXTURE, ROCK_PIT, HAZE, CONTACT_PX, SAND_BLEND_PX, BED_RISE_PX, CUT_SHOWS, WATER_VEIL, WATER_ABSORPTION } from "../client/js/palette.js";
import { DEPTH, FRONT_TO, unproject } from "../client/js/projection.js";

// The exposure the expected values below were made for: the fixtures' light is the full
// reference lamp at the surface, where the palette's EXPOSURE is set for the default lamp at
// half of it (palette.js).
const FIXTURE_EXPOSURE = 2.2;

// A tank of W × H cells of 6 mm: 160 × 360 art pixels, as tall as the reference tank, so the
// eye stands a third down as there.
const W = 40;
const H = 90;
const B = 16;
const CP = 4;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(20);
const SCATTER = 0.3;
// the bed: the bottom ten rows (art pixels 320 to 359)
const BED = 10;

function hello(over = {}) {
  return {
    protocol: 12,
    cell_mm: 6,
    cfg: { length_cells: W, depth_m: 0.54, seed: 7 },
    width: W,
    height: H,
    band_centres_nm: BAND_NM,
    band_full_umol: FULL,
    scatter: SCATTER,
    scatter_reach: 3,
    ...over,
  };
}
// The rock layer's kinds: sand in the bottom BED rows, rock where `rock(x, y)` says.
function kindsOf(rock = () => false, bed = BED) {
  const k = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) k[y * W + x] = y >= H - bed ? 2 : rock(x, y) ? 1 : 0;
  }
  return k;
}
// A block of rock, columns 10 to 29, rows 50 to 79, on the bed.
const block = (x, y) => x >= 10 && x < 30 && y >= 50 && y < 80;
// The same with a hole of 6 × 6 cells (columns 17 to 22, rows 56 to 61).
const holed = (x, y) => block(x, y) && !(x >= 17 && x < 23 && y >= 56 && y < 62);
// A staircase: one cell further right in each row down.
const stairs = (x, y) => y >= 50 && y < 80 && x >= 10 && x < 10 + (y - 49);

// Options for comparing light levels: no grain, no cast shadow, no ripples, no lip, no face grain.
const PLAIN = { grain: 0, cast: false, ripples: false, lip: false, face: false };
function sceneOf(k = kindsOf(), options = PLAIN, front = null, h = hello()) {
  // (the fixtures' light is the full reference lamp at the surface; FIXTURE_EXPOSURE is the
  // exposure their expected values were made for)
  const s = new Scene(h, k, { exposure: FIXTURE_EXPOSURE, ...options });
  if (front) s.setKinds(k, front);
  return s;
}
const slots = (k) => k.reduce((n, v) => (v !== 0 ? n + 1 : n), 0);
const clearFilms = (k) => new Uint8Array(slots(k) * B).fill(255);
const lightOf = (v) => new Uint8Array(W * H * B).fill(v);
// The slot of cell (x, y) in kinds `k`.
function slotOf(k, x, y) {
  let n = 0;
  for (let i = 0; i < y * W + x; i++) if (k[i] !== 0) n++;
  return n;
}
const px = (s, x, y) => {
  const at = (y * s.width + x) * 4;
  return [s.pixels[at], s.pixels[at + 1], s.pixels[at + 2]];
};
const sum = (p) => p[0] + p[1] + p[2];
// An sRGB byte back to linear.
const linearOf = (v) => {
  const c = v / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};
// What the converter gives `reflectance` under `level` in every band, as bytes.
function pixelOf(level, reflectance) {
  const lin = new Float64Array(4);
  makeConverter(BAND_NM, FULL, undefined, FIXTURE_EXPOSURE).shown(new Array(B).fill(level), reflectance, lin, 0);
  return [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
}
function near(a, b, tol, what) {
  for (let c = 0; c < 3; c++) assert.ok(Math.abs(a[c] - b[c]) <= tol, `${what}: ${a} against ${b}`);
}
// Every art pixel of scene `s` that shows `face`.
function pixelsOf(s, face) {
  const out = [];
  for (let y = 0; y < s.height; y++) for (let x = 0; x < s.width; x++) if (s.face[y * s.width + x] === face) out.push([x, y]);
  return out;
}
// The picture's art pixel at the middle of the rock layer's cell (i, j).
function rockCentre(s, i, j) {
  const L = s.rockLayer;
  return [Math.floor(L.left + (i + 0.5) * s.rockPxPerCell), Math.floor(L.top + (j + 0.5) * s.rockPxPerCell)];
}

// The bed's top under a smooth lamp: the water's light the same everywhere, the top sand cells'
// own light rising and falling gently along the tank, a few columns shadowed by a rock above
// them (as on the screen of 2026-12-06, where it showed as blocks and bands).
function smoothBed() {
  const k = kindsOf((x, y) => x >= 24 && x < 28 && y >= 60 && y < 70);
  const light = new Uint8Array(W * H * B);
  for (let c = 0; c < W * H; c++) if (k[c] === 0) light.fill(100, c * B, (c + 1) * B);
  for (let x = 0; x < W; x++) {
    const own = Math.round(160 + 50 * Math.sin(x / 5)) * (x >= 23 && x < 29 ? 0.6 : 1);
    light.fill(Math.round(own), ((H - BED) * W + x) * B, ((H - BED) * W + x + 1) * B);
  }
  const s = sceneOf(k, { ...PLAIN, haze: 0 });
  s.update(light, clearFilms(k));
  return s;
}

test("the_beds_top_shows_no_cell_edge_and_no_layer_border", () => {
  const s = smoothBed();
  let worst = 0;
  let where = "";
  let pairs = 0;
  for (let y = 0; y < s.height - 1; y++) {
    for (let x = 0; x < s.width - 1; x++) {
      if (s.face[y * s.width + x] !== FACE.bed) continue;
      for (const [nx, ny] of [[x + 1, y], [x, y + 1]]) {
        if (s.face[ny * s.width + nx] !== FACE.bed) continue;
        const a = px(s, x, y);
        const b = px(s, nx, ny);
        pairs++;
        for (let c = 0; c < 3; c++) {
          if (Math.abs(a[c] - b[c]) > worst) {
            worst = Math.abs(a[c] - b[c]);
            where = `${x}, ${y} (depth ${s.depth[y * s.width + x].toFixed(2)}): ${a} against ${nx}, ${ny}: ${b}`;
          }
        }
      }
    }
  }
  assert.ok(pairs > 500, `${pairs} pairs of bed pixels`);
  assert.ok(worst <= 8, `a step of ${worst} between neighbours at ${where}`);
});

test("the_beds_top_keeps_the_simulations_brightness_along_the_tank", () => {
  // The mean over the rock layer's depth equals the mean of the cells' own colours: smoothing
  // only spreads the light.
  const s = smoothBed();
  let got = 0;
  let n = 0;
  for (let y = 0; y < s.height; y++) {
    for (let x = 8; x < s.width - 8; x++) {
      const p = y * s.width + x;
      if (s.face[p] !== FACE.bed || s.depth[p] < 0.5 || s.depth[p] > 0.6) continue;
      got += linearOf(px(s, x, y)[1]);
      n++;
    }
  }
  assert.ok(n > 50);
  let want = 0;
  let m = 0;
  for (let x = 2; x < W - 2; x++) {
    const own = Math.round(Math.round(160 + 50 * Math.sin(x / 5)) * (x >= 23 && x < 29 ? 0.6 : 1));
    want += linearOf(pixelOf(own, REFLECTANCE.sand)[1]);
    m++;
  }
  const ratio = got / n / (want / m);
  assert.ok(Math.abs(ratio - 1) < 0.05, `the bed shows ${ratio.toFixed(3)} of the cells' light`);
});

test("a_cell_of_6_mm_is_four_art_pixels_each_way", () => {
  const s = new Scene(hello({ width: 4 }));
  assert.equal(s.cellPx, 4);
  assert.equal(s.width, 16);
  assert.equal(s.height, 360);
  assert.equal(s.pixels.length, 16 * 360 * 4);
  const small = new Scene(hello({ width: 5, height: 3 }));
  assert.equal(small.width, 20);
  assert.equal(small.height, 12);
  // the reference tank, 216 cells long, is as large on the screen as it was with 432 cells of 3 mm
  const ref = new Scene(hello({ width: 216, height: 2 }));
  assert.equal(ref.width, 864);
});

test("a_cell_size_that_is_no_whole_number_of_art_pixels_is_refused", () => {
  assert.throws(() => new Scene(hello({ cell_mm: 4 })), /cell_mm/);
  assert.throws(() => new Scene(hello({ cell_mm: undefined })), /cell_mm/);
});

test("with_no_light_everything_is_black", () => {
  const k = kindsOf(holed);
  const s = sceneOf(k, {});
  s.update(lightOf(0), clearFilms(k));
  for (let i = 0; i < s.pixels.length; i += 4) {
    assert.deepEqual([s.pixels[i], s.pixels[i + 1], s.pixels[i + 2], s.pixels[i + 3]], [0, 0, 0, 255]);
  }
});

test("lit_rock_is_brighter_than_the_back_wall", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  s.update(lightOf(200), clearFilms(k));
  const rock = pixelsOf(s, FACE.rock).map(([x, y]) => sum(px(s, x, y)));
  const wall = pixelsOf(s, FACE.back).map(([x, y]) => sum(px(s, x, y)));
  const mean = rock.reduce((a, b) => a + b, 0) / rock.length;
  assert.ok(rock.length > 1000 && wall.length > 1000);
  assert.ok(mean > Math.max(...wall), `rock ${mean}, back wall ${Math.max(...wall)}`);
  assert.ok(Math.max(...wall) > 0);
});

test("open_water_shows_the_back_pane_at_the_scatter_share_and_the_waters_own_light", () => {
  // The back pane is a face lit from the side: it gets the scatter share of the row's light.
  // In front of it the water scatters the row's light toward the eye (WATER_VEIL), less in the
  // red, which the water takes up on the way there and back (twice the tank's depth, 0.54 m).
  const k = kindsOf(block);
  const s = sceneOf(k);
  s.update(lightOf(150), clearFilms(k));
  const veil = WATER_ABSORPTION.map((a) => WATER_VEIL * Math.exp(-a * 2 * 0.54));
  assert.ok(veil[15] < veil[2] && veil[2] < WATER_VEIL);
  const want = pixelOf(150, REFLECTANCE.backWall.map((r, b) => r * SCATTER + veil[b]));
  assert.ok(sum(want) > sum(pixelOf(150, REFLECTANCE.backWall.map((r) => r * SCATTER))));
  assert.ok(sum(want) > 0);
  for (const [x, y] of pixelsOf(s, FACE.back)) assert.deepEqual(px(s, x, y), want, `back wall ${x}, ${y}`);
  // the side glass shows more of the same light, so the box reads
  const side = pixelsOf(s, FACE.side);
  assert.ok(side.length > 100);
  for (const [x, y] of side) assert.ok(sum(px(s, x, y)) >= sum(want), `side glass ${x}, ${y}`);
});

// The share of the rock's outline (rock pixels beside a pixel that is not rock) that lies in a
// run of at least 4 pixels of one colour, along a row or a column, ending at a border between
// the rock layer's cells.
function blockEdgeShare(s, isRock, colour) {
  const L = s.rockLayer;
  const k = s.rockPxPerCell;
  const onBorder = (v, from) => {
    const t = (v - from) / k;
    return Math.abs(t - Math.round(t)) * k <= 0.5;
  };
  const outline = new Set();
  for (let y = 0; y < s.height; y++) {
    for (let x = 0; x < s.width; x++) {
      if (!isRock(x, y)) continue;
      if (!isRock(x - 1, y) || !isRock(x + 1, y) || !isRock(x, y - 1) || !isRock(x, y + 1)) outline.add(y * s.width + x);
    }
  }
  const counted = new Set();
  const runs = (len, at, from) => {
    let a = 0;
    while (a < len) {
      const [x0, y0] = at(a);
      if (!isRock(x0, y0)) {
        a++;
        continue;
      }
      const c = colour(x0, y0).join();
      let b = a;
      while (b + 1 < len) {
        const [x1, y1] = at(b + 1);
        if (!isRock(x1, y1) || colour(x1, y1).join() !== c) break;
        b++;
      }
      if (b - a + 1 >= 4 && (onBorder(a, from) || onBorder(b + 1, from))) {
        for (let i = a; i <= b; i++) {
          const [x, y] = at(i);
          if (outline.has(y * s.width + x)) counted.add(y * s.width + x);
        }
      }
      a = b + 1;
    }
  };
  for (let y = 0; y < s.height; y++) runs(s.width, (i) => [i, y], L.left);
  for (let x = 0; x < s.width; x++) runs(s.height, (i) => [x, i], L.top);
  return { share: counted.size / outline.size, outline: outline.size };
}

test("no_block_edge_shows", () => {
  const k = kindsOf(stairs);
  const s = sceneOf(k, { grain: 0 });
  s.update(lightOf(150), clearFilms(k));
  const isRock = (x, y) => x >= 0 && y >= 0 && x < s.width && y < s.height && s.face[y * s.width + x] === FACE.rock;
  const drawn = blockEdgeShare(s, isRock, (x, y) => px(s, x, y));
  assert.ok(drawn.outline > 200, `${drawn.outline}`);
  assert.ok(drawn.share <= 0.5, `${drawn.share} of the outline ends at cell borders`);
  // the measure finds the blocks of a drawing cell by cell under the same even light
  const L = s.rockLayer;
  const cellOf = (x, y) => [Math.floor((x + 0.5 - L.left) / s.rockPxPerCell), Math.floor((y + 0.5 - L.top) / s.rockPxPerCell)];
  const blockRock = (x, y) => {
    const [i, j] = cellOf(x, y);
    return i >= 0 && j >= 0 && i < W && j < H && k[j * W + i] === 1;
  };
  const blocks = blockEdgeShare(s, blockRock, () => [1, 2, 3]);
  assert.ok(blocks.share > 0.5, `blocks: ${blocks.share}`);
});

test("the_rock_keeps_the_simulations_brightness", () => {
  const k = kindsOf(block);
  // light falling with depth and a film that differs from cell to cell
  const light = new Uint8Array(W * H * B);
  for (let y = 0; y < H; y++) light.fill(Math.max(0, 230 - y), y * W * B, (y + 1) * W * B);
  const films = clearFilms(k);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      if (k[y * W + x] !== 1) continue;
      const at = slotOf(k, x, y) * B;
      for (let b = 0; b < B; b++) films[at + b] = 190 + ((x * 7 + y * 3 + b) % 60);
    }
  }
  const s = sceneOf(k, { grain: 0, haze: 0 });
  s.update(light, films);
  // today's flat colour: each rock cell's light on rock through its film, averaged
  const conv = makeConverter(BAND_NM, FULL, undefined, FIXTURE_EXPOSURE);
  const lin = new Float64Array(4);
  const flat = [0, 0, 0];
  let n = 0;
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      if (k[y * W + x] !== 1) continue;
      const at = slotOf(k, x, y) * B;
      const spectrum = Array.from(light.subarray((y * W + x) * B, (y * W + x + 1) * B));
      const refl = REFLECTANCE.rock.map((r, b) => r * (films[at + b] / 255) ** 2);
      conv.shown(spectrum, refl, lin, 0);
      for (let c = 0; c < 3; c++) flat[c] += lin[c];
      n++;
    }
  }
  const drawn = [0, 0, 0];
  const rock = pixelsOf(s, FACE.rock);
  for (const [x, y] of rock) {
    const p = px(s, x, y);
    for (let c = 0; c < 3; c++) drawn[c] += linearOf(p[c]);
  }
  for (let c = 0; c < 3; c++) {
    const want = flat[c] / n;
    const got = drawn[c] / rock.length;
    assert.ok(Math.abs(got / want - 1) < 0.03, `channel ${c}: ${got} against ${want}`);
  }
  // and the rock is shaded: its pixels are not all of one brightness
  assert.ok(new Set(rock.map(([x, y]) => sum(px(s, x, y)))).size > 20);
});

test("a_film_tints_its_place_and_fades_into_the_next", () => {
  const k = kindsOf(block);
  const films = clearFilms(k);
  // cell (20, 64) takes the blue out; its neighbour (19, 64) is clear
  const at = slotOf(k, 20, 64) * B;
  for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) films[at + b] = 60;
  const s = sceneOf(k, { grain: 0, haze: 0 });
  s.update(lightOf(160), films);
  // blue over red, on linear values, so the shade (a factor on all three) drops out
  const tint = ([x, y]) => {
    const p = px(s, x, y);
    return linearOf(p[2]) / linearOf(p[0]);
  };
  const clear = rockCentre(s, 19, 64);
  const filmed = rockCentre(s, 20, 64);
  const between = [Math.round((clear[0] + filmed[0]) / 2), clear[1]];
  for (const p of [clear, filmed, between]) assert.equal(s.face[p[1] * s.width + p[0]], FACE.rock);
  const [a, m, b] = [tint(clear), tint(between), tint(filmed)];
  assert.ok(a > m && m > b, `clear ${a}, between ${m}, filmed ${b}`);
  assert.ok(b < 0.8 * a, `the film shows: ${b} against ${a}`);
});

test("a_hole_shows_the_back_wall", () => {
  const k = kindsOf(holed);
  const s = sceneOf(k);
  s.update(lightOf(150), clearFilms(k));
  // the middle of the hole, cell (20, 59)
  const [x, y] = rockCentre(s, 20, 59);
  assert.equal(s.faceAt(x, y), "water");
  assert.equal(s.depthAt(x, y), 1);
  // the same colour as the back wall beside the rock in the same picture row
  const L = s.rockLayer;
  const beside = Math.floor(L.left + 5 * s.rockPxPerCell);
  assert.equal(s.face[y * s.width + beside], FACE.back);
  assert.deepEqual(px(s, x, y), px(s, beside, y));
  // the rock around it is drawn
  assert.equal(s.faceAt(...rockCentre(s, 15, 59)), "rockface");
});

test("the_bed_runs_from_the_glass_to_the_back_wall", () => {
  const k = kindsOf();
  const s = sceneOf(k, PLAIN, k);
  const x = s.width / 2;
  const faces = [];
  for (let y = s.height - 1; y >= 0; y--) faces.push([s.face[y * s.width + x], s.depth[y * s.width + x], y]);
  // the cut: as high as the bed, at the front glass
  let i = 0;
  while (faces[i][0] === FACE.cut) {
    assert.equal(faces[i][1], 0);
    i++;
  }
  assert.equal(i, BED * CP);
  // then the bed's top, ever further back, to the back wall
  const top = i;
  let last = 0;
  while (faces[i][0] === FACE.bed) {
    assert.ok(faces[i][1] >= last, `row ${faces[i][2]}`);
    last = faces[i][1];
    i++;
  }
  assert.ok(i - top > 20, `${i - top} rows of the bed's top`);
  assert.ok(last > 0.95, `the top ends at depth ${last}`);
  // then the back wall, with no gap
  assert.equal(faces[i][0], FACE.back);
});

test("the_beds_height_is_the_simulations", () => {
  // the rock layer's bed is 10 cells high; the front layer's 10 cells left and 12 right
  const k = kindsOf();
  const front = new Uint8Array(W * H);
  for (let x = 0; x < W; x++) for (let y = H - (x < 20 ? 10 : 12); y < H; y++) front[y * W + x] = 2;
  const s = sceneOf(k, PLAIN, front);
  const topOf = (c) => s.height - (c < 20 ? 10 : 12) * CP;
  for (let p = 0; p < s.width; p++) {
    const c = Math.floor(p / CP);
    const got = s.bedTopAt(p);
    if (topOf(Math.max(0, c - 1)) === topOf(c) && topOf(Math.min(W - 1, c + 1)) === topOf(c)) {
      assert.equal(got, topOf(c), `column ${p}`);
    } else {
      assert.ok(got >= Math.min(topOf(19), topOf(20)) && got <= Math.max(topOf(19), topOf(20)), `column ${p}: ${got}`);
    }
    // the cut begins there
    const start = Math.ceil(got - 0.5);
    assert.equal(s.face[start * s.width + p], FACE.cut);
    assert.notEqual(s.face[(start - 1) * s.width + p], FACE.cut);
  }
  // without the front layer's kinds the rock layer's bed is taken
  assert.equal(sceneOf(k).bedTopAt(100), s.height - BED * CP);
  // a column whose bottom is rock takes its neighbours' height
  const sunk = kindsOf();
  for (let y = H - BED; y < H; y++) sunk[y * W + 5] = 1;
  sunk[(H - BED - 1) * W + 5] = 1;
  assert.deepEqual(Array.from(bedHeights(sunk, W, H).subarray(4, 7)), [10, 10, 10]);
});

test("things_further_back_are_hazier", () => {
  assert.equal(HAZE, 0.25);
  const k = kindsOf(block);
  const hazy = sceneOf(k);
  const clear = sceneOf(k, { ...PLAIN, haze: 0 });
  hazy.update(lightOf(180), clearFilms(k));
  clear.update(lightOf(180), clearFilms(k));
  // per pixel: the clear colour mixed toward the back pane's colour of its row by HAZE × depth
  let checked = { cut: 0, rock: 0, bed: 0 };
  for (let y = 0; y < hazy.height; y++) {
    for (let x = 0; x < hazy.width; x++) {
      const p = y * hazy.width + x;
      const f = hazy.face[p];
      const d = hazy.depth[p];
      if (f === FACE.cut) {
        assert.deepEqual(px(hazy, x, y), px(clear, x, y));
        checked.cut++;
      } else if (f === FACE.rock || (f === FACE.bed && d > 0.85)) {
        const c = px(clear, x, y);
        near(px(hazy, x, y), hazy.hazed(c[0], c[1], c[2], y, d), 1, `pixel ${x}, ${y}`);
        f === FACE.rock ? checked.rock++ : checked.bed++;
      }
    }
  }
  assert.ok(checked.cut > 100 && checked.rock > 100 && checked.bed > 100, JSON.stringify(checked));
  // hazed: nothing at the front glass; at the back wall a quarter of the way to the back pane
  const y = 200;
  const pane = px(hazy, hazy.width / 2 - 60, y);
  assert.equal(hazy.face[y * hazy.width + hazy.width / 2 - 60], FACE.back);
  assert.deepEqual(hazy.hazed(200, 100, 50, y, 0), [200, 100, 50]);
  const far = hazy.hazed(200, 100, 50, y, 1);
  const want = [200, 100, 50].map((v, c) => v + (pane[c] - v) * HAZE);
  for (let c = 0; c < 3; c++) assert.ok(Math.abs(far[c] - want[c]) < 1e-9, `${far} against ${want}`);
  // further back, more of the back pane
  const mid = hazy.hazed(200, 100, 50, y, 0.5);
  assert.ok(Math.abs(mid[0] - pane[0]) > Math.abs(far[0] - pane[0]));
});

test("geometry_is_not_rebuilt_per_frame", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const body = s.rockBody;
  const face = s.face;
  const before = Uint8Array.from(face);
  s.update(lightOf(100), clearFilms(k));
  s.update(lightOf(200), clearFilms(k), 1.5);
  assert.equal(s.rockBody, body);
  assert.deepEqual(s.face, before);
  // new kinds: a new body
  s.setKinds(kindsOf(holed));
  assert.notEqual(s.rockBody, body);
});

test("faceAt_tells_bed_rockface_and_water", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  assert.equal(s.faceAt(...rockCentre(s, 20, 60)), "rockface");
  assert.equal(s.depthAt(...rockCentre(s, 20, 60)), DEPTH.rock);
  // the cut at the bottom, the bed's top behind it
  assert.equal(s.faceAt(80, 355), "bed");
  assert.equal(s.depthAt(80, 355), 0);
  assert.equal(s.faceAt(2, 315), "bed");
  assert.ok(s.depthAt(2, 315) > 0);
  // open water in the middle, the surface band at the top
  assert.equal(s.faceAt(80, 100), "water");
  assert.equal(s.faceAt(80, 2), "water");
  assert.equal(s.face[2 * s.width + 80], FACE.surface);
  // fractions are floored; outside the picture there is nothing
  assert.equal(s.faceAt(80.7, 355.9), "bed");
  assert.equal(s.faceAt(-1, 10), null);
  assert.equal(s.faceAt(10, s.height), null);
  assert.equal(s.depthAt(s.width, 0), null);
});

test("the_cut_is_lit_evenly_by_its_share", () => {
  // Water lit 160, the rock and the sand dark in the light picture except the bed's top row
  // beside the rock: the cut is sand under CUT_SHOWS of the last row with lit water,
  // with no fall-off downward, under the rock as beside it.
  const k = kindsOf(block);
  const light = new Uint8Array(W * H * B);
  for (let c = 0; c < W * H; c++) if (k[c] === 0) light.fill(160, c * B, (c + 1) * B);
  for (let x = 0; x < W; x++) if (!block(x, H - BED - 1)) light.fill(150, ((H - BED) * W + x) * B, ((H - BED) * W + x + 1) * B);
  const s = sceneOf(k);
  s.update(light, clearFilms(k));
  const want = pixelOf(160 * CUT_SHOWS, REFLECTANCE.sand);
  assert.ok(sum(want) > 0);
  const cut = pixelsOf(s, FACE.cut);
  assert.equal(cut.length, s.width * BED * CP);
  for (const [x, y] of cut) assert.deepEqual(px(s, x, y), want, `cut ${x}, ${y}`);
});

test("the_beds_top_takes_the_slices_sand_light_and_film", () => {
  // Columns 2 to 16: the rock layer's top sand cell lit 250, its film taking the blue out in
  // a second tank. Elsewhere the bed's top cells are dark (the front share only).
  const k = kindsOf(block);
  const light = new Uint8Array(W * H * B);
  for (let c = 0; c < W * H; c++) if (k[c] === 0) light.fill(100, c * B, (c + 1) * B);
  for (let x = 2; x <= 16; x++) light.fill(250, ((H - BED) * W + x) * B, ((H - BED) * W + x + 1) * B);
  const films = clearFilms(k);
  const brown = clearFilms(k);
  for (let x = 2; x <= 16; x++) {
    const at = slotOf(k, x, H - BED) * B;
    for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) brown[at + b] = 100;
  }
  // (the seam's contact shadow would darken the sand beside the rock)
  const s = sceneOf(k, { ...PLAIN, haze: 0, seam: false });
  const f = sceneOf(k, { ...PLAIN, haze: 0, seam: false });
  s.update(light, films);
  f.update(light, brown);
  // picture column 41 lies over tank column 9 at the rock's depth
  const x = 41;
  const lit = pixelOf(250, REFLECTANCE.sand);
  const front = pixelOf(100 * CUT_SHOWS, REFLECTANCE.sand);
  let inStrip = 0;
  let inFront = 0;
  let inCut = 0;
  for (let y = 0; y < s.height; y++) {
    const p = y * s.width + x;
    const a = px(s, x, y);
    if (s.face[p] === FACE.cut) {
      near(a, front, 1, `cut ${x}, ${y}`);
      inCut++;
    }
    if (s.face[p] !== FACE.bed) continue;
    const d = s.depth[p];
    if (d > 0.5 && d < 0.7) {
      near(a, lit, 2, `strip ${x}, ${y}`);
      const b = px(f, x, y);
      assert.ok((a[2] - b[2]) / a[2] > (a[0] - b[0]) / a[0] + 0.1, `the film: ${a} against ${b}`);
      inStrip++;
    } else if (d < 0.1) {
      // lit from above by the same sand, smoothed more widely along the tank
      assert.ok(sum(a) > sum(front) + 30 && sum(a) <= sum(lit) + 3, `front ${x}, ${y}: ${a}`);
      inFront++;
    }
  }
  assert.ok(inStrip > 2 && inFront > 0 && inCut > 2, `${inStrip} in the strip, ${inFront} in front, ${inCut} in the cut`);
});

test("a_brown_film_darkens_blue_more_than_red", () => {
  const k = kindsOf(block);
  const clear = sceneOf(k);
  clear.update(lightOf(200), clearFilms(k));
  const films = clearFilms(k);
  for (let y = 50; y < 80; y++) {
    for (let x = 10; x < 30; x++) {
      const at = slotOf(k, x, y) * B;
      for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) films[at + b] = 100;
    }
  }
  const filmed = sceneOf(k);
  filmed.update(lightOf(200), films);
  const [x, y] = rockCentre(clear, 20, 64);
  const before = px(clear, x, y);
  const after = px(filmed, x, y);
  const redFall = (before[0] - after[0]) / before[0];
  const blueFall = (before[2] - after[2]) / before[2];
  assert.ok(blueFall > redFall && blueFall > 0.1, `blue falls ${blueFall}, red ${redFall}`);
  // the back wall does not change
  assert.deepEqual(px(filmed, 80, 150), px(clear, 80, 150));
});

test("the_same_tank_gives_the_same_picture", () => {
  const k = kindsOf(block);
  const a = sceneOf(k, {});
  const b = sceneOf(k, {});
  a.update(lightOf(200), clearFilms(k));
  b.update(lightOf(200), clearFilms(k));
  assert.deepEqual(a.pixels, b.pixels);
  // there is grain: the cut is not of one colour
  assert.ok(new Set(pixelsOf(a, FACE.cut).map(([x, y]) => sum(px(a, x, y)))).size > 1);
  // and another seed gives another picture
  const other = sceneOf(k, {}, null, hello({ cfg: { length_cells: W, depth_m: 0.54, seed: 8 } }));
  other.update(lightOf(200), clearFilms(k));
  assert.notDeepEqual(other.pixels, a.pixels);
});

test("the_light_gain_is_divided_out", () => {
  const k = kindsOf(block);
  const plain = sceneOf(k, {});
  const gained = sceneOf(k, {});
  plain.update(lightOf(60), clearFilms(k));
  gained.update(lightOf(240), clearFilms(k), 4);
  assert.deepEqual(gained.pixels, plain.pixels);
  // its rows' light is on the scale without gain
  assert.equal(gained.rowLight[0], 60);
});

test("updating_with_the_same_pictures_does_no_work", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const light = lightOf(200);
  const films = clearFilms(k);
  s.update(light, films);
  s.pixels[0] = 7;
  s.update(light, films);
  assert.equal(s.pixels[0], 7);
  // another gain is drawn
  s.update(light, films, 2);
  assert.notEqual(s.pixels[0], 7);
  // a new picture is drawn
  s.pixels[0] = 7;
  s.update(lightOf(200), films, 2);
  assert.notEqual(s.pixels[0], 7);
});

test("updating_leaves_the_pictures_as_they_were", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const light = lightOf(0);
  light.fill(200, (85 * W) * B, (85 * W + 1) * B);
  light.fill(120, (60 * W + 12) * B, (60 * W + 13) * B);
  const films = clearFilms(k);
  films.fill(90, 0, B);
  const lightBefore = Uint8Array.from(light);
  const filmsBefore = Uint8Array.from(films);
  s.update(light, films);
  assert.deepEqual(light, lightBefore);
  assert.deepEqual(films, filmsBefore);
});

test("the_scene_redraws_after_new_kinds", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const light = lightOf(150);
  s.update(light, clearFilms(k));
  // a block of water beside the rock, columns 32 to 37, rows 60 to 69
  const [x, y] = rockCentre(s, 34, 64);
  assert.equal(s.faceAt(x, y), "water");
  const water = px(s, x, y);
  // it became rock (dead skeleton): its cells take slots in order
  const more = kindsOf((i, j) => block(i, j) || (i >= 32 && i < 38 && j >= 60 && j < 70));
  s.setKinds(more);
  assert.equal(s.slotOfCell[60 * W + 32], slotOf(more, 32, 60));
  // the same light array as before: drawn again all the same, now as rock
  s.update(light, clearFilms(more));
  assert.equal(s.faceAt(x, y), "rockface");
  assert.notDeepEqual(px(s, x, y), water);
  // even with the very same two pictures, new kinds redraw
  const films = clearFilms(more);
  s.update(light, films);
  s.pixels.fill(0);
  s.setKinds(more);
  s.update(light, films);
  assert.ok(sum(px(s, x, y)) > 0);
});

test("the_old_constructor_form_still_takes_options", () => {
  const s = new Scene(hello(), { grain: 0, haze: 0 });
  assert.equal(s.grainAmount, 0);
  assert.equal(s.haze, 0);
  // every cell water until setKinds: the bed is the bare floor, 0 high
  assert.equal(s.bedTopAt(10), s.height);
  assert.equal(s.faceAt(80, 100), "water");
});

test("the_old_rock_texture_comes_from_the_seed", () => {
  // still used for the front layer's rock (coralscene.js)
  assert.equal(ROCK_TEXTURE, 0.25);
  assert.equal(ROCK_PIT, 0.35);
  const N = 600;
  let same = true;
  let differs = 0;
  let sum = 0;
  let pits = 0;
  let least = Infinity;
  let most = -Infinity;
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const f = rockFactor(7, x, y);
      if (f !== rockFactor(7, x, y)) same = false;
      if (Math.abs(f - rockFactor(8, x, y)) > 0.01) differs++;
      sum += f;
      if (rockPit(7, x, y)) pits++;
      if (f < least) least = f;
      if (f > most) most = f;
    }
  }
  assert.ok(same);
  assert.ok(differs > (N * N) / 2, `${differs}`);
  // within 1 ± ROCK_TEXTURE outside the pits, lower by ROCK_PIT in them
  assert.ok(most <= 1 + ROCK_TEXTURE && least >= (1 - ROCK_TEXTURE) * (1 - ROCK_PIT), `${least} to ${most}`);
  const share = pits / (N * N);
  assert.ok(share > 0.15 && share < 0.35, `pits ${share}`);
  const mean = sum / (N * N);
  assert.ok(Math.abs(mean / (1 - ROCK_PIT * share) - 1) < 0.05, `mean ${mean}, pits ${share}`);
});

// two channels: one of only two bands (450 and 470 nm), one flat over all 16
const LAMP = [
  { name: "blue", spectrum: [0, 0, 0, 0.5, 0.5, ...new Array(11).fill(0)], max_umol: 40 },
  { name: "white", spectrum: new Array(16).fill(1 / 16), max_umol: 160 },
];
const LAMP_FULL = BAND_NM.map((_, b) => LAMP[0].spectrum[b] * 40 + LAMP[1].spectrum[b] * 160);

test("a_channels_light_is_its_share_of_the_full_lamp", () => {
  const out = new Float64Array(B);
  channelLight(LAMP[0], 1, LAMP_FULL, out);
  // 20 of the 30 µmol in each of its two bands
  assert.ok(Math.abs(out[3] - (255 * 20) / 30) < 1e-9);
  assert.ok(Math.abs(out[4] - (255 * 20) / 30) < 1e-9);
  assert.equal(out[2], 0);
  const white = new Float64Array(B);
  channelLight(LAMP[1], 1, LAMP_FULL, white);
  // at full level the channels together are the full lamp: 255 in every band
  for (let b = 0; b < B; b++) assert.ok(Math.abs(out[b] + white[b] - 255) < 1e-9, `band ${b}`);
  channelLight(LAMP[1], 0.25, LAMP_FULL, out);
  for (let b = 0; b < B; b++) assert.ok(Math.abs(out[b] - white[b] / 4) < 1e-9);
  // a band the full lamp has no light in
  channelLight({ spectrum: new Array(16).fill(0), max_umol: 5 }, 1, new Array(16).fill(0), out);
  assert.deepEqual([...out], new Array(16).fill(0));
});

test("the_lamps_segments_are_coloured_by_the_converter_and_darken_with_the_level", () => {
  const converter = makeConverter(BAND_NM, LAMP_FULL, undefined, FIXTURE_EXPOSURE);
  const full = lampColours(converter, LAMP, [1, 1], LAMP_FULL);
  assert.equal(full.length, 6);
  // the same colour the converter gives a perfect white under that channel's light alone
  const spectrum = new Float64Array(B);
  const want = new Uint8ClampedArray(4);
  for (let c = 0; c < 2; c++) {
    channelLight(LAMP[c], 1, LAMP_FULL, spectrum);
    converter.toRgb(spectrum, new Float64Array(B).fill(1), want, 0);
    assert.deepEqual([...full.subarray(3 * c, 3 * c + 3)], [...want.subarray(0, 3)]);
  }
  // blue light: more blue than green
  assert.ok(full[2] > full[1], `${[...full]}`);
  const dim = lampColours(converter, LAMP, [0.1, 0.1], LAMP_FULL);
  for (let i = 0; i < 6; i++) assert.ok(dim[i] <= full[i]);
  assert.ok(dim[5] < full[5]);
  // night: black
  assert.deepEqual([...lampColours(converter, LAMP, [0, 0], LAMP_FULL)], [0, 0, 0, 0, 0, 0]);
  // levels that do not fit the lamp: no lamp is drawn
  assert.equal(lampColours(converter, LAMP, [1], LAMP_FULL), null);
});

test("the_lamp_is_asked_for_again_ever_later_up_to_a_minute", () => {
  assert.deepEqual([1, 2, 3, 4, 5, 6, 50].map(lampRetryS), [5, 10, 20, 40, 60, 60, 60]);
  // before any failure, or nonsense: the first delay
  assert.equal(lampRetryS(0), 5);
  assert.equal(lampRetryS(NaN), 5);
});

test("only_a_well_formed_answer_gives_the_lamps_channels", () => {
  const answer = () => ({ lamp: { channels: LAMP.map((c) => ({ ...c, spectrum: [...c.spectrum] })) }, lamp_caps: [1, 1] });
  assert.deepEqual(lampChannelsOf(answer(), 2), answer().lamp.channels);
  // another number of channels than hello named
  assert.equal(lampChannelsOf(answer(), 4), null);
  const broken = [
    (a) => delete a.lamp,
    (a) => (a.lamp.channels = "none"),
    (a) => (a.lamp.channels[1] = null),
    (a) => a.lamp.channels[0].spectrum.pop(),
    (a) => (a.lamp.channels[0].spectrum[3] = "0.5"),
    (a) => (a.lamp.channels[0].spectrum[3] = NaN),
    (a) => (a.lamp.channels[0].spectrum = undefined),
    (a) => delete a.lamp.channels[1].max_umol,
    (a) => (a.lamp.channels[1].max_umol = Infinity),
  ];
  for (const [i, breakIt] of broken.entries()) {
    const a = answer();
    breakIt(a);
    assert.equal(lampChannelsOf(a, 2), null, `case ${i}`);
  }
  for (const a of [null, undefined, 3, "x", []]) assert.equal(lampChannelsOf(a, 2), null);
});

// The night lift, wired (night.js holds the rule and its own tests).
test("by_day_the_night_lift_changes_no_pixel", () => {
  const k = kindsOf(block);
  const a = sceneOf(k), b = sceneOf(k);
  a.update(lightOf(120), clearFilms(k), 1);
  b.update(lightOf(120), clearFilms(k), 1, 0);
  assert.deepEqual(b.pixels, a.pixels);
});

test("with_no_light_and_the_lift_the_tank_is_dim_and_its_shapes_show", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  s.update(lightOf(0), clearFilms(k), 1, 1);
  const of = (face) => pixelsOf(s, face).map(([x, y]) => px(s, x, y));
  const sand = of(FACE.bed), rock = of(FACE.rock), water = of(FACE.back);
  assert.ok(sand.length > 0 && rock.length > 0 && water.length > 0);
  for (const list of [sand, rock, water]) for (const p of list) {
    assert.ok(Math.max(p[0], p[1], p[2]) <= 80, `nothing is bright: ${p}`);
  }
  const mean = (list) => list.reduce((n, p) => n + sum(p), 0) / list.length / 3;
  assert.ok(mean(sand) >= 10 && mean(sand) <= 40, `sand at about a tenth: ${mean(sand)}`);
  assert.ok(mean(rock) >= 8, `the rock shows: ${mean(rock)}`);
  assert.ok(mean(sand) > mean(water) + 3, `the bed stands out from the water: ${mean(sand)} against ${mean(water)}`);
});

test("the_lift_is_redrawn_when_only_its_weight_changes", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const light = lightOf(0), films = clearFilms(k);
  s.update(light, films, 1, 0);
  const dark = Uint8ClampedArray.from(s.pixels);
  s.update(light, films, 1, 1);
  assert.notDeepEqual(s.pixels, dark);
  s.update(light, films, 1, 0);
  assert.deepEqual(s.pixels, dark);
});

test("a_moonlit_night_is_lighter_than_a_dark_one_and_has_no_bands_from_its_gain", () => {
  const k = kindsOf(block);
  const dark = sceneOf(k), moon = sceneOf(k);
  dark.update(lightOf(0), clearFilms(k), 1, 1);
  // moonlight of 2 bytes a band on the old scale, sent with a gain of 50
  moon.update(lightOf(100), clearFilms(k), 50, 1);
  const mean = (s) => pixelsOf(s, FACE.bed).reduce((n, [x, y]) => n + sum(px(s, x, y)), 0);
  assert.ok(mean(moon) > mean(dark), `${mean(moon)} against ${mean(dark)}`);
});

test("the_sand_beside_the_rock_lies_in_its_shadow", () => {
  const k = kindsOf(block);
  const on = sceneOf(k, { ...PLAIN, haze: 0 });
  const off = sceneOf(k, { ...PLAIN, haze: 0, seam: false });
  on.update(lightOf(200), clearFilms(k));
  off.update(lightOf(200), clearFilms(k));
  let darker = 0;
  let farAlike = 0;
  for (let p = 0; p < on.face.length; p++) {
    if (on.face[p] !== FACE.bed) continue;
    const x = p % on.width;
    const y = (p - x) / on.width;
    const [a, b] = [sum(px(on, x, y)), sum(px(off, x, y))];
    assert.ok(a <= b, `the shadow only darkens: ${x}, ${y}`);
    if (on.depth[p] < 0.2) assert.equal(a, b, `the bed at the front glass is not near the rock: ${x}, ${y}`);
    if (a < b - 6) darker++;
    // far from the rock on the picture: as without the seam
    let gap = Infinity;
    for (let q = 0; q < on.face.length; q++) {
      if (on.face[q] !== FACE.rock) continue;
      const qx = q % on.width;
      gap = Math.min(gap, Math.hypot(qx - x, (q - qx) / on.width - y));
      if (gap < CONTACT_PX) break;
    }
    if (gap >= CONTACT_PX) {
      assert.equal(a, b, `far from the rock: ${x}, ${y}`);
      farAlike++;
    }
  }
  assert.ok(darker > 20 && farAlike > 100, `${darker} darker, ${farAlike} far and alike`);
});

test("sand_lies_in_the_low_places_of_the_rocks_foot", () => {
  const k = kindsOf(block);
  const s = sceneOf(k, { ...PLAIN, haze: 0 });
  s.update(lightOf(200), clearFilms(k));
  const w = s.width;
  // per column of the rock, the lowest rock pixel above the bed
  const band = [];
  const high = [];
  for (let x = 0; x < w; x++) {
    let y = s.height - 1;
    while (y >= 0 && s.face[y * w + x] !== FACE.rock) y--;
    if (y < 0 || s.face[(y + 1) * w + x] !== FACE.bed) continue;
    band.push(s.sandOn[(y - 2) * w + x]);
    high.push(s.sandOn[(y - SAND_BLEND_PX - 2) * w + x]);
    assert.ok(s.sandOn[y * w + x] > 0.5, `at the foot sand lies almost everywhere: column ${x}`);
  }
  assert.ok(band.length > 40);
  assert.ok(high.every((t) => t === 0), "above the band no sand");
  // within the band it lies in some places and not in others: a ragged edge
  assert.ok(band.some((t) => t > 0.9) && band.some((t) => t < 0.1), `${band.map((t) => t.toFixed(1))}`);
  // a pixel full of sand shows the sand's colour under the rock's light, in the contact shadow
  let full = -1;
  for (let p = 0; p < s.face.length && full < 0; p++) if (s.face[p] === FACE.rock && s.sandOn[p] === 1) full = p;
  assert.ok(full >= 0, "some pixel is all sand");
  const fx = full % w;
  const got = px(s, fx, (full - fx) / w).map(linearOf);
  const want = pixelOf(200, REFLECTANCE.sand).map((v) => linearOf(v) * s.factor[full]);
  for (let c = 0; c < 3; c++) assert.ok(Math.abs(got[c] - want[c]) <= 0.02 * want[c] + 0.002, `channel ${c}: ${got} against ${want}`);
  assert.ok(Object.values(s.sandOn).every((t) => t >= 0 && t <= 1));
});

test("a_bed_pixel_maps_to_its_columns_top_sand_cell", () => {
  const s = sceneOf(kindsOf(block));
  let seen = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.bed) continue;
    const px = p % s.width, py = Math.floor(p / s.width);
    const col = Math.min(W - 1, Math.max(0, Math.floor(s.litX[p] / CP)));
    assert.deepEqual(s.cellAt(px, py), { x: col, y: H - BED }, `bed pixel (${px}, ${py})`);
    seen++;
  }
  assert.ok(seen > 0);
});

test("a_cut_pixel_maps_to_the_sand_cell_as_far_below_the_top", () => {
  const s = sceneOf(kindsOf());
  const px = 80;
  const top = Math.ceil(s.bedTopAt(px) - 0.5);
  assert.equal(s.faceAt(px, top), "bed");
  assert.deepEqual(s.cellAt(px, top), { x: 20, y: H - BED });
  assert.deepEqual(s.cellAt(px, top + CP), { x: 20, y: H - BED + 1 });
  assert.deepEqual(s.cellAt(px, s.height - 1), { x: 20, y: H - 1 });
});

test("a_rock_pixel_maps_to_a_rock_cell_where_it_is_unprojected", () => {
  const s = sceneOf(kindsOf(block));
  let seen = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.rock) continue;
    const px = p % s.width, py = Math.floor(p / s.width);
    const [x, y] = unproject(s.width, px + 0.5, py + 0.5, DEPTH.rock);
    const [ux, uy] = [Math.floor(x / CP), Math.floor(y / CP)];
    const c = s.cellAt(px, py);
    assert.equal(s.kinds[c.y * W + c.x], 1, `rock pixel (${px}, ${py}) maps to a rock cell`);
    assert.ok(Math.abs(c.x - ux) <= 1 && Math.abs(c.y - uy) <= 1);
    if (block(ux, uy)) assert.deepEqual(c, { x: ux, y: uy });
    seen++;
  }
  assert.ok(seen > 0);
  assert.equal(s.cellAt(-1, 0), null);
});

test("the_rock_at_night_is_no_brighter_than_flat", () => {
  // under the night lift with no light, no rock pixel the form shades darker than flat shows
  // brighter than flat (the lift adds no light to the form), the whole is no brighter than flat,
  // and no row stands out from the next as a band
  const k = kindsOf(block);
  const shaded = sceneOf(k), flat = sceneOf(k, { ...PLAIN, shading: 0 });
  shaded.update(lightOf(0), clearFilms(k), 1, 1);
  flat.update(lightOf(0), clearFilms(k), 1, 1);
  const rock = pixelsOf(shaded, FACE.rock);
  const mean = (s) => rock.reduce((n, [x, y]) => n + sum(px(s, x, y)), 0) / rock.length / 3;
  assert.ok(mean(shaded) <= mean(flat) + 1, `${mean(shaded)} against ${mean(flat)}`);
  for (const [x, y] of rock) {
    const shade = shaded.rockShade[shaded.rockAt[y * shaded.width + x]];
    if (shade > 1) continue;
    for (let c = 0; c < 3; c++) {
      const a = px(shaded, x, y)[c], b = px(flat, x, y)[c];
      assert.ok(a <= b + 1, `pixel ${x}, ${y}: ${a} against ${b} at shade ${shade}`);
    }
  }
  const rows = new Map();
  for (const [x, y] of rock) {
    const r = rows.get(y) || [0, 0];
    r[0] += sum(px(shaded, x, y)) / 3; r[1]++;
    rows.set(y, r);
  }
  const ys = [...rows.keys()].sort((a, b) => a - b).filter((y) => rows.get(y)[1] >= 8);
  for (let i = 1; i < ys.length; i++) {
    if (ys[i] !== ys[i - 1] + 1) continue;
    const [a, n] = rows.get(ys[i - 1]), [b, m] = rows.get(ys[i]);
    assert.ok(Math.abs(b / m - a / n) <= 6, `rows ${ys[i - 1]} and ${ys[i]}: ${a / n} and ${b / m}`);
  }
});

test("the_scene_rock_uses_the_rocks_form", () => {
  const s = sceneOf(kindsOf(block));
  assert.ok(s.rockHeight instanceof Float32Array && s.rockHeight.length === s.rockBody.w * s.rockBody.h);
  assert.equal(s.rockKey.length, 3);
});

test("a_change_of_the_sand_alone_keeps_the_rocks_form", () => {
  const k = kindsOf(block);
  const s = sceneOf(k);
  const formed = s.forms;
  // the front layer's bed one cell higher in a few columns: the rock is the same
  const front = Uint8Array.from(k);
  for (let x = 0; x < 5; x++) front[(H - BED - 1) * W + x] = 2;
  s.setKinds(k, front);
  assert.equal(s.forms, formed);
  // a rock cell more: formed anew
  const more = Uint8Array.from(k);
  more[45 * W + 15] = 1;
  s.setKinds(more, front);
  assert.equal(s.forms, formed + 1);
});

test("the_grain_option_sets_the_beds_and_the_faces_grain", () => {
  // without grain, ripples and lip, the bed's top is flat and the face at the glass changes only
  // with the depth below the lip, the same in every column
  const s = sceneOf(kindsOf(), { grain: 0, cast: false, ripples: false, lip: false });
  for (let p = 0; p < s.face.length; p++) if (s.face[p] === FACE.bed) assert.equal(s.factor[p], 1);
  for (let py = 0; py < s.height; py++) {
    let first = null;
    for (let px = 0; px < s.width; px++) {
      const p = py * s.width + px;
      if (s.face[p] !== FACE.cut) continue;
      if (first === null) first = s.factor[p];
      assert.ok(Math.abs(s.factor[p] - first) < 1e-6, `row ${py}, column ${px}`);
    }
  }
});

test("the_lip_never_adds_light", () => {
  // on a bed of uneven height, wherever the cut's first row is lifted the row above it is shaded
  const k = kindsOf(block);
  for (let x = 0; x < W; x += 3) k[(H - BED - 1) * W + x] = 2;
  const s = sceneOf(k, { grain: 0, cast: false, ripples: false, lip: true, face: false });
  const plain = sceneOf(k, { grain: 0, cast: false, ripples: false, lip: false, face: false });
  for (let px = 0; px < s.width; px++) {
    let top = 0;
    while (top < s.height && s.face[top * s.width + px] !== FACE.cut) top++;
    if (top >= s.height || top === 0) continue;
    const at = (q, y) => q.factor[y * s.width + px];
    const ratio = (at(s, top) * at(s, top - 1)) / (at(plain, top) * at(plain, top - 1));
    assert.ok(ratio <= 1 + 1e-6, `column ${px}: the lip adds ${ratio}`);
  }
});

test("a_pixel_that_is_not_rock_maps_to_a_cell_that_is_not_rock", () => {
  const s = sceneOf(kindsOf(holed));
  let checked = 0;
  for (let p = 0; p < s.face.length; p++) {
    const i = s.cellIndexAt[p];
    if (i < 0) continue;
    const rockCell = s.kinds[i] === 1;
    assert.equal(rockCell, s.face[p] === FACE.rock, `pixel ${p % s.width}, ${Math.floor(p / s.width)}`);
    checked++;
  }
  assert.ok(checked > s.face.length / 2);
});

// The front layer's kinds: a bed of `bed` rows, open water above.
function frontOf(bed = BED) {
  const f = new Uint8Array(W * H);
  for (let y = H - bed; y < H; y++) for (let x = 0; x < W; x++) f[y * W + x] = 2;
  return f;
}

test("the_beds_top_rises_toward_the_back", () => {
  const s = sceneOf(kindsOf(), PLAIN, frontOf());
  // at the front glass the simulation's height, at the back wall BED_RISE_PX higher
  assert.equal(s.bedY(80, 0), s.height - BED * CP);
  assert.equal(s.bedY(80, 1), s.height - BED * CP - BED_RISE_PX);
  assert.equal(s.bedTopAt(80), s.height - BED * CP);
  // every pixel of the bed's top is drawn where the risen top lies at its depth
  let seen = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.bed || s.litY[p] === s.height) continue;
    assert.ok(Math.abs(s.litY[p] - s.bedY(s.litX[p], s.depth[p])) < 1e-9, `pixel ${p}`);
    seen++;
  }
  assert.ok(seen > 0);
  // so the bed's far edge, at the back wall, lies higher than a level top's would, by the
  // rise drawn at the back's size
  const x = 80;
  let highest = s.height;
  for (let y = s.height - 1; y >= 0; y--) if (s.face[y * s.width + x] === FACE.bed) highest = y;
  const level = 120 + (s.height - BED * CP - 120) * 0.86;
  assert.ok(highest <= Math.ceil(level - BED_RISE_PX * 0.86) + 1, `top row ${highest} against ${level}`);
});

test("the_bed_in_front_of_the_rock_is_the_front_layers_sand_lit_from_above", () => {
  // The rock layer's top sand cells are dark (only the water is lit); the front layer's sand
  // has open water above it, lit 100, and a brown film on its top cells in a second picture.
  const k = kindsOf(block);
  const front = frontOf();
  const light = new Uint8Array(W * H * B);
  for (let c = 0; c < W * H; c++) if (k[c] === 0) light.fill(100, c * B, (c + 1) * B);
  const films = new Uint8Array((slots(k) + slots(front)) * B).fill(255);
  const brown = films.slice();
  for (let x = 0; x < W; x++) {
    const at = (slots(k) + slotOf(front, x, H - BED)) * B;
    for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) brown[at + b] = 100;
  }
  const s = sceneOf(k, { ...PLAIN, haze: 0, seam: false }, front);
  const f = sceneOf(k, { ...PLAIN, haze: 0, seam: false }, front);
  s.update(light, films);
  f.update(light, brown);
  const lit = pixelOf(100, REFLECTANCE.sand);
  let inFront = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (s.face[p] !== FACE.bed || s.depth[p] >= 0.15) continue;
    const x = p % s.width, y = Math.floor(p / s.width);
    // fully lit, under the rock's columns too: nothing stands in the front layer's light
    near(px(s, x, y), lit, 2, `front ${x}, ${y}`);
    const a = px(s, x, y), b = px(f, x, y);
    assert.ok((a[2] - b[2]) / a[2] > (a[0] - b[0]) / a[0] + 0.1, `the front film: ${a} against ${b}`);
    inFront++;
  }
  assert.ok(inFront > 100, `${inFront} pixels in front`);
});

test("the_bed_in_front_of_the_rock_maps_to_the_front_layers_cells", () => {
  const s = sceneOf(kindsOf(block), PLAIN, frontOf());
  let front = 0;
  let behind = 0;
  for (let p = 0; p < s.face.length; p++) {
    const f = s.face[p];
    const i = s.frontIndexAt[p];
    if (f === FACE.bed && s.litY[p] !== s.height) {
      const col = Math.min(W - 1, Math.max(0, Math.floor(s.litX[p] / CP)));
      if (s.depth[p] < FRONT_TO) {
        assert.equal(i, (H - BED) * W + col, `bed pixel ${p}`);
        front++;
      } else {
        assert.equal(i, -1, `bed pixel ${p} behind`);
        behind++;
      }
    } else if (f !== FACE.cut) assert.equal(i, -1, `pixel ${p}`);
  }
  assert.ok(front > 0 && behind > 0);
  // the cut: the front layer's cell as far below its top
  const x = 80;
  const top = Math.ceil(s.bedTopAt(x) - 0.5);
  assert.equal(s.frontIndexAt[top * s.width + x], (H - BED) * W + 20);
  assert.equal(s.frontIndexAt[(top + CP) * s.width + x], (H - BED + 1) * W + 20);
  // without the front layer's kinds nothing maps to it
  assert.ok(sceneOf(kindsOf(block)).frontIndexAt.every((i) => i === -1));
});
