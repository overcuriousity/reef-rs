// Corals drawn into the tank's picture: coralscene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CoralScene } from "../client/js/coralscene.js";
import { Corals, parseShapes, parseState } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";
import { srgbByte } from "../client/js/colour.js";
import { HOST_OVER_SKELETON, SYMBIONT_COVER, REFLECTANCE } from "../client/js/palette.js";

const W = 4; // cells of 6 mm: 16 x 16 art pixels, 8 x 8 coral cells
const H = 4;
const PX = 16;
const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(100);
const PATCH = 1;
const SOFT = 2;
const DEAD = 8;

const SPECIES = [
  { name: "pocillopora_damicornis", plan: "StonyBranching", forms: [{ name: "pink", pigments: [] }, { name: "green", pigments: [] }] },
  { name: "pulsing_xenia", plan: "SoftStalked", forms: [{ name: "cream", pigments: [] }] },
];
function hello() {
  return {
    protocol: 4,
    cell_mm: 6,
    cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W,
    height: H,
    band_centres_nm: BAND_NM,
    band_full_umol: FULL,
    scatter: 0.3,
    scatter_reach: 3,
    species: SPECIES,
  };
}

// A flat reflectance (one value in every band) or a given one.
const bands = (v) => (typeof v === "number" ? new Array(B).fill(v) : v);
// a material of one colour
function flat(w, h, refl, alpha = 255) {
  const r = bands(refl);
  const m = { width: w, height: h, refl: new Float32Array(w * h * B), alpha: new Uint8Array(w * h).fill(alpha) };
  for (let i = 0; i < w * h; i++) m.refl.set(r, i * B);
  return m;
}
// a material whose pixel (x, y) has the reflectance `pick(x, y)`
function painted(w, h, pick) {
  const m = flat(w, h, 0);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) m.refl.set(bands(pick(x, y)), (y * w + x) * B);
  return m;
}
const REDDISH = BAND_NM.map((nm) => (nm > 580 ? 0.8 : 0.3));
const GREENISH = BAND_NM.map((nm) => (nm > 490 && nm < 580 ? 0.8 : 0.2));
const BROWN = BAND_NM.map((nm) => 0.15 + (0.45 * (nm - 390)) / 300);
const BONE = 0.9;

// The materials by file name, all one-colour unless replaced in `over`.
function materials(over = {}) {
  const p = SPRITES.pocillopora;
  const m = {
    [p.pink.tissue]: flat(16, 16, REDDISH),
    [p.green.tissue]: flat(16, 16, GREENISH),
    [p.pink.skeleton]: flat(16, 16, BONE),
    [p.pink.swatch]: flat(8, 8, BROWN),
    [p.green.swatch]: flat(8, 8, BROWN),
    [p.pink.tip]: flat(8, 8, REDDISH),
    [p.green.tip]: flat(8, 8, GREENISH),
    [p.pink.tip45]: flat(16, 8, REDDISH),
    [p.green.tip45]: flat(16, 8, GREENISH),
  };
  return Object.assign(m, over);
}

// The bytes of a shapes picture: cells {x, y, colony, layer, flags}, tips {colony, x, y, dir}.
function shapesBytes(cells, tips = []) {
  const b = [];
  const u16 = (v) => b.push(v & 255, v >> 8);
  u16(cells.length);
  u16(0);
  for (const c of cells) {
    u16(c.x);
    u16(c.y);
    u16(c.colony ?? 0);
    b.push(c.layer ?? 0, c.flags ?? PATCH);
  }
  u16(0); // stalks
  u16(tips.length);
  for (const t of tips) {
    u16(t.colony ?? 0);
    u16(t.x);
    u16(t.y);
    b.push(t.dir ?? 0);
  }
  return Uint8Array.from(b);
}
// The state bytes: per patch {sym, light (a number or 16 values)}.
function stateBytes(patches) {
  const b = new Uint8Array(20 * patches.length);
  patches.forEach((p, i) => {
    b[20 * i + 2] = p.sym ?? 255;
    b[20 * i + 3] = 127;
    b.set(bands(p.light ?? 200), 20 * i + 4);
  });
  return b;
}

