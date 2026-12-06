// Corals drawn into the tank's picture: coralscene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CoralScene, coralSceneOf } from "../client/js/coralscene.js";
import { Corals, parseShapes, parseState } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";
import { srgbByte } from "../client/js/colour.js";
import { HOST_OVER_SKELETON, SYMBIONT_COVER, REFLECTANCE } from "../client/js/palette.js";

let W = 4; // cells of 6 mm: 16 x 16 art pixels, 8 x 8 coral cells (wider tanks: `big`)
let H = 4;
let PX = 16;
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
    protocol: 6,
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

// A strip of `n` frames of fw x fh: frame f's pixel (i, j) has the reflectance `colourOf(f)`
// and is opaque where `opaque(f, i, j)`.
function strip(fw, fh, n, colourOf, opaque = () => true) {
  const m = flat(fw * n, fh, 0, 0);
  for (let f = 0; f < n; f++) {
    for (let j = 0; j < fh; j++) {
      for (let i = 0; i < fw; i++) {
        const k = j * fw * n + f * fw + i;
        m.refl.set(bands(colourOf(f)), k * B);
        m.alpha[k] = opaque(f, i, j) ? 255 : 0;
      }
    }
  }
  return m;
}
const none = () => false;
const CREAM = BAND_NM.map((nm) => 0.6 + nm / 3000);

// The materials by file name, all one-colour unless replaced in `over`; the pieces that move
// (polyps, stalks, crowns) are transparent unless replaced.
function materials(over = {}) {
  const p = SPRITES.pocillopora;
  const x = SPRITES.xenia.cream;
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
    [x.stalk]: flat(6, 12, CREAM, 0),
    [x.stalkBase]: flat(6, 4, CREAM, 0),
    [x.stalkTop]: flat(6, 4, CREAM, 0),
    [x.bud]: flat(36, 12, CREAM, 0),
    [x.swatch]: flat(8, 8, BROWN),
  };
  for (const lean of ["upright", "slight", "strong"]) {
    m[p.pink.polyp[lean]] = flat(12, 3, REDDISH, 0);
    m[p.green.polyp[lean]] = flat(12, 3, GREENISH, 0);
    m[x.pulse[lean]] = flat(72, 12, CREAM, 0);
  }
  return Object.assign(m, over);
}

// The bytes of a shapes picture: cells {x, y, colony, layer, flags}, tips {colony, x, y, dir},
// stalks {colony, x, baseY, height}, each sent as the upright path of `height` steps from
// (x + 1, baseY) up (protocol 6; the stalk drawing reads `x`, `baseY` and `height` back).
function shapesBytes(cells, tips = [], stalks = []) {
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
  u16(stalks.length);
  for (const k of stalks) {
    u16(k.colony ?? 0);
    u16(k.height);
    for (let s = 0; s < k.height; s++) {
      u16(k.x + 1);
      u16(k.baseY - s);
    }
    b.push(0);
  }
  u16(tips.length);
  for (const t of tips) {
    u16(t.colony ?? 0);
    u16(t.x);
    u16(t.y);
    b.push(t.dir ?? 0);
  }
  return Uint8Array.from(b);
}
// The state bytes: per patch {ext, pulse, sym, light (a number or 16 values)}.
function stateBytes(patches) {
  const b = new Uint8Array(20 * patches.length);
  patches.forEach((p, i) => {
    b[20 * i] = p.ext ?? 0;
    b[20 * i + 1] = p.pulse ?? 0;
    b[20 * i + 2] = p.sym ?? 255;
    b[20 * i + 3] = 127;
    b.set(bands(p.light ?? 200), 20 * i + 4);
  });
  return b;
}

const colony = (id, species, form, layer = 0, alive = true, vx = 0) => ({ id, species, form, layer, cells: 1, alive, flow: [vx, 0] });

