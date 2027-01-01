// Corals as rounded bodies in the tank's picture: coralscene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CoralScene, coralSceneOf, polypCount, CORAL_PX, tissueReflectance } from "../client/js/coralscene.js";
import { Corals, parseShapes, parseState } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";
import { DEPTH, project, scaleAt } from "../client/js/projection.js";
import { REFLECTANCE } from "../client/js/palette.js";
import { srgbByte } from "../client/js/colour.js";
import { parseAnimals } from "../client/js/animals.js";
import { depthOf, drawPlace } from "../client/js/animalplace.js";

// The exposure the expected values below were made for: the fixtures' light is the full
// reference lamp at the surface, where the palette's EXPOSURE is set for the default lamp at
// half of it (palette.js).
const FIXTURE_EXPOSURE = 2.2;

const W = 20;
const H = 90;
const PW = W * 4;
const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(100);
const PATCH = 1;
const SOFT = 2;
const DEAD = 8;
const PINK = SPRITES.pocillopora.pink;
const GREEN = SPRITES.pocillopora.green;
const XENIA = SPRITES.xenia.cream;

const bands = (v) => (typeof v === "number" ? new Array(B).fill(v) : v);
function flat(w, h, refl, alpha = 255) {
  const m = { width: w, height: h, refl: new Float32Array(w * h * B), alpha: new Uint8Array(w * h).fill(alpha) };
  for (let i = 0; i < w * h; i++) m.refl.set(bands(refl), i * B);
  return m;
}
const BROWN = BAND_NM.map((nm) => 0.15 + (0.45 * (nm - 390)) / 300);
const CREAM = BAND_NM.map((nm) => 0.6 + nm / 3000);
const RED = {
  absorb_nm: 560, absorb_width_nm: 25, emit_nm: 590, emit_width_nm: 25,
  quantum_yield: 0.1, peak_m2_per_mol_c: 0.2,
};
const baseSpecies = () => [
  { name: "pocillopora_damicornis", plan: "StonyBranching", host_c_m2: 1.5, forms: [{ name: "pink", pigments: [] }, { name: "green", pigments: [] }] },
  { name: "pulsing_xenia", plan: "SoftStalked", host_c_m2: 1.5, soft: { stalk_width_cells: 3, polyps_max: 12 }, forms: [{ name: "cream", pigments: [] }] },
];
function hello(species = baseSpecies()) {
  return {
    protocol: 16, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W, height: H, slabs: 8, band_centres_nm: BAND_NM, band_full_umol: FULL,
    scatter: 0.3, scatter_reach: 3, species,
  };
}
function materials(over = {}) {
  const m = {
    [PINK.swatch]: flat(8, 8, BROWN),
    [GREEN.swatch]: flat(8, 8, BROWN),
    [XENIA.swatch]: flat(8, 8, CREAM),
  };
  return Object.assign(m, over);
}

function shapesBytes(cells, tips = [], stalks = []) {
  const b = [];
  const u16 = (v) => b.push(v & 255, v >> 8);
  b.push(cells.length & 255, (cells.length >> 8) & 255, 0, 0);
  for (const c of cells) {
    u16(c.x); u16(c.y); u16(c.colony ?? 0);
    b.push(c.layer ?? 0, c.flags ?? PATCH);
  }
  u16(stalks.length);
  for (const st of stalks) {
    u16(st.colony ?? 0); u16(st.steps.length);
    for (const [x, y] of st.steps) { u16(x); u16(y); }
    b.push(Math.round((st.angle ?? 0) * 127 / Math.PI) & 255);
  }
  u16(tips.length);
  for (const t of tips) { u16(t.colony ?? 0); u16(t.x); u16(t.y); b.push(t.dir ?? 0); }
  return Uint8Array.from(b);
}
function stateBytes(patches) {
  const b = new Uint8Array(21 * patches.length + (patches.length ? 1 : 0));
  patches.forEach((p, i) => {
    b[21 * i] = p.ext ?? 255;
    b[21 * i + 1] = p.pulse ?? 0;
    b[21 * i + 2] = p.sym ?? 255;
    b[21 * i + 3] = p.host ?? 127;
    b[21 * i + 4] = p.pigment ?? 255;
    b.set(bands(p.light ?? 200), 21 * i + 5);
  });
  return b;
}
const colony = (id, species = 0, form = 0, layer = 0, alive = true, vx = 0, extra = {}) =>
  ({ id, species, form, layer, cells: 1, alive, flow: [vx, 0, 0], ...extra });

function setUp({ cells = [], tips = [], stalks = [], patches = [], colonies = [colony(1)], kinds = null,
  front = null, light = 120, mats = materials(), species = baseSpecies(), emptyShapes = false, holes = [], options = {} } = {}) {
  const h = { ...hello(species), holes };
  // (the fixtures' light is the full reference lamp at the surface; FIXTURE_EXPOSURE is the
  // exposure their expected values were made for)
  const scene = new Scene(h, kinds, { grain: 0, rockTexture: 0, shafts: 0, exposure: FIXTURE_EXPOSURE, ...options });
  const lightPic = new Uint8Array(W * H * B).fill(light);
  scene.update(lightPic, new Uint8Array(kinds ? kinds.filter((k) => k !== 0).length * B : 0));
  const tank = { hello: h, frame: { step: 1, colonies, readings: {} }, light: lightPic,
    current: null, kinds: scene.kinds, frontKinds: front, shapes: null, coralState: null };
  const corals = new Corals();
  if (cells.length + tips.length + stalks.length > 0 || emptyShapes) {
    tank.shapes = parseShapes(shapesBytes(cells, tips, stalks));
    tank.coralState = parseState(stateBytes(patches), tank.shapes);
    corals.setShapes(tank.shapes, 0);
    corals.setState(tank.coralState, 0);
  }
  corals.setColonies(colonies, 0);
  const cs = new CoralScene(scene, h, mats, { grain: 0, rockTexture: 0, ...options });
  cs.draw(tank, corals, 0);
  return { scene, tank, corals, cs };
}
const px = (pixels, x, y) => Array.from(pixels.subarray((y * PW + x) * 4, (y * PW + x) * 4 + 3));
const same = (a, b) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
const changed = (set, x, y) => !same(px(set.cs.pixels, x, y), px(set.scene.pixels, x, y));
const brightness = (c) => c[0] + c[1] + c[2];
function shown(scene, light, refl) {
  const lin = new Float64Array(4);
  scene.converter.shown(Float64Array.from(bands(light)), Float64Array.from(refl), lin, 0);
  return [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
}
function bounds(set) {
  let x0 = PW, y0 = sceneHeight(set), x1 = -1, y1 = -1, n = 0;
  for (let y = 0; y < sceneHeight(set); y++) for (let x = 0; x < PW; x++) if (changed(set, x, y)) {
    x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); n++;
  }
  return { x0, x1, y0, y1, n };
}
const sceneHeight = (set) => set.scene.height;

function stairCells() {
  const cells = [];
  for (let y = 80; y < 104; y++) for (let x = 4; x < 28; x++) if (y - 80 >= x - 4) {
    cells.push({ x, y, layer: 1 });
  }
  return cells;
}

test("a_stony_coral_has_no_cell_stairs", () => {
  const cells = stairCells();
  const set = setUp({ cells, patches: cells.map(() => ({})), colonies: [colony(1, 0, 0, 1)] });
  assert.ok(bounds(set).n > 0, "the coral body is drawn");
  const made = set.cs.bodies[0];
  const at = (x, y) => x < 0 || y < 0 || x >= made.body.w || y >= made.body.h ? 0 : made.body.inside[y * made.body.w + x];
  // (two verrucae side by side on the outline make a level run of up to four pixels; a stair
  // of the cells, over several cells, is longer)
  const limit = Math.ceil(made.pxPerCell + 2);
  let checked = 0;
  for (let y = 2; y < made.body.h - 2; y++) {
    let run = 0;
    for (let x = 2; x < made.body.w - 2; x++) {
      if (at(x, y) && !at(x, y - 1)) { run++; checked++; assert.ok(run <= limit, `a level run of ${run}`); }
      else run = 0;
    }
  }
  for (let x = 2; x < made.body.w - 2; x++) {
    let run = 0;
    for (let y = 2; y < made.body.h - 2; y++) {
      if (at(x, y) && !at(x + 1, y)) run++;
      else { assert.ok(run <= limit, `an upright run of ${run}`); run = 0; }
    }
  }
  assert.ok(checked > 40, "the staircase outline was found");
  assert.ok(new Set(made.shade).size > 10, "the body is shaded");
});