const colony = (id, species, form, layer = 0, alive = true) => ({ id, species, form, layer, cells: 1, alive, flow: [0, 0] });

// A tank with water everywhere in the rock layer, its light picture at `light`, the front
// layer's kinds `front` (null: none), and the given corals. Returns what is needed to draw.
function setUp({ cells = [], tips = [], patches = [], colonies = [colony(1, 0, 0)], front = null, light = 120, mats = materials() } = {}) {
  const h = hello();
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  const lightPic = new Uint8Array(W * H * B).fill(light);
  scene.update(lightPic, new Uint8Array(0));
  const tank = { hello: h, frame: { step: 1, colonies }, light: lightPic, frontKinds: front, shapes: null, coralState: null };
  const corals = new Corals();
  if (cells.length > 0) {
    tank.shapes = parseShapes(shapesBytes(cells, tips));
    tank.coralState = parseState(stateBytes(patches), tank.shapes);
    corals.setShapes(tank.shapes, 0);
    corals.setState(tank.coralState, 0);
  }
  corals.setColonies(colonies, 0);
  const cs = new CoralScene(scene, h, mats, { grain: 0, rockTexture: 0 });
  cs.draw(tank, corals, 0);
  return { scene, tank, corals, cs };
}

const px = (pixels, x, y) => {
  const at = (y * PX + x) * 4;
  return [pixels[at], pixels[at + 1], pixels[at + 2]];
};
// The screen bytes of `refl` under `light` (16 light bytes), with the scene's converter.
function shownBytes(scene, light, refl) {
  const lin = new Float64Array(4);
  scene.converter.shown(Float64Array.from(bands(light)), Float64Array.from(refl), lin, 0);
  return [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
}
const near = (got, want, msg) => {
  for (let c = 0; c < 3; c++) assert.ok(Math.abs(got[c] - want[c]) <= 1, `${msg}: ${got} against ${want}`);
};
// the tissue blend of the brief, per band
function blend(skel, host, swatch, sym) {
  const s = sym / 255;
  const k = HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) * s;
  return bands(host).map((h, b) => {
    const sk = bands(skel)[b];
    return (sk + (h - sk) * k) * (1 + SYMBIONT_COVER * s * (bands(swatch)[b] - 1));
  });
}

test("a_tank_without_corals_is_the_scenes_picture", () => {
  const { scene, cs } = setUp();
  assert.equal(cs.pixels.length, scene.pixels.length);
  assert.deepEqual(cs.pixels, scene.pixels);
});

test("a_coral_cell_covers_its_four_pixels_and_no_others", () => {
  const { scene, cs } = setUp({ cells: [{ x: 3, y: 2 }], patches: [{ light: 200 }] });
  const want = shownBytes(scene, 200, blend(BONE, REDDISH, BROWN, 255));
  for (let y = 0; y < PX; y++) {
    for (let x = 0; x < PX; x++) {
      const inside = (x === 6 || x === 7) && (y === 4 || y === 5);
      if (inside) near(px(cs.pixels, x, y), want, `pixel ${x}, ${y}`);
      else assert.deepEqual(px(cs.pixels, x, y), px(scene.pixels, x, y), `pixel ${x}, ${y}`);
    }
  }
  assert.notDeepEqual(px(cs.pixels, 6, 4), px(scene.pixels, 6, 4));
});

test("a_coral_in_the_dark_is_black", () => {
  const { cs } = setUp({ cells: [{ x: 1, y: 1 }], patches: [{ light: 0 }], light: 200 });
  for (const [x, y] of [[2, 2], [3, 2], [2, 3], [3, 3]]) assert.deepEqual(px(cs.pixels, x, y), [0, 0, 0]);
});

test("a_bleached_patch_is_whiter_than_a_full_one", () => {
  const { cs } = setUp({
    cells: [{ x: 1, y: 1 }, { x: 5, y: 1 }],
    patches: [{ sym: 0, light: 255 }, { sym: 255, light: 255 }],
  });
  const pale = px(cs.pixels, 2, 2);
  const full = px(cs.pixels, 10, 2);
  for (let c = 0; c < 3; c++) assert.ok(pale[c] >= full[c], `channel ${c}: ${pale} against ${full}`);
  assert.ok(pale[0] + pale[1] + pale[2] > full[0] + full[1] + full[2]);
});

