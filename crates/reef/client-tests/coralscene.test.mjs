// Corals as rounded bodies in the tank's picture: coralscene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CoralScene, coralSceneOf, polypCount, CORAL_PX } from "../client/js/coralscene.js";
import { Corals, parseShapes, parseState } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";
import { DEPTH, project, scaleAt } from "../client/js/projection.js";
import { REFLECTANCE } from "../client/js/palette.js";
import { srgbByte } from "../client/js/colour.js";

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
const LEANS = ["upright", "slight", "strong"];

const bands = (v) => (typeof v === "number" ? new Array(B).fill(v) : v);
function flat(w, h, refl, alpha = 255) {
  const m = { width: w, height: h, refl: new Float32Array(w * h * B), alpha: new Uint8Array(w * h).fill(alpha) };
  for (let i = 0; i < w * h; i++) m.refl.set(bands(refl), i * B);
  return m;
}
function strip(fw, fh, n, refl, opaque = () => true) {
  const m = flat(fw * n, fh, 0, 0);
  for (let f = 0; f < n; f++) for (let y = 0; y < fh; y++) for (let x = 0; x < fw; x++) {
    const i = y * fw * n + f * fw + x;
    m.refl.set(bands(typeof refl === "function" ? refl(f) : refl), i * B);
    m.alpha[i] = opaque(f, x, y) ? 255 : 0;
  }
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
    protocol: 6, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W, height: H, slabs: 8, band_centres_nm: BAND_NM, band_full_umol: FULL,
    scatter: 0.3, scatter_reach: 3, species,
  };
}
function materials(over = {}) {
  const m = {
    [PINK.swatch]: flat(8, 8, BROWN),
    [GREEN.swatch]: flat(8, 8, BROWN),
    [XENIA.swatch]: flat(8, 8, BROWN),
    [XENIA.bud]: flat(36, 12, CREAM, 0),
  };
  for (const lean of LEANS) {
    m[PINK.polyp[lean]] = flat(12, 3, 0.5, 0);
    m[GREEN.polyp[lean]] = flat(12, 3, 0.5, 0);
    m[XENIA.pulse[lean]] = flat(72, 12, CREAM, 0);
  }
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
  const b = new Uint8Array(20 * patches.length);
  patches.forEach((p, i) => {
    b[20 * i] = p.ext ?? 255;
    b[20 * i + 1] = p.pulse ?? 0;
    b[20 * i + 2] = p.sym ?? 255;
    b[20 * i + 3] = p.host ?? 127;
    b.set(bands(p.light ?? 200), 20 * i + 4);
  });
  return b;
}
const colony = (id, species = 0, form = 0, layer = 0, alive = true, vx = 0, extra = {}) =>
  ({ id, species, form, layer, cells: 1, alive, flow: [vx, 0, 0], ...extra });

function setUp({ cells = [], tips = [], stalks = [], patches = [], colonies = [colony(1)], kinds = null,
  front = null, light = 120, mats = materials(), species = baseSpecies(), emptyShapes = false, options = {} } = {}) {
  const h = hello(species);
  const scene = new Scene(h, kinds, { grain: 0, rockTexture: 0, shafts: 0, ...options });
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
  const limit = Math.ceil(made.pxPerCell / 2 + 1);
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
  assert.ok(brightness(px(dark.cs.pixels, x, y)) < 12);
  assert.ok(brightness(px(dark.cs.pixels, x, y)) < brightness(px(lit.cs.pixels, x, y)) / 10);
});

function glowSamples(plain, glow) {
  const out = [];
  for (let y = 0; y < plain.scene.height && out.length < 5; y++) for (let x = 0; x < PW && out.length < 5; x++) {
    if ((x * 3 + y * 5) % 7 === 0 && changed(plain, x, y)) out.push([x, y, px(plain.cs.pixels, x, y), px(glow.cs.pixels, x, y)]);
  }
  return out;
}

test("fluorescence_only_on_living_tissue", () => {
  const species = baseSpecies();
  species[0].forms[0].pigments = [{ ...RED, quantum_yield: 0 }];
  const glowing = baseSpecies();
  glowing[0].forms[0].pigments = [{ ...RED, quantum_yield: 0.5 }];
  const cells = [];
  for (let y = 98; y < 102; y++) for (let x = 8; x < 12; x++) cells.push({ x, y });
  const patches = cells.map(() => ({ light: 50 }));
  const plain = setUp({ cells, patches, species, options: { shading: 0 } });
  const glow = setUp({ cells, patches, species: glowing, options: { shading: 0 } });
  let patterned = 0;
  for (let y = 0; y < plain.scene.height; y++) for (let x = 0; x < PW; x++) {
    const a = px(plain.cs.pixels, x, y), b = px(glow.cs.pixels, x, y);
    if (!changed(plain, x, y)) continue;
    if ((x * 3 + y * 5) % 7 === 0) {
      if (b[0] > a[0]) patterned++;
    } else assert.deepEqual(b, a, `unpatterned tissue ${x}, ${y}`);
  }
  assert.ok(patterned > 0, `the corallite pattern glows: ${JSON.stringify(glowSamples(plain, glow))}`);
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
function xeniaSet({ steps, ext = 255, vx = 0, pulse = 0, mats = materials(), species = baseSpecies() }) {
  const cells = stalkCells(steps);
  return setUp({ cells, stalks: [{ colony: 0, steps }], patches: cells.map(() => ({ ext, pulse, light: 200 })),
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
  assert.ok(drooping.y0 - still.y0 <= Math.ceil(0.3 * length) + 2);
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
  const bud = strip(12, 12, 3, CREAM, (_f, x, y) => x >= 3 && x < 9 && y >= 3 && y < 9);
  const mats = materials({ [XENIA.bud]: bud });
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
  const [sx, sy] = project(PW, 29, 233, DEPTH.rock).map(Math.round);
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
  assert.ok(brightness(px(set.cs.pixels, x, y)) < 12);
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