// A tank with water everywhere in the rock layer, its light picture at `light`, the front
// layer's kinds `front` (null: none), and the given corals. Returns what is needed to draw.
function setUp({ cells = [], tips = [], stalks = [], patches = [], colonies = [colony(1, 0, 0)], front = null, light = 120, mats = materials() } = {}) {
  const h = hello();
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  const lightPic = new Uint8Array(W * H * B).fill(light);
  scene.update(lightPic, new Uint8Array(0));
  const tank = { hello: h, frame: { step: 1, colonies }, light: lightPic, frontKinds: front, shapes: null, coralState: null };
  const corals = new Corals();
  if (cells.length > 0) {
    tank.shapes = parseShapes(shapesBytes(cells, tips, stalks));
    // the polyps the stalk drawing is to give each stalk (the page counts them from the steps)
    tank.shapes.stalks.forEach((st, i) => (st.polyps = stalks[i].polyps ?? 0));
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

test("shapes_with_more_colonies_than_the_rows_draw_only_the_rows_colonies", () => {
  // off live pace the rows can be newer than the shapes: a colony that went has no row
  const set = setUp({
    cells: [{ x: 1, y: 1, colony: 0 }, { x: 5, y: 5, colony: 1 }],
    tips: [{ colony: 1, x: 5, y: 4 }],
    patches: [{ light: 200 }, { light: 200 }],
    colonies: [colony(1, 0, 0)],
  });
  for (const t of [100, 600, 1100]) set.cs.draw(set.tank, set.corals, t);
  assert.notDeepEqual(px(set.cs.pixels, 2, 2), px(set.scene.pixels, 2, 2));
  for (const [x, y] of [[10, 10], [11, 11], [10, 8]]) {
    assert.deepEqual(px(set.cs.pixels, x, y), px(set.scene.pixels, x, y), `pixel ${x}, ${y}`);
  }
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

// ---- polyps, xenia and motion ----

// Runs `fn` in a tank of 8 x 8 cells of 6 mm (32 x 32 art pixels, 16 x 16 coral cells).
function big(fn) {
  [W, H, PX] = [8, 8, 32];
  try {
    return fn();
  } finally {
    [W, H, PX] = [4, 4, 16];
  }
}
// Draws at each of `times` (ms) and gives `look(cs)` of each.
function over(times, { tank, corals, cs }, look) {
  return times.map((t) => {
    cs.draw(tank, corals, t);
    return look(cs);
  });
}
const TIMES = Array.from({ length: 60 }, (_, k) => 37 * k + 1);
const same = (a, b) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
// flat colours told apart on the screen
const C0 = BAND_NM.map((nm) => (nm < 470 ? 0.9 : 0.1));
const C1 = BAND_NM.map((nm) => (nm >= 470 && nm < 560 ? 0.9 : 0.1));
const C2 = BAND_NM.map((nm) => (nm >= 560 && nm < 620 ? 0.9 : 0.1));
const C3 = BAND_NM.map((nm) => (nm >= 620 ? 0.9 : 0.1));
const C4 = BAND_NM.map(() => 0.05);
const C5 = BAND_NM.map(() => 0.5);
const COLOURS = [C0, C1, C2, C3, C4, C5];
const PINK = SPRITES.pocillopora.pink;
const XENIA = SPRITES.xenia.cream;
// a polyp of a stony patch (sym 255, light 200) of reflectance `refl`, on the screen
const polypColour = (scene, refl) => shownBytes(scene, 200, blend(BONE, refl, BROWN, 255));
// a xenia pixel (no skeleton: white under the tissue)
const xeniaColour = (scene, refl, light = 200) => shownBytes(scene, light, blend(1, refl, BROWN, 255));

test("a_withdrawn_polyp_shows_the_first_frame_and_an_extended_one_the_last", () => {
  const mats = materials({ [PINK.polyp.upright]: strip(3, 3, 4, (f) => COLOURS[f]) });
  const { scene, cs } = setUp({
    cells: [{ x: 1, y: 1 }, { x: 5, y: 1 }],
    patches: [{ ext: 0, light: 200 }, { ext: 255, light: 200 }],
    mats,
  });
  // the polyp's centre pixel on the cell's lower right pixel; it reaches one pixel over
  near(px(cs.pixels, 3, 3), polypColour(scene, C0), "withdrawn");
  near(px(cs.pixels, 4, 4), polypColour(scene, C0), "withdrawn, reaching over");
  near(px(cs.pixels, 11, 3), polypColour(scene, C3), "extended");
});

test("no_current_draws_the_upright_strip_at_every_time", () => {
  const mats = materials({
    [PINK.polyp.upright]: strip(3, 3, 4, () => C0),
    [PINK.polyp.slight]: strip(3, 3, 4, () => C1),
    [PINK.polyp.strong]: strip(3, 3, 4, () => C2),
  });
  const set = setUp({ cells: [{ x: 1, y: 1 }], patches: [{ ext: 255, light: 200 }], mats });
  const want = polypColour(set.scene, C0);
  for (const got of over(TIMES, set, (cs) => px(cs.pixels, 3, 3))) near(got, want, "upright");
});

test("a_current_to_the_left_draws_the_mirrored_strong_strip", () => {
  // the strong strip has only its left column; the slight one (flutter) another colour
  const mats = materials({
    [PINK.polyp.slight]: strip(3, 3, 4, () => C1),
    [PINK.polyp.strong]: strip(3, 3, 4, () => C2, (_f, i) => i === 0),
  });
  const set = setUp({
    cells: [{ x: 1, y: 1 }],
    patches: [{ ext: 255, light: 200 }],
    colonies: [colony(1, 0, 0, 0, true, -0.5)],
    mats,
  });
  const strong = polypColour(set.scene, C2);
  const looks = over(TIMES, set, (cs) => [px(cs.pixels, 2, 3), px(cs.pixels, 4, 3)]);
  // mirrored: the strong colour only ever in the right column
  assert.ok(looks.every(([left]) => !same(left, strong)));
  assert.ok(looks.filter(([, right]) => same(right, strong)).length > TIMES.length / 2);
});

test("a_stalk_in_still_water_is_straight", () => {
  big(() => {
    // stalk, base and top drawn only in their left column
    const left = (w, h) => strip(w, h, 1, () => CREAM, (_f, i) => i === 0);
    const mats = materials({ [XENIA.stalk]: left(6, 12), [XENIA.stalkBase]: left(6, 4), [XENIA.stalkTop]: left(6, 4) });
    const set = stalkSetUp({ x: 4, baseY: 13, height: 6, mats });
    const want = xeniaColour(set.scene, CREAM);
    for (const rows of over(TIMES, set, (cs) => stalkColumns(cs, 4, 13, 6, want))) {
      assert.deepEqual(rows, new Array(12).fill(8));
    }
  });
});

test("a_stalk_in_a_current_leans_more_at_the_top", () => {
  big(() => {
    const left = (w, h) => strip(w, h, 1, () => CREAM, (_f, i) => i === 0);
    const mats = materials({ [XENIA.stalk]: left(6, 12), [XENIA.stalkBase]: left(6, 4), [XENIA.stalkTop]: left(6, 4) });
    const set = stalkSetUp({ x: 2, baseY: 14, height: 8, vx: 0.5, mats });
    const want = xeniaColour(set.scene, CREAM);
    for (const rows of over(TIMES, set, (cs) => stalkColumns(cs, 2, 14, 8, want))) {
      // rows from the foot up: never back, at the foot where it stands, to the right at the top
      assert.equal(rows[0], 4);
      for (let r = 1; r < rows.length; r++) assert.ok(rows[r] >= rows[r - 1], `rows ${rows}`);
      assert.ok(rows[rows.length - 1] > 4, `rows ${rows}`);
    }
  });
});

test("still_xenia_shows_one_pulse_frame", () => {
  big(() => {
    const mats = materials({ [XENIA.pulse.upright]: strip(12, 12, 6, (f) => COLOURS[f]) });
    const look = (cs) => px(cs.pixels, 8 + 3, 24 - 6);
    const still = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 255, pulse: 0, mats });
    const seen = new Set(over(TIMES, still, look).map(String));
    assert.equal(seen.size, 1);
    const frames = COLOURS.map((c) => String(xeniaColour(still.scene, c)));
    assert.ok(frames.includes([...seen][0]), `${[...seen][0]} is a pulse frame`);
    // a pulsing one beats through its frames (36 a minute: one beat in 1.7 s)
    const pulsing = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 255, pulse: 255, mats });
    const times = Array.from({ length: 40 }, (_, k) => 50 * k + 1);
    assert.ok(new Set(over(times, pulsing, look).map(String)).size >= 4);
  });
});