test("a_dead_cell_shows_the_skeleton_tile", () => {
  const bone = BAND_NM.map((nm) => 0.5 + nm / 2000);
  const mats = materials({ [SPRITES.pocillopora.pink.skeleton]: flat(16, 16, bone) });
  const { scene, cs } = setUp({ cells: [{ x: 2, y: 5, flags: DEAD }], colonies: [colony(1, 0, 0, 0, false)], light: 150, mats });
  // lit by the light picture's value at its place
  const want = shownBytes(scene, 150, bone);
  for (const [x, y] of [[4, 10], [5, 10], [4, 11], [5, 11]]) near(px(cs.pixels, x, y), want, `pixel ${x}, ${y}`);
});

test("the_tile_continues_across_cells", () => {
  const a = REDDISH;
  const b = GREENISH;
  const pick = (x, y) => ((x + 2 * y) % 3 === 0 ? a : b);
  const mats = materials({ [SPRITES.pocillopora.pink.tissue]: painted(16, 16, pick) });
  const { scene, cs } = setUp({ cells: [{ x: 6, y: 3 }, { x: 7, y: 3 }],patches: [{ sym: 0 }, { sym: 0 }], mats });
  // cells (6, 3) and (7, 3): art pixels 12 to 15, rows 6 and 7
  const colourOf = (refl) => shownBytes(scene, 200, blend(BONE, refl, BROWN, 0));
  let seenA = false;
  let seenB = false;
  for (let y = 6; y < 8; y++) {
    for (let x = 12; x < 16; x++) {
      const isA = pick(x % 16, y % 16) === a;
      near(px(cs.pixels, x, y), colourOf(isA ? a : b), `pixel ${x}, ${y}`);
      if (isA) seenA = true;
      else seenB = true;
    }
  }
  assert.ok(seenA && seenB);
});

test("front_corals_cover_rock_layer_corals", () => {
  const colonies = [colony(1, 0, 0, 0), colony(2, 0, 1, 1)];
  const both = setUp({
    cells: [{ x: 3, y: 3, colony: 0, layer: 0 }, { x: 3, y: 3, colony: 1, layer: 1 }],
    patches: [{ light: 200 }, { light: 200 }],
    colonies,
  });
  const frontOnly = setUp({ cells: [{ x: 3, y: 3, colony: 1, layer: 1 }], patches: [{ light: 200 }], colonies });
  const rockOnly = setUp({ cells: [{ x: 3, y: 3, colony: 0, layer: 0 }], patches: [{ light: 200 }], colonies });
  assert.deepEqual(px(both.cs.pixels, 6, 6), px(frontOnly.cs.pixels, 6, 6));
  assert.notDeepEqual(px(both.cs.pixels, 6, 6), px(rockOnly.cs.pixels, 6, 6));
});

test("the_front_bed_covers_a_rock_layer_coral_behind_it", () => {
  // front sand in the bottom row of cells (art rows 12 to 15)
  const front = new Uint8Array(W * H);
  front.fill(2, (H - 1) * W);
  const withCoral = setUp({ cells: [{ x: 2, y: 6 }], patches: [{ light: 200 }], front });
  const without = setUp({ front });
  for (const [x, y] of [[4, 12], [5, 13]]) assert.deepEqual(px(withCoral.cs.pixels, x, y), px(without.cs.pixels, x, y));
  // the bed is drawn, lit as a front face: the scatter share of its row's light
  const want = shownBytes(withCoral.scene, 0.3 * 120, REFLECTANCE.sand);
  near(px(withCoral.cs.pixels, 4, 12), want, "the bed");
  assert.notDeepEqual(px(withCoral.cs.pixels, 4, 12), px(withCoral.scene.pixels, 4, 12));
});

test("blue_light_makes_a_coral_bluer_than_white_light", () => {
  const blue = BAND_NM.map((nm) => (nm < 500 ? 200 : 20));
  const { cs } = setUp({ cells: [{ x: 1, y: 1 }, { x: 5, y: 1 }], patches: [{ light: 200 }, { light: blue }] });
  const share = ([r, g, b]) => b / (r + g + b);
  assert.ok(share(px(cs.pixels, 10, 2)) > share(px(cs.pixels, 2, 2)));
});