test("its_colour_follows_its_patches", () => {
  const set = setUp({
    cells: [{ x: 8, y: 100 }, { x: 9, y: 100 }, { x: 10, y: 100 }, { x: 11, y: 100 }],
    patches: [{ sym: 0, light: 255 }, { sym: 0, light: 255 }, { sym: 255, light: 255 }, { sym: 255, light: 255 }],
    options: { shading: 0 },
  });
  const at = (x) => project(PW, (x + 0.5) * 2, 201, DEPTH.rock).map(Math.round);
  const pale = px(set.cs.pixels, ...at(8));
  const full = px(set.cs.pixels, ...at(11));
  assert.ok(brightness(pale) > brightness(full), `${pale} against ${full}`);
  assert.notDeepEqual(pale, full);
});

test("photoacclimation_changes_brownness_without_bleaching_the_host", () => {
  const white = new Float32Array(B).fill(1);
  const host = new Float32Array(B).fill(0.4);
  const brown = new Float32Array(B).fill(0.2);
  const noBrown = new Float32Array(B).fill(1);
  const colour = (sym, pigment, swatch) =>
    tissueReflectance(white, 0, host, 0, swatch, sym, pigment, new Float32Array(B));

  const healthyFullPigment = colour(255, 255, noBrown);
  const healthyLowPigment = colour(255, 59, noBrown);
  assert.deepEqual(healthyLowPigment, healthyFullPigment, "chlorophyll does not reveal skeleton");

  const brownFull = colour(255, 255, brown);
  const brownLow = colour(255, 59, brown);
  for (let b = 0; b < B; b++) assert.ok(brownLow[b] > brownFull[b], "less chlorophyll is less brown");

  const bleached = colour(59, 255, noBrown);
  for (let b = 0; b < B; b++) assert.ok(bleached[b] > healthyFullPigment[b], "density loss reveals skeleton");
});

test("chlorophyll_scales_symbiont_optical_depth_not_white_mixing", () => {
  const white = new Float32Array(B).fill(1);
  const swatch = Float32Array.from({ length: B }, (_, b) => 0.2 + 0.6 * b / (B - 1));
  const colour = (pigment) => tissueReflectance(white, 0, white, 0, swatch, 255, pigment, new Float32Array(B));
  const fifth = colour(51);
  const twoFifths = colour(102);
  for (let b = 0; b < B; b++) {
    const ratio = Math.log(twoFifths[b]) / Math.log(fifth[b]);
    assert.ok(Math.abs(ratio - 2) < 1e-5, `band ${b}: doubling chlorophyll doubles optical depth, ratio ${ratio}`);
  }
});

test("a_dead_colony_is_bare_skeleton", () => {
  const cells = [{ x: 8, y: 100, flags: DEAD }, { x: 9, y: 100, flags: DEAD }];
  const set = setUp({ cells, colonies: [colony(1, 0, 0, 0, false)], options: { shading: 0 } });
  const [x, y] = project(PW, 17, 201, DEPTH.rock).map(Math.round);
  const want = sceneHaze(set.scene, shown(set.scene, 120, REFLECTANCE.sand), y, DEPTH.rock).map(Math.round);
  assert.deepEqual(px(set.cs.pixels, x, y), want);
});

function sceneHaze(scene, colour, y, depth) {
  return scene.hazed(colour[0], colour[1], colour[2], y, depth);
}

test("the_crust_joins_coral_and_rock", () => {
  const cells = [{ x: 10, y: 100 }, { x: 10, y: 101 }];
  const kinds = new Uint8Array(W * H);
  // A broad rock face behind the foot makes the before/after comparison direct in picture pixels.
  for (let y = 50; y < 58; y++) for (let x = 3; x < 9; x++) kinds[y * W + x] = 1;
  const set = setUp({ cells, patches: [{}, {}], kinds, options: { shading: 0 } });
  const body = bounds(set);
  assert.ok(body.n > 0);
  let near = null;
  for (let y = Math.max(0, body.y0); y <= Math.min(set.scene.height - 1, body.y1 + 8) && !near; y++) {
    for (let x = Math.max(0, body.x0); x <= Math.min(PW - 1, body.x1 + 8); x++) {
      if (set.scene.faceAt(x, y) === "rockface" && changed(set, x, y)) { near = [x, y]; break; }
    }
  }
  assert.ok(near, "rock beside the foot takes the tissue colour");
  let far = null;
  for (let y = 0; y < set.scene.height && !far; y++) for (let x = 0; x < PW; x++) {
    if (set.scene.faceAt(x, y) === "rockface" && Math.hypot(x - near[0], y - near[1]) >= 6 && Math.hypot(x - near[0], y - near[1]) < 7) {
      if (!changed(set, x, y)) { far = [x, y]; break; }
    }
  }
  assert.ok(far, "rock six pixels away stays unchanged");
});

test("a_coral_in_the_dark_is_dark", () => {
  const lit = setUp({ cells: [{ x: 8, y: 100 }], patches: [{ light: 255 }] });
  const dark = setUp({ cells: [{ x: 8, y: 100 }], patches: [{ light: 0 }] });
  const [x, y] = project(PW, 17, 201, DEPTH.rock).map(Math.round);
  // black seen through the water: only the water's own light the haze mixes in
  assert.ok(brightness(px(dark.cs.pixels, x, y)) < 12 + brightness(dark.scene.hazed(0, 0, 0, y, DEPTH.rock)));
  assert.ok(brightness(px(dark.cs.pixels, x, y)) < brightness(px(lit.cs.pixels, x, y)) / 10);
});

test("the_polyps_of_a_glowing_form_glow_when_they_are_out", () => {
  const species = baseSpecies();
  species[0].forms[0].pigments = [{ ...RED, quantum_yield: 0 }];
  const glowing = baseSpecies();
  glowing[0].forms[0].pigments = [{ ...RED, quantum_yield: 0.5 }];
  const cells = [];
  for (let y = 96; y < 104; y++) for (let x = 6; x < 14; x++) cells.push({ x, y });
  const lit = (ext) => {
    const patches = cells.map(() => ({ light: 50, ext }));
    const plain = setUp({ cells, patches, species, options: { shading: 0 } });
    const glow = setUp({ cells, patches, species: glowing, options: { shading: 0 } });
    let n = 0;
    for (let y = 0; y < plain.scene.height; y++) for (let x = 0; x < PW; x++) {
      if ((x * 3 + y * 5) % 7 === 0 || !changed(plain, x, y)) continue;
      if (px(glow.cs.pixels, x, y)[0] > px(plain.cs.pixels, x, y)[0]) n++;
    }
    return n;
  };
  // the polyps add their own glow to the body's when they come out
  assert.ok(lit(255) > lit(0), "the polyps glow");
});

test("fluorescence_colours_all_living_tissue", () => {
  const species = baseSpecies();
  species[0].forms[0].pigments = [{ ...RED, quantum_yield: 0 }];
  const glowing = baseSpecies();
  glowing[0].forms[0].pigments = [{ ...RED, quantum_yield: 0.5 }];
  const cells = [];
  for (let y = 98; y < 102; y++) for (let x = 8; x < 12; x++) cells.push({ x, y });
  // (polyps in: the glow of the tissue alone)
  const patches = cells.map(() => ({ light: 50, ext: 0 }));
  const plain = setUp({ cells, patches, species, options: { shading: 0 } });
  const glow = setUp({ cells, patches, species: glowing, options: { shading: 0 } });
  let lit = 0;
  for (let y = 0; y < plain.scene.height; y++) for (let x = 0; x < PW; x++) {
    const a = px(plain.cs.pixels, x, y), b = px(glow.cs.pixels, x, y);
    if (!changed(plain, x, y)) continue;
    assert.ok(b[0] > a[0], `living tissue ${x}, ${y}: ${a} should fluoresce, not ${b}`);
    lit++;
  }
  assert.ok(lit > 0, "living tissue was drawn");
  const deadCells = cells.map((c) => ({ ...c, flags: DEAD }));
  const deadPlain = setUp({ cells: deadCells, colonies: [colony(1, 0, 0, 0, false)], species });
  const deadGlow = setUp({ cells: deadCells, colonies: [colony(1, 0, 0, 0, false)], species: glowing });
  assert.deepEqual(deadGlow.cs.pixels, deadPlain.cs.pixels);
});