test("art_with_more_colours_than_a_palette_holds_is_named_once_on_the_console", () => {
  big(() => {
    const warned = [];
    const warn = console.warn;
    console.warn = (m) => warned.push(m);
    try {
      // 864 colours in one crown strip
      const mats = materials({ [XENIA.pulse.upright]: painted(72, 12, (x, y) => (y * 72 + x) / 1000) });
      const set = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 255, pulse: 255, mats });
      set.tank.frame = { step: 2, colonies: set.tank.frame.colonies };
      set.cs.draw(set.tank, set.corals, 100);
    } finally {
      console.warn = warn;
    }
    assert.equal(warned.length, 1, warned.join(" | "));
    assert.match(warned[0], /pulsing_xenia cream crown/);
  });
});

test("a_stalk_with_polyps_drawn_in_shows_buds", () => {
  big(() => {
    const mats = materials({
      [XENIA.pulse.upright]: strip(12, 12, 6, () => C1),
      [XENIA.bud]: strip(12, 12, 3, () => C2),
    });
    const look = (set) => px(set.cs.pixels, 8 + 3, 24 - 6);
    const shut = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 20, mats });
    near(look(shut), xeniaColour(shut.scene, C2), "bud");
    const open = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 255, mats });
    near(look(open), xeniaColour(open.scene, C1), "open");
  });
});