test("drawing_allocates_no_new_picture", () => {
  const { tank, corals, cs } = setUp({ cells: [{ x: 1, y: 1 }], patches: [{}] });
  const before = cs.pixels;
  cs.draw(tank, corals, 16);
  cs.draw(tank, corals, 32);
  assert.equal(cs.pixels, before);
});

test("a_cell_inside_a_branch_takes_its_colonys_mean", () => {
  const { scene, cs } = setUp({
    cells: [{ x: 1, y: 1 }, { x: 3, y: 1 }, { x: 2, y: 1, flags: 0 }],
    patches: [{ sym: 255, light: 100 }, { sym: 255, light: 200 }],
  });
  near(px(cs.pixels, 4, 2), shownBytes(scene, 150, blend(BONE, REDDISH, BROWN, 255)), "inside");
});

test("soft_cells_are_left_to_the_stalks", () => {
  const { scene, cs } = setUp({ cells: [{ x: 1, y: 1, flags: PATCH | SOFT }], patches: [{}], colonies: [colony(1, 1, 0)] });
  assert.deepEqual(cs.pixels, scene.pixels);
});

test("a_tip_is_drawn_centred_on_its_cell_and_lit_by_the_nearest_patch", () => {
  // a tip sprite with only its centre four pixels opaque, of a colour of its own
  const tip = flat(8, 8, GREENISH, 0);
  for (const i of [27, 28, 35, 36]) tip.alpha[i] = 255;
  const mats = materials({ [SPRITES.pocillopora.pink.tip]: tip });
  const { scene, cs } = setUp({
    cells: [{ x: 2, y: 2 }, { x: 6, y: 6 }],
    patches: [{ sym: 255, light: 90 }, { sym: 255, light: 250 }],
    tips: [{ x: 3, y: 2, dir: 0 }],
    mats,
  });
  // cell (3, 2) is art pixels 6, 7 x 4, 5; the sprite spans 3..10 x 1..8 and its centre
  // pixels (3, 3), (4, 3), (3, 4), (4, 4) land on 6, 7 x 4, 5
  const want = shownBytes(scene, 90, blend(BONE, GREENISH, BROWN, 255));
  for (const [x, y] of [[6, 4], [7, 4], [6, 5], [7, 5]]) near(px(cs.pixels, x, y), want, `pixel ${x}, ${y}`);
  // transparent pixels of the sprite leave the picture alone
  assert.deepEqual(px(cs.pixels, 3, 1), px(scene.pixels, 3, 1));
});

test("a_patch_without_a_state_is_not_drawn", () => {
  const h = hello();
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  scene.update(new Uint8Array(W * H * B).fill(100), new Uint8Array(0));
  const corals = new Corals();
  const shapes = parseShapes(shapesBytes([{ x: 1, y: 1 }]));
  corals.setShapes(shapes, 0);
  const tank = { hello: h, frame: { step: 1, colonies: [colony(1, 0, 0)] }, light: new Uint8Array(W * H * B), frontKinds: null };
  const cs = new CoralScene(scene, h, materials(), {});
  cs.draw(tank, corals, 0);
  assert.deepEqual(cs.pixels, scene.pixels);
});

test("a_new_state_recolours_the_patch", () => {
  const { tank, corals, cs } = setUp({ cells: [{ x: 1, y: 1 }], patches: [{ light: 200 }] });
  const lit = px(cs.pixels, 2, 2);
  corals.setState(parseState(stateBytes([{ light: 0 }]), corals.shapes), 10);
  cs.draw(tank, corals, 20);
  assert.notDeepEqual(lit, [0, 0, 0]);
  assert.deepEqual(px(cs.pixels, 2, 2), [0, 0, 0]);
});

test("corals_move_while_a_colony_lives", () => {
  const corals = new Corals();
  assert.equal(corals.moving, false);
  corals.setColonies([colony(1, 0, 0, 0, false)], 0);
  assert.equal(corals.moving, false);
  corals.setColonies([colony(1, 0, 0, 0, false), colony(2, 0, 0)], 0);
  assert.equal(corals.moving, true);
  corals.reset();
  assert.equal(corals.moving, false);
});