function stalkCells(steps, colonyIndex = 0) {
  const cells = [];
  const seen = new Set();
  for (const [x, y] of steps) for (let dx = -1; dx <= 1; dx++) {
    const key = `${x + dx},${y}`;
    if (seen.has(key)) continue;
    seen.add(key);
    cells.push({ x: x + dx, y, colony: colonyIndex, flags: PATCH | SOFT });
  }
  return cells;
}
function xeniaSet({ steps, ext = 255, vx = 0, pulse = 0, sym = 255, pigment = 255, mats = materials(), species = baseSpecies() }) {
  const cells = stalkCells(steps);
  return setUp({ cells, stalks: [{ colony: 0, steps }], patches: cells.map(() => ({ ext, pulse, sym, pigment, light: 200 })),
    colonies: [colony(1, 1, 0, 0, true, vx)], mats, species });
}

test("a_xenia_stalk_follows_its_path", () => {
  const set = xeniaSet({ steps: [[10, 120], [10, 119], [11, 119], [12, 119]] });
  const [x, y] = project(PW, 25, 238, DEPTH.rock).map(Math.round);
  assert.equal(set.cs.colonyAt(x, y)?.stalk, 0, `the far end at ${x}, ${y} is drawn`);
  assert.ok(bounds(set).x1 >= x);
});

test("it_leans_with_the_current_and_droops_with_its_polyps_in", () => {
  const steps = Array.from({ length: 9 }, (_, i) => [10, 120 - i]);
  const still = bounds(xeniaSet({ steps }));
  const leaning = bounds(xeniaSet({ steps, vx: 0.5 }));
  const drooping = bounds(xeniaSet({ steps, ext: 0 }));
  assert.ok(leaning.x1 > still.x1, `${JSON.stringify(leaning)} against ${JSON.stringify(still)}`);
  assert.ok(drooping.y0 > still.y0, `${JSON.stringify(drooping)} against ${JSON.stringify(still)}`);
  const length = 2 * scaleAt(DEPTH.rock) * (steps.length - 1);
  // (and with its polyps in, the crown's stems and heads above the stalk's end are gone: a
  // stem's and a head's reach upward, about ten pixels)
  assert.ok(drooping.y0 - still.y0 <= Math.ceil(0.3 * length) + 10, `${drooping.y0 - still.y0} over ${length}: ${JSON.stringify(drooping)} against ${JSON.stringify(still)}`);
});

test("nothing_moves_in_still_water_with_polyps_out", () => {
  const set = xeniaSet({ steps: Array.from({ length: 6 }, (_, i) => [10, 120 - i]), pulse: 0 });
  assert.ok(bounds(set).n > 0, "the xenia body is drawn");
  const first = Uint8ClampedArray.from(set.cs.pixels);
  for (const ms of [100, 1000, 5000]) {
    set.cs.draw(set.tank, set.corals, ms);
    assert.deepEqual(set.cs.pixels, first);
  }
});

test("a_piece_adrift_is_drawn_at_its_depth", () => {
  const mats = materials();
  const atDepth = (depth) => setUp({
    colonies: [colony(20, 1, 0, 1, true, 0, { cells: 0, adrift: { x: 10, y: 45, depth } })],
    mats, emptyShapes: true,
  });
  const near = atDepth(0.1), far = atDepth(0.9);
  const nb = bounds(near), fb = bounds(far);
  assert.ok(nb.n > 0 && fb.n > 0);
  assert.ok(fb.n < nb.n, `${fb.n} against ${nb.n}`);
  const [nx, ny] = project(PW, 40, 180, 0.1).map(Math.round);
  const [fx, fy] = project(PW, 40, 180, 0.9).map(Math.round);
  assert.ok(changed(near, nx, ny));
  assert.ok(changed(far, fx, fy));
  const nearColour = px(near.cs.pixels, nx, ny);
  const farColour = px(far.cs.pixels, fx, fy);
  assert.ok(Math.abs(farColour[2] - nearColour[2]) > 2, `${farColour} against ${nearColour}`);
});

test("colonyAt_finds_the_front_coral_first_and_the_stalk", () => {
  const cells = [{ x: 8, y: 100, colony: 0, layer: 0 }, { x: 8, y: 100, colony: 1, layer: 1 }];
  const layered = setUp({ cells, patches: [{}, {}], colonies: [colony(1), colony(2, 0, 0, 1)] });
  assert.equal(typeof layered.cs.colonyAt, "function");
  const [x, y] = project(PW, 17, 201, DEPTH.front).map(Math.round);
  assert.deepEqual(layered.cs.colonyAt(x, y), { colony: 1, stalk: null });
  const steps0 = Array.from({ length: 5 }, (_, i) => [8, 120 - i]);
  const steps1 = Array.from({ length: 5 }, (_, i) => [14, 120 - i]);
  const softCells = [...stalkCells(steps0), ...stalkCells(steps1)];
  const soft = setUp({ cells: softCells, stalks: [{ colony: 0, steps: steps0 }, { colony: 0, steps: steps1 }],
    patches: softCells.map(() => ({})), colonies: [colony(3, 1)] });
  const [sx, sy] = project(PW, 29, 237, DEPTH.rock).map(Math.round);
  assert.deepEqual(soft.cs.colonyAt(sx, sy), { colony: 0, stalk: 1 });
});

test("the_polyp_count_uses_the_path_and_its_species_cap", () => {
  const stalk = { steps: Array.from({ length: 12 }, (_, i) => [10, 120 - i]) };
  assert.equal(polypCount(stalk, { soft: { polyps_max: 3 } }), 3);
  assert.equal(polypCount(stalk, { soft: { polyps_max: 20 } }), 8);
  assert.equal(polypCount(stalk, { plan: "SoftStalked" }), 8);
  assert.equal(polypCount({ steps: stalk.steps.slice(0, 3) }, { soft: { polyps_max: 12 } }), 3);
});

test("the_five_argument_draw_returns_the_same_picture", () => {
  const set = setUp({ cells: [{ x: 8, y: 100 }], patches: [{}] });
  assert.equal(set.cs.draw.length, 5);
  const old = Uint8ClampedArray.from(set.cs.pixels);
  const got = set.cs.draw(set.scene, set.corals.shapes, set.corals.at(0), set.tank.frame, 0);
  assert.equal(got, set.cs.pixels);
  assert.deepEqual(got, old);
});

test("the_five_argument_draw_sees_a_new_state", () => {
  const set = setUp({ cells: [{ x: 8, y: 100 }], patches: [{ light: 200 }] });
  set.cs.draw(set.scene, set.corals.shapes, set.corals.at(0), set.tank.frame, 0);
  set.corals.setState(parseState(stateBytes([{ light: 0 }]), set.corals.shapes), 1);
  set.cs.draw(set.scene, set.corals.shapes, set.corals.at(1), set.tank.frame, 0.001);
  const [x, y] = project(PW, 17, 201, DEPTH.rock).map(Math.round);
  assert.ok(brightness(px(set.cs.pixels, x, y)) < 12 + brightness(set.scene.hazed(0, 0, 0, y, DEPTH.rock)));
});

test("a_coral_scene_is_made_before_the_art_and_given_it_when_it_comes", () => {
  const { scene, tank } = setUp();
  let art = null;
  const first = coralSceneOf(null, scene, tank.hello, () => art);
  assert.ok(first.coralScene instanceof CoralScene);
  assert.equal(first.coralScene.materials, null);
  assert.equal(first.gotArt, false);
  art = materials();
  const second = coralSceneOf(first.coralScene, scene, tank.hello, () => art);
  assert.equal(second.coralScene, first.coralScene);
  assert.equal(second.gotArt, true);
  assert.equal(second.coralScene.materials, art);
});