test("the_crown_has_as_many_polyps_as_the_stalk_has", () => {
  big(() => {
    // each polyp frame: one pixel, top row, at the attachment's column
    const mats = materials({ [XENIA.pulse.upright]: strip(12, 12, 6, () => C3, (_f, i, j) => i === 6 && j === 0) });
    for (const polyps of [1, 5, 12]) {
      const set = stalkSetUp({ x: 4, baseY: 14, height: 2, polyps, ext: 255, mats });
      // the stalk's top pixel row is 26; a frame's top row lies 11 above
      const want = xeniaColour(set.scene, C3);
      let n = 0;
      for (let x = 0; x < 32; x++) if (same(px(set.cs.pixels, x, 15), want)) n++;
      assert.equal(n, polyps, `${polyps} polyps`);
    }
  });
});

test("skeleton_pixels_are_the_same_at_every_time", () => {
  big(() => {
    const mats = materials({
      [PINK.polyp.slight]: strip(3, 3, 4, () => C1),
      [PINK.polyp.strong]: strip(3, 3, 4, () => C2),
    });
    // a dead colony, and a living one in a strong current: patches in row 2, a cell inside
    // the branch in row 1 that no polyp reaches
    const set = setUp({
      cells: [
        { x: 8, y: 8, colony: 0, flags: DEAD },
        { x: 9, y: 8, colony: 0, flags: DEAD },
        { x: 1, y: 2, colony: 1 },
        { x: 2, y: 2, colony: 1 },
        { x: 1, y: 1, colony: 1, flags: 0 },
      ],
      patches: [{ ext: 255 }, { ext: 255 }],
      colonies: [colony(1, 0, 0, 0, false), colony(2, 0, 0, 0, true, 0.5)],
      mats,
    });
    const still = [[16, 16], [17, 17], [19, 16], [2, 2], [3, 3]];
    const looks = over(TIMES, set, (cs) => still.map(([x, y]) => String(px(cs.pixels, x, y))));
    for (const l of looks) assert.deepEqual(l, looks[0]);
    // while the polyps do move: both strips are seen
    const polyps = new Set(over(TIMES, set, (cs) => String(px(cs.pixels, 3, 5))));
    assert.ok(polyps.has(String(polypColour(set.scene, C1))) && polyps.has(String(polypColour(set.scene, C2))));
  });
});

test("the_front_bed_is_drawn_without_the_coral_art_and_the_corals_come_with_it", () => {
  // front sand in the bottom row of cells (art rows 12 to 15); a stony patch at cell (1, 1)
  // and a xenia stalk at fine column 4, rows 4 and 5, in the rock layer
  const front = new Uint8Array(W * H);
  front.fill(2, (H - 1) * W);
  const opaque = (m) => strip(m.width, m.height, 1, () => CREAM);
  const art = () => materials({
    [PINK.polyp.upright]: strip(3, 3, 4, () => C1),
    [XENIA.stalk]: opaque({ width: 6, height: 12 }),
    [XENIA.stalkBase]: opaque({ width: 6, height: 4 }),
    [XENIA.stalkTop]: opaque({ width: 6, height: 4 }),
  });
  const cells = [{ x: 1, y: 1, colony: 0 }];
  for (const y of [4, 5]) for (const x of [4, 5, 6]) cells.push({ x, y, colony: 1, flags: PATCH | SOFT });
  const tank = (mats) => setUp({
    cells,
    stalks: [{ colony: 1, x: 4, baseY: 5, height: 2 }],
    patches: cells.map(() => ({ ext: 255, light: 200 })),
    colonies: [colony(1, 0, 0), colony(2, 1, 0)],
    front,
    mats,
  });
  const withArt = tank(art());
  const without = tank(null);
  const bed = [];
  for (let y = 12; y < 16; y++) for (let x = 0; x < 16; x++) bed.push([x, y]);
  const coral = [[2, 2], [3, 3], [8, 8], [12, 11]];
  for (const [x, y] of bed) assert.deepEqual(px(without.cs.pixels, x, y), px(withArt.cs.pixels, x, y), `bed ${x}, ${y}`);
  assert.notDeepEqual(px(without.cs.pixels, 4, 12), px(without.scene.pixels, 4, 12));
  for (const [x, y] of coral) {
    assert.deepEqual(px(without.cs.pixels, x, y), px(without.scene.pixels, x, y), `no coral at ${x}, ${y}`);
    assert.notDeepEqual(px(withArt.cs.pixels, x, y), px(withArt.scene.pixels, x, y), `coral at ${x}, ${y}`);
  }
  // the art arrives: the next draw shows the corals as the tank drawn with art from the start
  without.cs.setMaterials(art());
  without.cs.draw(without.tank, without.corals, 0);
  assert.deepEqual(without.cs.pixels, withArt.cs.pixels);
});

test("a_coral_scene_is_made_before_the_art_and_given_it_when_it_comes", () => {
  const { scene, tank } = setUp();
  let art = null;
  const first = coralSceneOf(null, scene, tank.hello, () => art);
  assert.ok(first.coralScene instanceof CoralScene);
  assert.equal(first.coralScene.materials, null);
  assert.equal(first.gotArt, false);
  assert.equal(coralSceneOf(first.coralScene, scene, tank.hello, () => art).gotArt, false);
  art = materials();
  const second = coralSceneOf(first.coralScene, scene, tank.hello, () => art);
  assert.equal(second.coralScene, first.coralScene);
  assert.equal(second.gotArt, true);
  assert.equal(second.coralScene.materials, art);
  const third = coralSceneOf(second.coralScene, scene, tank.hello, () => materials());
  assert.equal(third.gotArt, false);
  assert.equal(third.coralScene.materials, art);
});

test("a_still_crown_keeps_its_frame_while_another_top_patch_comes_and_goes", () => {
  big(() => {
    const mats = materials({ [XENIA.pulse.upright]: strip(12, 12, 6, (f) => COLOURS[f]) });
    const set = stalkSetUp({ x: 4, baseY: 13, height: 2, polyps: 1, ext: 255, pulse: 255, mats });
    // the crown follows the first top patch (patch 0): it stands still, the others pulse
    const still = stateBytes([0, 1, 2, 3, 4, 5].map((p) => ({ ext: 255, pulse: p === 0 ? 0 : 255, light: 200 })));
    set.corals.setState(parseState(still, set.corals.shapes), 0);
    // patch 2 of the top row drops out of the state on every other draw
    const at = set.corals.at.bind(set.corals);
    let k = 0;
    set.corals.at = (ms) => {
      const o = at(ms);
      o.has[2] = k++ % 2;
      return o;
    };
    const seen = new Set(over(TIMES.map((t) => t + 20000), set, (cs) => String(px(cs.pixels, 8 + 3, 24 - 6))));
    assert.equal(seen.size, 1);
  });
});