// ---- The look, as seen on the screen of 2026-12-06 (task 16b) ----

// Pixels where the coral scene drew colony `col` (any stalk), from colonyAt.
function drawnOf(set, col) {
  const out = [];
  for (let y = 0; y < set.scene.height; y++) for (let x = 0; x < PW; x++) {
    const hit = set.cs.colonyAt(x, y);
    if (hit && hit.colony === col && changed(set, x, y)) out.push([x, y]);
  }
  return out;
}
function closeArray(actual, expected) {
  assert.equal(actual.length, expected.length);
  for (let i = 0; i < actual.length; i++) assert.ok(Math.abs(actual[i] - expected[i]) < 2e-5, `${actual[i]} against ${expected[i]} at ${i}`);
}

test("stony_tissue_and_polyps_use_density_and_pigment_independently", () => {
  const cells = [];
  for (let y = 98; y < 102; y++) for (let x = 8; x < 12; x++) cells.push({ x, y });
  const white = new Float32Array(B).fill(1);
  for (const sym of [255, 59]) {
    const set = setUp({
      cells,
      patches: cells.map(() => ({ sym, pigment: 59, ext: 255, light: 255 })),
      options: { shading: 0 },
    });
    const tissue = tissueReflectance(REFLECTANCE.sand, 0, white, 0, BROWN, sym, 59, new Float32Array(B));
    const values = set.cs.bodies[0].values;
    const cell = Array.from({ length: values.length / 37 }, (_, k) => k).find((k) => values[37 * k + 34] === 1);
    assert.notEqual(cell, undefined, "a living stony cell has a colour");
    closeArray(values.subarray(37 * cell, 37 * cell + B), tissue);

    const polyp = tissueReflectance(white, 0, white, 0, BROWN, 0.4 * sym, 59, new Float32Array(B));
    const expected = new Float64Array(4);
    set.cs.shownLin(Float32Array.from(bands(255)), polyp, expected, 0, null);
    const siteLin = set.cs.bodies[0].siteLin;
    const site = Array.from({ length: siteLin.length / 3 }, (_, k) => k).find((k) => siteLin[3 * k] > 0);
    assert.notEqual(site, undefined, "an extended polyp has a colour");
    closeArray(siteLin.subarray(3 * site, 3 * site + 3), expected.subarray(0, 3));
  }
});

test("a_xenia_stalk_uses_density_and_pigment_independently", () => {
  const steps = Array.from({ length: 6 }, (_, i) => [10, 120 - i]);
  const white = new Float32Array(B).fill(1);
  for (const sym of [255, 59]) {
    const set = xeniaSet({ steps, sym, pigment: 59 });
    const tissue = tissueReflectance(white, 0, white, 0, CREAM, sym, 59, new Float32Array(B));
    const expected = new Float64Array(4);
    set.cs.shownLin(Float32Array.from(bands(200)), tissue, expected, 0, null);
    const tones = set.cs.stalkBodies[0].toneLin;
    for (let k = 0; k < steps.length; k++) closeArray(tones.subarray(3 * k, 3 * k + 3), expected.subarray(0, 3));
  }
});

// The number of 8-connected regions of a list of pixels.
function regions(list) {
  const key = (x, y) => y * 100000 + x;
  const left = new Set(list.map(([x, y]) => key(x, y)));
  let n = 0;
  for (const [x0, y0] of list) {
    if (!left.has(key(x0, y0))) continue;
    n++;
    const stack = [[x0, y0]];
    left.delete(key(x0, y0));
    while (stack.length) {
      const [x, y] = stack.pop();
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
        const k = key(x + i, y + j);
        if (left.has(k)) { left.delete(k); stack.push([x + i, y + j]); }
      }
    }
  }
  return n;
}

// A stalk grown sideways out of a rock face to the left, as the shop frag on the screen: 17
// steps, three fine cells across (above and below its steps), lit by the simulation on its top
// side only (the cells inside and under it shadowed), its polyps half in, in a current.
function sidewaysXenia({ ext = 128, vx = -0.07, pulse = 0 } = {}) {
  const steps = Array.from({ length: 17 }, (_, i) => [30 - i, 100]);
  const cells = [];
  for (const [x, y] of steps) for (const dy of [-1, 0, 1]) cells.push({ x, y: y + dy, colony: 0, flags: PATCH | SOFT });
  const light = (c) => (c.y === 99 ? 145 : c.y === 101 ? 40 : 0);
  const kinds = new Uint8Array(W * H);
  for (let y = 45; y < 56; y++) for (let x = 16; x < 20; x++) kinds[y * W + x] = 1;
  return setUp({ cells, stalks: [{ colony: 0, steps, angle: -Math.PI / 2 }], kinds,
    patches: cells.map((c) => ({ ext, pulse, light: light(c) })),
    colonies: [colony(1, 1, 0, 0, true, vx)] });
}

test("a_sideways_stalk_is_one_body_and_never_black", () => {
  const set = sidewaysXenia();
  const drawn = drawnOf(set, 0);
  assert.ok(drawn.length > 60, `${drawn.length} pixels drawn`);
  assert.equal(regions(drawn), 1, "the stalk and its crown are one connected body");
  const b = drawn.map(([x, y]) => brightness(px(set.cs.pixels, x, y)));
  const top = Math.max(...b);
  const low = Math.min(...b);
  assert.ok(low >= 0.2 * top, `its darkest pixel ${low} against its brightest ${top}`);
});

test("a_stalks_sway_bends_it_without_tearing", () => {
  // In a strong current and with the polyps in, the stalk bends; it stays one body, its foot
  // stays where it was, and it is no thinner anywhere than three pixels across.
  const still = sidewaysXenia({ ext: 255, vx: 0 });
  const bentSet = sidewaysXenia({ ext: 0, vx: -0.5 });
  const a = drawnOf(still, 0), b = drawnOf(bentSet, 0);
  assert.equal(regions(b), 1);
  const [fx, fy] = project(PW, 59, 201, DEPTH.rock).map(Math.round);
  assert.ok(bentSet.cs.colonyAt(fx, fy)?.colony === 0, "the foot stays");
  const far = (list) => list.reduce((m, [x, y]) => (x < m[0] ? [x, y] : m), [1e9, 0]);
  assert.notDeepEqual(far(a), far(b), "the far end moved");
  // across the stalk (upright columns here) at least three pixels in the middle third
  const cols = new Map();
  for (const [x] of b) cols.set(x, (cols.get(x) || 0) + 1);
  const xs = [...cols.keys()].sort((p, q) => p - q);
  const mid = xs.slice(Math.floor(xs.length / 3), Math.floor((2 * xs.length) / 3));
  for (const x of mid) assert.ok(cols.get(x) >= 3, `column ${x} holds ${cols.get(x)} pixels`);
});

test("neighbouring_stalks_merge_into_one_clump_at_their_feet", () => {
  const s0 = Array.from({ length: 10 }, (_, i) => [12, 120 - i]);
  const s1 = Array.from({ length: 10 }, (_, i) => [16, 120 - i]);
  const cells = [...stalkCells(s0), ...stalkCells(s1)];
  const set = setUp({ cells, stalks: [{ colony: 0, steps: s0 }, { colony: 0, steps: s1 }],
    patches: cells.map(() => ({ light: 200 })), colonies: [colony(3, 1)] });
  // the row at the feet is filled between the two stalks
  const [x0, y] = project(PW, 2 * 12 + 1, 2 * 120 + 1, DEPTH.rock).map(Math.round);
  const [x1] = project(PW, 2 * 16 + 1, 2 * 120 + 1, DEPTH.rock).map(Math.round);
  for (let x = x0; x <= x1; x++) assert.ok(set.cs.colonyAt(x, y)?.colony === 0, `the clump at ${x}, ${y}`);
});

// A crown at the top of an upright stalk, sampled on rings around the middle of the crown: how
// many separate arms cross a ring (the arms' tips are the lobes of the open head's rim).
function armsOnRing(set, endY) {
  const crown = drawnOf(set, 0).filter(([, y]) => y < endY - 1);
  if (crown.length === 0) return { arms: 0, crown };
  const cx = crown.reduce((s, p) => s + p[0], 0) / crown.length + 0.5;
  const cy = crown.reduce((s, p) => s + p[1], 0) / crown.length + 0.5;
  const isCrown = new Set(crown.map(([x, y]) => `${x},${y}`));
  let best = 0;
  for (const r of [2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6, 6.5, 7]) {
    const ring = [];
    for (let a = 0; a < 360; a += 4) {
      const x = Math.floor(cx + r * Math.cos((a * Math.PI) / 180)), y = Math.floor(cy + r * Math.sin((a * Math.PI) / 180));
      ring.push(isCrown.has(`${x},${y}`));
    }
    let runs = 0;
    for (let i = 0; i < ring.length; i++) if (ring[i] && !ring[(i + ring.length - 1) % ring.length]) runs++;
    best = Math.max(best, runs);
  }
  return { arms: best, crown };
}

test("a_xenia_polyp_opens_eight_feathered_arms_and_closes_to_a_fist", () => {
  const species = baseSpecies();
  species[1].soft.polyps_max = 1;
  const mats = materials();
  const steps = Array.from({ length: 10 }, (_, i) => [10, 120 - i]);
  const set = xeniaSet({ steps, ext: 255, pulse: 255, mats, species });
  const [, endY] = project(PW, 21, 2 * 111, DEPTH.rock).map(Math.round);
  // over a beat: the most open and the most closed look
  let open = null, shut = null;
  for (let ms = 0; ms < 2000; ms += 50) {
    set.cs.draw(set.tank, set.corals, ms);
    const got = armsOnRing(set, endY);
    if (!open || got.crown.length > open.crown.length) open = got;
    if (!shut || got.crown.length < shut.crown.length) shut = got;
  }
  // (of the eight, those above the stalk's end are counted; the lower ones lie over the stalk)
  assert.ok(open.arms >= 5, `the open crown shows ${open.arms} arms`);
  const span = (list) => Math.max(...list.map((p) => p[0])) - Math.min(...list.map((p) => p[0])) + 1;
  assert.ok(span(open.crown) >= 8 && span(open.crown) <= 14, `the open crown is ${span(open.crown)} pixels across`);
  assert.ok(shut.crown.length < 0.6 * open.crown.length, `closed ${shut.crown.length} against open ${open.crown.length}`);
});

test("a_crown_holds_its_polyps_as_distinct_bodies_not_in_unison", () => {
  // Ten polyps (a stalk of 17 steps): over a beat the crown's size changes, but never all of
  // it at once: some polyps open while others close.
  const steps = Array.from({ length: 17 }, (_, i) => [10, 130 - i]);
  const set = xeniaSet({ steps, ext: 255, pulse: 255 });
  const sizes = [];
  for (let ms = 0; ms < 1700; ms += 100) {
    set.cs.draw(set.tank, set.corals, ms);
    sizes.push(drawnOf(set, 0).length);
  }
  const lo = Math.min(...sizes), hi = Math.max(...sizes);
  assert.ok(hi > lo, "the crown moves with the pulse");
  assert.ok(lo > 0.75 * hi, `not in unison: ${lo} to ${hi} pixels`);
});

// The shop frag of Pocillopora as the tank on the screen holds it: a trunk forking into two
// lobes with two growing tips each (the server's cells, moved), on a rock with a one-cell knob
// under the frag's foot.
const FRAG_ROWS = [
  "....#.....#....",
  "...#o#...#o#...",
  "..#ooo#.#ooo#..",
  ".#oooo#.#oooo#.",
  "..#ooo#.#ooo#..",
  "...#ooo#ooo#...",
  "...#ooooooo#...",
  "....#ooooo#....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  ".....#ooo#.....",
  "......#o#......",
  ".......#.......",
];
const FRAG_TIPS = [[3, 3, 1], [4, 2, 0], [10, 2, 0], [11, 3, 2]];
function pocilloporaFrag({ x0 = 13, y0 = 83, layer = 0, rock = true, behind = false, shading = 1, light = 120, ext = 255 } = {}) {
  const cells = [];
  FRAG_ROWS.forEach((row, j) => [...row].forEach((ch, i) => {
    if (ch === ".") return;
    cells.push({ x: x0 + i, y: y0 + j, layer, flags: ch === "#" ? PATCH : 0 });
  }));
  const tips = FRAG_TIPS.map(([i, j, dir]) => ({ colony: 0, x: x0 + i, y: y0 + j, dir }));
  // the foot (fine cell x0 + 7, y0 + 16) stands in one environment cell; the rock's knob is
  // the one cell under it, with wider rock below
  const kinds = new Uint8Array(W * H);
  if (rock) {
    const fx = (x0 + 7) >> 1, fy = (y0 + 16) >> 1;
    kinds[(fy + 1) * W + fx] = 1;
    for (let y = fy + 2; y < fy + 12; y++) for (let x = fx - 3; x <= fx + 3; x++) kinds[y * W + x] = 1;
  }
  // a broad rock behind the whole frag
  if (behind) for (let y = (y0 >> 1) - 3; y < (y0 >> 1) + 16; y++) for (let x = (x0 >> 1) - 3; x < (x0 >> 1) + 12; x++) kinds[y * W + x] = 1;
  const patches = cells.filter((c) => c.flags & PATCH).map(() => ({ light, ext }));
  return setUp({ cells, tips, patches, kinds, colonies: [colony(1, 0, 0, layer)], options: { shading } });
}

test("a_stony_colony_has_a_knobbly_outline", () => {
  const set = pocilloporaFrag({ rock: false });
  const drawn = new Set(drawnOf(set, 0).map(([x, y]) => `${x},${y}`));
  const has = (x, y) => drawn.has(`${x},${y}`);
  // knobs: outline pixels that stick out, with at least five of their eight neighbours outside
  let knobs = 0, outline = 0;
  for (const k of drawn) {
    const [x, y] = k.split(",").map(Number);
    let outside = 0;
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) if ((i || j) && !has(x + i, y + j)) outside++;
    if (outside > 0) outline++;
    if (outside >= 5) knobs++;
  }
  assert.ok(outline > 40, `${outline} outline pixels`);
  assert.ok(knobs >= 0.1 * outline, `${knobs} knobs on an outline of ${outline}`);
});

test("a_stony_colony_is_dotted_with_corallites", () => {
  // (the polyps in: out, they cover the corallites)
  const set = pocilloporaFrag({ rock: false, ext: 0 });
  const drawn = drawnOf(set, 0);
  const isIn = new Set(drawn.map(([x, y]) => `${x},${y}`));
  let dots = 0;
  for (const [x, y] of drawn) {
    const v = brightness(px(set.cs.pixels, x, y));
    const around = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    if (!around.every(([i, j]) => isIn.has(`${x + i},${y + j}`))) continue;
    if (around.every(([i, j]) => brightness(px(set.cs.pixels, x + i, y + j)) > 1.12 * v)) dots++;
  }
  // (most of the surface is the shaded sides of its branches: about one point to a branch)
  assert.ok(dots >= drawn.length / 35, `${dots} dark points on ${drawn.length} pixels`);
});

test("a_stony_colony_with_its_polyps_out_is_fuzzier_and_paler_than_with_them_in", () => {
  const at = (ext) => pocilloporaFrag({ rock: false, shading: 0, ext });
  const shut = at(0), half = at(128), out = at(255);
  const n = (set) => drawnOf(set, 0).length;
  // the tentacles reach beyond the outline, further the further they are out
  assert.ok(n(shut) < n(half) && n(half) < n(out), `pixels of the colony: ${n(shut)}, ${n(half)}, ${n(out)}`);
  // the polyps, with fewer symbionts than the tissue, are paler than it
  const mean = (set) => {
    const list = drawnOf(shut, 0);
    return list.reduce((sum, [x, y]) => sum + brightness(px(set.cs.pixels, x, y)), 0) / list.length;
  };
  assert.ok(mean(out) > 1.01 * mean(shut), `the colony's mean ${mean(out).toFixed(1)} out, ${mean(shut).toFixed(1)} in`);
  // and a little more out changes the picture: no polyp switches on and off alone
  const almost = at(240);
  let differ = 0;
  for (const [x, y] of drawnOf(out, 0)) if (brightness(px(almost.cs.pixels, x, y)) !== brightness(px(out.cs.pixels, x, y))) differ++;
  assert.ok(differ > 20, `${differ} pixels differ between 240 and 255 out`);
});