test("parts_at_the_picture_edges_are_cut_off_not_wrapped", () => {
  const opaque = (w, h, n = 1) => strip(w, h, n, () => C1);
  const mats = materials({
    [PINK.polyp.upright]: opaque(3, 3, 4),
    [PINK.polyp.strong]: opaque(3, 3, 4),
    [PINK.polyp.slight]: opaque(3, 3, 4),
    [XENIA.stalk]: opaque(6, 12),
    [XENIA.stalkBase]: opaque(6, 4),
    [XENIA.stalkTop]: opaque(6, 4),
    [XENIA.pulse.upright]: opaque(12, 12, 6),
    [XENIA.pulse.slight]: opaque(12, 12, 6),
    [XENIA.pulse.strong]: opaque(12, 12, 6),
  });
  const untouched = (set, spots, what) => {
    for (const [x, y] of spots) assert.deepEqual(px(set.cs.pixels, x, y), px(set.scene.pixels, x, y), `${what}: ${x}, ${y}`);
  };
  // a polyp on the last cell reaches past the right and lower edges: nothing on row 15's left
  const polyp = setUp({ cells: [{ x: 7, y: 7 }], patches: [{ ext: 255 }], mats });
  untouched(polyp, [[0, 15], [0, 14], [1, 15]], "polyp");
  // a crown above row 0 (a stalk whose top row is fine row 0)
  const crown = stalkSetUp({ x: 3, baseY: 1, height: 2, polyps: 5, mats });
  untouched(crown, [[0, 15], [15, 15], [8, 15]], "crown");
  // stalks leaning strongly out of the picture at either side, in a strong current
  big(() => {
    const left = stalkSetUp({ x: 0, baseY: 15, height: 12, vx: -0.5, mats });
    const right = stalkSetUp({ x: 13, baseY: 15, height: 12, vx: 0.5, mats });
    for (const t of TIMES) {
      left.cs.draw(left.tank, left.corals, t);
      right.cs.draw(right.tank, right.corals, t);
      const rows = Array.from({ length: 24 }, (_, r) => 31 - r);
      untouched(left, rows.map((y) => [31, y]).concat(rows.map((y) => [28, y])), "left stalk");
      untouched(right, rows.map((y) => [0, y]).concat(rows.map((y) => [3, y])), "right stalk");
    }
  });
});

test("a_state_after_new_art_recolours_only_what_changed", () => {
  const { tank, corals, cs } = setUp({ cells: [{ x: 1, y: 1 }, { x: 5, y: 1 }], patches: [{}, {}] });
  // another form: everything coloured anew once
  tank.frame = { step: 2, colonies: [colony(1, 0, 1)] };
  cs.draw(tank, corals, 10);
  let coloured = 0;
  const colourCell = cs.colourCell.bind(cs);
  cs.colourCell = (i) => {
    coloured++;
    colourCell(i);
  };
  // the same bytes again, then one patch changed
  corals.setState(parseState(stateBytes([{}, {}]), corals.shapes), 20);
  cs.draw(tank, corals, 30);
  assert.equal(coloured, 0);
  corals.setState(parseState(stateBytes([{}, { light: 50 }]), corals.shapes), 40);
  cs.draw(tank, corals, 50);
  assert.equal(coloured, 1);
});

// A xenia colony (colony row 0, species 1) of one stalk at fine column x, standing on fine
// row baseY, `height` rows: every cell of it a patch with ext, pulse, sym 255 and light 200.
function stalkSetUp({ x, baseY, height, polyps = 0, ext = 255, pulse = 0, vx = 0, mats }) {
  const cells = [];
  for (let y = baseY + 1 - height; y <= baseY; y++) for (let i = 0; i < 3; i++) cells.push({ x: x + i, y, flags: PATCH | SOFT });
  return setUp({
    cells,
    stalks: [{ x, baseY, height, polyps }],
    patches: cells.map(() => ({ ext, pulse, light: 200 })),
    colonies: [colony(1, 1, 0, 0, true, vx)],
    mats,
  });
}
// Per pixel row of the stalk from its foot up, the column where the colour `want` is (the
// leftmost; -1 none).
function stalkColumns(cs, x, baseY, height, want) {
  const out = [];
  for (let r = 0; r < 2 * height; r++) {
    const y = 2 * baseY + 1 - r;
    let at = -1;
    for (let c = 0; c < PX && at < 0; c++) if (same(px(cs.pixels, c, y), want)) at = c;
    out.push(at);
  }
  return out;
}