test("every_growing_tip_shows_as_a_blunt_paler_branch_end", () => {
  // (without the shade, which lights the tops of the branches anyway, and with the polyps in)
  const set = pocilloporaFrag({ rock: false, shading: 0, ext: 0 });
  const drawn = drawnOf(set, 0);
  const mean = drawn.reduce((s, [x, y]) => s + brightness(px(set.cs.pixels, x, y)), 0) / drawn.length;
  const ways = [[0, -1], [-Math.SQRT1_2, -Math.SQRT1_2], [Math.SQRT1_2, -Math.SQRT1_2]];
  for (const [i, j, dir] of FRAG_TIPS) {
    // the branch reaches a cell beyond its tip cell's middle, in the tip's way
    const tx = 2 * (13 + i + 0.5) + 2 * ways[dir][0], ty = 2 * (83 + j + 0.5) + 2 * ways[dir][1];
    const [ex, ey] = project(PW, tx, ty, DEPTH.rock);
    const near = drawn.filter(([x, y]) => Math.hypot(x + 0.5 - ex, y + 0.5 - ey) <= 1.5);
    assert.ok(near.length > 0, `tip ${i}, ${j} reaches ${ex.toFixed(1)}, ${ey.toFixed(1)}`);
    const there = near.reduce((s, [x, y]) => s + brightness(px(set.cs.pixels, x, y)), 0) / near.length;
    // (the branches between the tips have paler ends too, so the mean is higher than the tissue's)
    assert.ok(there > 1.05 * mean, `tip ${i}, ${j}: ${there.toFixed(0)} against the colony's ${mean.toFixed(0)}`);
  }
});

test("every_cell_of_a_stony_colony_is_drawn", () => {
  const set = pocilloporaFrag({ rock: false });
  FRAG_ROWS.forEach((row, j) => [...row].forEach((ch, i) => {
    if (ch === ".") return;
    const [x, y] = project(PW, 2 * (13 + i) + 1, 2 * (83 + j) + 1, DEPTH.rock).map(Math.floor);
    let hit = false;
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if (set.cs.colonyAt(x + dx, y + dy)?.colony === 0) hit = true;
    assert.ok(hit, `cell ${i}, ${j} is drawn`);
  }));
});

// Whether a pixel of colony 0's body drawn over water (not its crust on the rock) touches (8
// neighbours) a pixel the scene draws as rock face: no water lies between them.
function touchesRock(set) {
  for (const [x, y] of drawnOf(set, 0)) {
    if (set.scene.faceAt(x, y) === "rockface") continue;
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) if (set.scene.faceAt(x + i, y + j) === "rockface") return true;
  }
  return false;
}
// A map of the picture around colony 0 for messages: # its pixels over water, + over rock
// face, r rock face, . water.
function mapOf(set) {
  const drawn = drawnOf(set, 0);
  const x0 = Math.min(...drawn.map((p) => p[0])) - 3, x1 = Math.max(...drawn.map((p) => p[0])) + 3;
  const y0 = Math.min(...drawn.map((p) => p[1])) - 3, y1 = Math.max(...drawn.map((p) => p[1])) + 6;
  const lines = [];
  for (let y = y0; y <= y1; y++) {
    let s = "";
    for (let x = x0; x <= x1; x++) {
      const rock = set.scene.faceAt(x, y) === "rockface";
      const hit = set.cs.colonyAt(x, y)?.colony === 0 && changed(set, x, y);
      s += hit ? (rock ? "+" : "#") : rock ? "r" : ".";
    }
    lines.push(s);
  }
  return "\n" + lines.join("\n");
}

test("a_coral_on_the_rock_stands_on_the_drawn_rock_with_a_foot", () => {
  // The frag's one foot cell sits on a one-cell knob of rock. On the screen the trunk ran out
  // into a neck two pixels wide over the knob, and the frag seemed to stand in the water. Its
  // foot must spread on the rock: each of the last three rows that reach over the water is at
  // least four pixels wide (counting its pixels over the rock face too).
  const set = pocilloporaFrag({ rock: true });
  assert.ok(touchesRock(set), `the frag stands on the rock, not in the water above it:${mapOf(set)}`);
  assert.equal(regions(drawnOf(set, 0)), 1, `and is one body with its foot:${mapOf(set)}`);
  const all = drawnOf(set, 0);
  const body = all.filter(([x, y]) => set.scene.faceAt(x, y) !== "rockface");
  const lowest = Math.max(...body.map((p) => p[1]));
  for (let y = lowest - 2; y <= lowest; y++) {
    const n = all.filter((p) => p[1] === y).length;
    assert.ok(n >= 4, `row ${y} of the foot is ${n} pixels wide:${mapOf(set)}`);
  }
});

test("a_front_coral_holding_the_rock_is_drawn_on_the_rock_face", () => {
  // A front layer frag whose cells lie over rock: drawn in front of the rock face where its
  // cells are.
  const set = pocilloporaFrag({ layer: 1, rock: false, behind: true });
  for (const [i, j] of [[7, 12], [4, 3], [10, 3]]) {
    const [x, y] = project(PW, 2 * (13 + i) + 1, 2 * (83 + j) + 1, DEPTH.rock).map(Math.floor);
    assert.equal(set.scene.faceAt(x, y), "rockface");
    assert.equal(set.cs.colonyAt(x, y)?.colony, 0, `cell ${i}, ${j} is drawn over the rock face where it is`);
  }
  // where the same frag in the rock layer is drawn, not where the front layer would put it
  const rockLayer = pocilloporaFrag({ layer: 0, rock: false, behind: true });
  const box = (list) => [Math.min(...list.map((p) => p[0])), Math.min(...list.map((p) => p[1])),
    Math.max(...list.map((p) => p[0])), Math.max(...list.map((p) => p[1]))];
  const a = box(drawnOf(set, 0)), b = box(drawnOf(rockLayer, 0));
  for (let k = 0; k < 4; k++) assert.ok(Math.abs(a[k] - b[k]) <= 1, `drawn at ${a}, in the rock layer at ${b}`);
});

test("a_crown_beats_when_only_its_own_cells_pulse", () => {
  // as the tank sends it: the stalk's cells do not pulse, the cells that carry the polyps do
  const steps = Array.from({ length: 12 }, (_, i) => [10, 125 - i]);
  const cells = stalkCells(steps);
  const patches = cells.map((_, i) => ({ ext: 255, pulse: i >= cells.length - 3 ? 128 : 0, light: 200 }));
  const set = setUp({ cells, stalks: [{ colony: 0, steps }], patches, colonies: [colony(1, 1, 0, 0, true, 0)] });
  const sizes = new Set();
  for (let ms = 0; ms < 4000; ms += 100) {
    set.cs.draw(set.tank, set.corals, ms);
    sizes.add(drawnOf(set, 0).length);
  }
  assert.ok(sizes.size > 1, "the crown moves with the pulse of its own cells");
});

test("a_tank_without_an_aquarium_is_drawn_as_it_was_and_not_taken_for_a_scene", () => {
  const set = setUp({ cells: [{ x: 8, y: 100 }], patches: [{}] });
  const before = Uint8ClampedArray.from(set.cs.pixels);
  const scene = set.cs.scene;
  // the page's call with a tank whose aquarium is gone (no hello, no pictures)
  const gone = { hello: null, frame: null, light: null, shapes: null };
  assert.deepEqual(set.cs.draw(gone, set.corals, 100), before);
  assert.equal(set.cs.scene, scene);
  // and its own tank is drawn again after it
  assert.deepEqual(set.cs.draw(set.tank, set.corals, 200), before);
});

test("a_soft_bodys_kept_drawing_is_the_drawing_made_anew", () => {
  const steps = Array.from({ length: 9 }, (_, i) => [10, 120 - i]);
  const set = xeniaSet({ steps, pulse: 200, vx: 0.05, ext: 200 });
  // a few seconds of frames: the polyps beat, the stalk flutters, parts are kept and laid again
  for (let ms = 50; ms <= 4000; ms += 50) set.cs.draw(set.tank, set.corals, ms);
  const kept = Uint8ClampedArray.from(set.cs.pixels);
  const hits = Int32Array.from(set.cs.hitColony[0]);
  const stalk = set.cs.stalkBodies.find((s) => s);
  assert.ok(stalk.kept && stalk.kept.tube.n > 0 && stalk.kept.polyps.length > 0, "parts are kept");
  // the same moment with nothing kept
  for (const s of set.cs.stalkBodies) if (s) s.kept = null;
  for (const feet of set.cs.colonyFeet) for (const piece of feet || []) piece.kept = null;
  set.cs.draw(set.tank, set.corals, 4000);
  assert.deepEqual(set.cs.hitColony[0], hits);
  let differ = 0, drawn = 0;
  for (let p = 0; p < hits.length; p++) {
    if (!hits[p]) continue;
    drawn++;
    for (let ch = 0; ch < 3; ch++) if (set.cs.pixels[4 * p + ch] !== kept[4 * p + ch]) differ++;
  }
  assert.ok(drawn > 100, `${drawn} pixels`);
  assert.equal(differ, 0, "every pixel of the coral is the same");
});

test("a_state_that_differs_in_the_polyps_motion_alone_recolours_nothing", () => {
  const steps = Array.from({ length: 9 }, (_, i) => [10, 120 - i]);
  const set = xeniaSet({ steps, pulse: 0, ext: 255 });
  let coloured = 0;
  const colour = set.cs.colourBodies.bind(set.cs);
  set.cs.colourBodies = () => { coloured++; colour(); };
  const cells = stalkCells(steps);
  const state = (patch) => parseState(stateBytes(cells.map(() => patch)), set.tank.shapes);
  set.tank.coralState = state({ ext: 100, pulse: 200, light: 200 });
  set.corals.setState(set.tank.coralState, 100);
  set.cs.draw(set.tank, set.corals, 116);
  assert.equal(coloured, 0, "polyps drawn in and beating: the same colours");
  set.tank.coralState = state({ ext: 100, pulse: 200, light: 90 });
  set.corals.setState(set.tank.coralState, 200);
  set.cs.draw(set.tank, set.corals, 216);
  assert.equal(coloured, 1, "another light: coloured anew");
});

test("front_sand_shows_the_scenes_face_not_a_flat_cell", () => {
  // a bed of 6 rows in the slice and in the front layer: the front layer's sand cells show
  // the scene's face at the glass, grains and darkening, not one flat colour per cell
  const kinds = new Uint8Array(W * H);
  for (let y = H - 6; y < H; y++) for (let x = 0; x < W; x++) kinds[y * W + x] = 2;
  const set = setUp({ kinds, front: kinds, colonies: [], options: { grain: 1 } });
  const cellPixels = (cx, cy) => {
    const out = [];
    for (let j = 0; j < 4; j++) for (let i = 0; i < 4; i++) out.push([4 * cx + i, 4 * cy + j]);
    return out;
  };
  let varied = 0;
  for (let cx = 0; cx < W; cx++) for (let cy = H - 5; cy < H; cy++) {
    const ps = cellPixels(cx, cy);
    for (const [x, y] of ps) assert.deepEqual(px(set.cs.pixels, x, y), px(set.scene.pixels, x, y), `pixel ${x}, ${y}`);
    if (ps.some(([x, y]) => !same(px(set.cs.pixels, x, y), px(set.cs.pixels, ps[0][0], ps[0][1])))) varied++;
  }
  assert.ok(varied > W * 4, `${varied} varied cells`);
});

test("animals_are_drawn_where_the_motion_puts_them", () => {
  const set = setUp();
  set.tank.hello.animal_species = [{ name: "tisbe" }];
  // one copepod in the front layer's open water, fine cell (10, 20)
  const bytes = new Uint8Array(4 + 12 + 4 * 4);
  const dv = new DataView(bytes.buffer);
  dv.setUint32(0, 1, true);
  dv.setUint32(4, 77, true);
  dv.setUint16(8, 100, true);
  dv.setUint16(10, 200, true);
  bytes.set([0, 1, 1, 0], 12);
  set.tank.animals = parseAnimals(bytes);
  const d = depthOf(1, false, "none", 77);
  set.cs.animalMotion = {
    take() {},
    busy: () => false,
    at: (i) => ({ x: set.tank.animals.x[i] + 1, y: set.tank.animals.y[i], depthFrom: d, depthTo: d, t: 1 }),
  };
  set.cs.draw(set.tank, set.corals, 0);
  const [nx, ny] = project(PW, 22, 40, d);
  const [ox, oy] = project(PW, 20, 40, d);
  assert.ok(changed(set, Math.floor(nx), Math.floor(ny)), "drawn one fine cell on");
  assert.ok(!changed(set, Math.floor(ox), Math.floor(oy)), "not at the picture's place");
});

// One copepod of the rock layer at fine cell (x, y), on a surface or not, as a picture.
function oneCopepod(x, y, onSurface) {
  const bytes = new Uint8Array(4 + 12 + 4 * 4);
  const dv = new DataView(bytes.buffer);
  dv.setUint32(0, 1, true);
  dv.setUint32(4, 78, true);
  dv.setUint16(8, x * 10, true);
  dv.setUint16(10, y * 10, true);
  bytes.set([0, 0, 0, onSurface ? 1 : 0], 12);
  return parseAnimals(bytes);
}

test("a_fish_in_its_hole_is_seen_in_the_mouth_and_nowhere_else", () => {
  const kinds = new Uint8Array(W * H);
  for (let y = 10; y < 30; y++) for (let x = 2; x < 18; x++) kinds[y * W + x] = 1;
  const set = setUp({ kinds, colonies: [], holes: [[10, 20, 27, 18]] });
  set.tank.hello.animal_species = [{ name: "gramma" }];
  // one fish, 5 cm long, in the front layer before fine cell (21, 41)
  const bytes = new Uint8Array(4 + 12 + 4 + 4 + 6 + 8);
  const dv = new DataView(bytes.buffer);
  dv.setUint32(0, 1, true);
  dv.setUint32(4, 9, true);
  dv.setUint16(8, 210, true);
  dv.setUint16(10, 410, true);
  bytes.set([0, 1, 1, 0], 12);
  dv.setUint32(20, 1, true);
  dv.setUint32(24, 9, true);
  bytes.set([8, 50], 28);
  set.tank.animals = parseAnimals(bytes);
  set.cs.draw(set.tank, set.corals, 0);
  let seen = 0;
  for (let y = 0; y < set.scene.height; y++) for (let x = 0; x < PW; x++) {
    if (!changed(set, x, y)) continue;
    assert.equal(set.scene.holeAt[set.scene.rockAt[y * PW + x]], 1, `outside the mouth at ${x}, ${y}`);
    seen++;
  }
  assert.ok(seen > 60, `${seen} art pixels of it`);
  const [cx, cy] = project(PW, 42, 82, DEPTH.rock);
  assert.equal(set.cs.animalAt(set.tank, cx, cy), 0, "a click finds it");
});

test("a_copepod_settling_on_the_sand_glides_there_and_never_jumps", () => {
  // the review of 2026-12-09: the bed's snap and the rim's pull belonged to the new picture
  // alone, so an animal settling on the sand hopped by several art pixels at once
  const kinds = new Uint8Array(W * H);
  for (let y = H - 6; y < H; y++) for (let x = 0; x < W; x++) kinds[y * W + x] = 2;
  const set = setUp({ kinds, front: kinds, colonies: [] });
  set.tank.hello.animal_species = [{ name: "tisbe" }];
  // just above the bed (fine row 2·(H-6) - 1), first swimming, then settled where it was
  const fy = 2 * (H - 6) - 1;
  const a = oneCopepod(20, fy, false), b = oneCopepod(20, fy, true);
  set.tank.animals = a;
  set.tank.frame = { ...set.tank.frame, step: 10 };
  set.cs.draw(set.tank, set.corals, 0);
  const before = set.cs.animalPlaceAt(set.tank, a)(0);
  set.tank.animals = b;
  set.tank.frame = { ...set.tank.frame, step: 11 };
  set.cs.draw(set.tank, set.corals, 10000);
  const settled = drawPlace(set.cs.animalWorld(set.tank), b, 0, set.cs.animalView());
  assert.ok(Math.abs(settled.py - before.py) > 3, `the bed's snap moves it: ${before.py} -> ${settled.py}`);
  let last = before.py, most = 0;
  for (let ms = 10000; ms <= 30000; ms += 250) {
    set.cs.animalMs = ms;
    const p = set.cs.animalPlaceAt(set.tank, b)(0);
    most = Math.max(most, Math.abs(p.py - last));
    last = p.py;
  }
  assert.ok(most < 1.5, `no hop: the largest move between two moments is ${most} art pixels`);
  assert.ok(Math.abs(last - settled.py) < 1e-6, `it ends where the picture puts it: ${last} vs ${settled.py}`);
});

test("a_polyp_is_drawn_standing_on_its_foot_and_found_by_a_click", () => {
  const set = setUp({ emptyShapes: true, colonies: [] });
  // an adult, open, on the rock layer: its foot's fine cell (20, 150)
  const polyp = { id: 41, x: 20, y: 150, layer: 0, stage: 2, normal: 0, ext: 1, sym: 1, cells: 9, creeping: false, stinging: false };
  set.tank.polyps = [polyp];
  set.cs.draw(set.tank, set.corals, 0);
  const b = bounds(set);
  // about 17 art pixels tall, its lowest row at the foot's cell, drawn at the rock layer's depth
  const [fx, fy] = project(PW, 20 * CORAL_PX + 1.5, 150 * CORAL_PX + 1.5, DEPTH.rock).map(Math.floor);
  assert.equal(b.y1, fy, `${JSON.stringify(b)}`);
  assert.ok(b.y1 - b.y0 + 1 >= 16 && b.y1 - b.y0 + 1 <= 17, `${JSON.stringify(b)}`);
  assert.ok(b.x0 < fx && b.x1 > fx);
  assert.equal(set.cs.polypAt(set.tank, fx, fy), 0);
  assert.equal(set.cs.polypAt(set.tank, fx, fy - 30), -1, "nothing above its crown");
  // closed, it is shorter
  set.tank.polyps = [{ ...polyp, ext: 0 }];
  set.cs.draw(set.tank, set.corals, 0);
  const shut = bounds(set);
  assert.ok(shut.y1 - shut.y0 < b.y1 - b.y0);
  // a bleached one is paler where it is drawn
  set.tank.polyps = [{ ...polyp, ext: 0, sym: 0 }];
  set.cs.draw(set.tank, set.corals, 0);
  const pale = brightness(px(set.cs.pixels, fx, fy - 2));
  set.tank.polyps = [{ ...polyp, ext: 0 }];
  set.cs.draw(set.tank, set.corals, 0);
  assert.ok(pale > brightness(px(set.cs.pixels, fx, fy - 2)), "paler without symbionts");
});

test("a_polyp_whose_own_body_fills_its_foots_cell_is_lit_by_the_water_beside_it", () => {
  const set = setUp({ emptyShapes: true, colonies: [] });
  const polyp = { id: 41, x: 20, y: 150, layer: 0, stage: 2, normal: 0, ext: 0, sym: 1, cells: 9, creeping: false, stinging: false };
  set.tank.polyps = [polyp];
  const W = set.cs.hello.width, cell = 75 * W + 10;
  assert.equal(set.cs.polypLightCell(polyp, 10, 75, set.tank.light), cell);
  const light = Float32Array.from(set.tank.light);
  light.fill(0, B * (cell - W), B * (cell - W + 1));
  light.fill(0, B * cell, B * (cell + 1));
  assert.equal(set.cs.polypLightCell(polyp, 10, 75, light), cell - 2 * W, "the first lit cell above it");
  assert.equal(set.cs.polypLightCell({ ...polyp, normal: Math.PI / 2 }, 10, 75, light), cell + 1, "out from a wall");
  assert.equal(set.cs.polypLightCell(polyp, 10, 75, new Float32Array(light.length)), cell, "dark everywhere: its own");
});

test("a_dying_polyp_sets_particle_motes_at_its_body", () => {
  const set = setUp({ emptyShapes: true, colonies: [] });
  const polyp = { id: 41, x: 20, y: 150, layer: 0, stage: 2, normal: 0, ext: 1, sym: 1, cells: 9, creeping: false, stinging: false };
  set.tank.polyps = [polyp];
  set.tank.frame = { ...set.tank.frame, readings: { pom_c: 1e-3 } };
  set.cs.stepMotes(set.tank, set.corals, 0);
  set.cs.stepMotes(set.tank, set.corals, 10);
  const near = () => set.cs.motes.snow.filter((m) => Math.abs(m.x - 10.25) < 1.5 && Math.abs(m.y - 74.25) < 1.5).length;
  const before = near();
  const count = set.cs.motes.count;
  // the frame that brings its death; the picture without it
  set.tank.frame = { ...set.tank.frame, step: 2, events: [{ PolypDied: { id: 41, step: 2 } }] };
  set.tank.polyps = [];
  set.cs.stepMotes(set.tank, set.corals, 20);
  assert.ok(near() > before, `${near()} against ${before}`);
  assert.equal(set.cs.motes.count, count, "moved, not added");
});

test("a_polyps_sting_sets_particle_motes_where_the_stung_coral_loses_tissue", () => {
  // a coral (colony id 5) with one cell four fine cells right of the polyp's foot
  const set = setUp({ cells: [{ x: 24, y: 150, colony: 0, layer: 0 }], patches: [{}], colonies: [colony(5)] });
  const polyp = { id: 41, x: 20, y: 150, layer: 0, stage: 2, normal: 0, ext: 1, sym: 1, cells: 9, creeping: false, stinging: true };
  set.tank.polyps = [polyp];
  set.tank.frame = { ...set.tank.frame, readings: { pom_c: 1e-3 }, polyp_colonies: [[41, 77]], events: [] };
  set.cs.stepMotes(set.tank, set.corals, 0);
  set.cs.stepMotes(set.tank, set.corals, 10);
  // the victim's cell (24, 150) is environment cell place (12.25, 75.25)
  const near = () => set.cs.motes.snow.filter((m) => Math.abs(m.x - 12.25) <= 0.5 && Math.abs(m.y - 75.25) <= 0.5).length;
  const before = near();
  const count = set.cs.motes.count;
  // a stinging polyp without an event (it hit nothing) sets none
  set.tank.polyps = [{ ...polyp }];
  set.tank.frame = { ...set.tank.frame, step: 2, events: [] };
  set.cs.stepMotes(set.tank, set.corals, 20);
  assert.equal(near(), before, "no event, no flakes");
  // nor does a coral's attack
  set.tank.frame = { ...set.tank.frame, step: 3, events: [{ CoralAttacked: { attacker: 9, victim: 5, step: 3, lost_c: 1e-6 } }] };
  set.cs.stepMotes(set.tank, set.corals, 30);
  assert.equal(near(), before, "a coral's attack is not a polyp's");
  // the polyp's colony stings the coral: flakes at the stung cell, once per event
  const event = { CoralAttacked: { attacker: 77, victim: 5, step: 4, lost_c: 1e-6 } };
  set.tank.frame = { ...set.tank.frame, step: 4, events: [event] };
  set.cs.stepMotes(set.tank, set.corals, 40);
  const after = near();
  assert.ok(after > before, `${after} against ${before}`);
  assert.equal(set.cs.motes.count, count, "moved, not added");
  set.cs.stepMotes(set.tank, set.corals, 41);
  assert.ok(near() <= after, "the same frame's event is not taken again");
});
