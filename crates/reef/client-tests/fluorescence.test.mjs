// Fluorescence: fluorescence.js, and the glow in the coral scene (coralscene.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { gaussianBands, pigmentBands, formPigments, emitted } from "../client/js/fluorescence.js";
import { CoralScene } from "../client/js/coralscene.js";
import { Corals, parseShapes, parseState } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";

const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const sum = (a) => a.reduce((s, v) => s + v, 0);

// The pigments of crates/reef-core/species/pocillopora_damicornis/species.toml.
const POCILLOPORIN = { absorb_nm: 560, absorb_width_nm: 30, emit_nm: 560, emit_width_nm: 30, quantum_yield: 0, peak_m2_per_mol_c: 0.2 };
const RED = { absorb_nm: 560, absorb_width_nm: 25, emit_nm: 590, emit_width_nm: 25, quantum_yield: 0.1, peak_m2_per_mol_c: 0.2 };
const GREEN = { absorb_nm: 490, absorb_width_nm: 25, emit_nm: 515, emit_width_nm: 20, quantum_yield: 0.5, peak_m2_per_mol_c: 0.2 };
const HOST_C_M2 = 1.5;

// A seeded random number generator (mulberry32).
function random(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// What `light` (bytes) loses to the pigments in photons, summed over the bands, as
// coral::screen takes it.
function absorbedPhotons(light, pigments, hostCm2, full) {
  let total = 0;
  for (let b = 0; b < B; b++) {
    let depth = 0;
    for (const p of pigments) depth += pigmentBands(p, BAND_NM).absorb[b] * hostCm2;
    total += (light[b] / 255) * full[b] * (1 - Math.exp(-depth));
  }
  return total;
}
const photonsOf = (bytes, full) => sum(Array.from(bytes, (v, b) => (v * full[b]) / 255));

test("pigment_bands_match_the_simulation", () => {
  // the same numbers as crates/reef/src/serve/corals.rs,
  // `the_pages_pigment_bands_are_the_simulations` (coral::pigment_bands of the green form's
  // pigment)
  const absorb = [
    9.879369e-5, 0.0015406725, 0.012989176, 0.059390254, 0.14766261, 0.2, 0.14766261, 0.059390254, 0.012989176,
    0.0015406725, 9.879369e-5, 3.413576e-6, 6.335551e-8, 6.298248e-10, 3.3453834e-12, 9.474586e-15,
  ];
  const emit = [
    4.4390425e-9, 1.0101518e-6, 8.726506e-5, 0.0028888795, 0.03706627, 0.18656039, 0.37211257, 0.2956576,
    0.09340896, 0.011640696, 0.0005656711, 1.05916e-5, 7.561986e-8, 2.0416589e-10, 2.0714946e-13, 7.861931e-17,
  ];
  const got = pigmentBands(GREEN, BAND_NM);
  for (let b = 0; b < B; b++) {
    assert.ok(Math.abs(got.absorb[b] - absorb[b]) < 1e-6, `absorb, band ${b}: ${got.absorb[b]}`);
    assert.ok(Math.abs(got.emit[b] - emit[b]) < 1e-6, `emit, band ${b}: ${got.emit[b]}`);
  }
  // the bell's own rules
  assert.equal(Math.max(...got.absorb), Math.fround(0.2));
  assert.ok(Math.abs(sum(got.emit) - 1) < 1e-6);
  assert.deepEqual(Array.from(pigmentBands(POCILLOPORIN, BAND_NM).emit), new Array(B).fill(0));
  // the bands' edges: band 0 is 380 to 400 nm, sampled in the middle of each nm
  const bell = gaussianBands(380, 1, BAND_NM);
  let want = 0;
  for (let i = 0; i < 20; i++) want += Math.exp(-0.5 * (i + 0.5) ** 2);
  assert.ok(Math.abs(bell[0] - want) < 1e-12);
});

test("never_more_emitted_than_absorbed", () => {
  const rnd = random(12);
  const out = new Float64Array(B);
  for (let round = 0; round < 200; round++) {
    const light = Array.from({ length: B }, () => Math.floor(256 * rnd()));
    // some bands with no full value: they can show nothing
    const full = Array.from({ length: B }, () => (rnd() < 0.2 ? 0 : 2000 * rnd()));
    const forms = [[GREEN], [POCILLOPORIN, RED], [RED, GREEN, { ...GREEN, quantum_yield: 1 }]];
    for (const pigments of forms) {
      const hostCm2 = 3 * rnd();
      emitted(light, formPigments(pigments, BAND_NM), hostCm2, out, full);
      const absorbed = absorbedPhotons(light, pigments, hostCm2, full);
      assert.ok(out.every((v) => v >= 0));
      assert.ok(photonsOf(out, full) <= absorbed * (1 + 1e-12), `${photonsOf(out, full)} > ${absorbed}`);
    }
  }
  // at a yield of 1 and every band shown, all that is absorbed comes back (to the single
  // precision of the emission shares)
  const full = new Array(B).fill(500);
  const light = new Array(B).fill(200);
  const one = [{ ...GREEN, quantum_yield: 1 }];
  emitted(light, formPigments(one, BAND_NM), HOST_C_M2, out, full);
  const absorbed = absorbedPhotons(light, one, HOST_C_M2, full);
  assert.ok(Math.abs(photonsOf(out, full) - absorbed) < 1e-6 * absorbed);
});

test("no_blue_light_no_green_glow", () => {
  // The green pigment's absorption is a bell (490 nm, 25 nm wide), so it still takes a little
  // light in the bands just above 520 nm, and gives back exactly that much times its yield;
  // from 600 nm up it takes nothing a screen could show.
  const full = new Array(B).fill(100);
  const out = new Float64Array(B);
  const pigments = formPigments([GREEN], BAND_NM);
  const above = (nm) => BAND_NM.map((c) => (c - 10 >= nm ? 255 : 0));
  emitted(above(520), pigments, HOST_C_M2, out, full);
  const tail = 0.5 * absorbedPhotons(above(520), [GREEN], HOST_C_M2, full);
  assert.ok(tail > 0 && Math.abs(photonsOf(out, full) - tail) < 1e-6 * tail);
  emitted(above(600), pigments, HOST_C_M2, out, full);
  assert.ok(sum(out) < 1e-3, `${sum(out)} light bytes`);
  // and the blue below 520 nm makes it glow
  emitted(BAND_NM.map((c) => (c < 520 ? 255 : 0)), pigments, HOST_C_M2, out, full);
  assert.ok(sum(out) > 50, `${sum(out)} light bytes`);
});

test("no_light_no_glow", () => {
  const full = new Array(B).fill(100);
  const out = new Float64Array(B).fill(7);
  emitted(new Array(B).fill(0), formPigments([GREEN, RED], BAND_NM), HOST_C_M2, out, full);
  assert.deepEqual(Array.from(out), new Array(B).fill(0));
  // no tissue, no glow
  emitted(new Array(B).fill(255), formPigments([GREEN, RED], BAND_NM), 0, out, full);
  assert.deepEqual(Array.from(out), new Array(B).fill(0));
});

test("a_pigment_without_yield_does_not_glow", () => {
  const full = new Array(B).fill(100);
  const out = new Float64Array(B);
  emitted(new Array(B).fill(255), formPigments([POCILLOPORIN], BAND_NM), HOST_C_M2, out, full);
  assert.deepEqual(Array.from(out), new Array(B).fill(0));
  // beside a glowing pigment it still takes its share of the light: less glow than alone
  const alone = sum(emitted(new Array(B).fill(255), formPigments([RED], BAND_NM), HOST_C_M2, out, full));
  const shared = sum(emitted(new Array(B).fill(255), formPigments([POCILLOPORIN, RED], BAND_NM), HOST_C_M2, out, full));
  assert.ok(shared > 0 && shared < alone, `${shared} against ${alone}`);
});

// --- in the coral scene ---

const PX = 16; // a tank of 4 x 4 cells of 6 mm: 16 x 16 art pixels, 8 x 8 coral cells
const PATCH = 1;
const species = (pink, green) => [
  {
    name: "pocillopora_damicornis",
    plan: "StonyBranching",
    host_c_m2: HOST_C_M2,
    sym_c_m2_max: 0.4,
    forms: [{ name: "pink", pigments: pink }, { name: "green", pigments: green }],
  },
];
function hello(pigments, full) {
  return {
    protocol: 5,
    cell_mm: 6,
    cfg: { length_cells: 4, depth_m: 0.3, seed: 7 },
    width: 4,
    height: 4,
    band_centres_nm: BAND_NM,
    band_full_umol: full,
    scatter: 0.3,
    scatter_reach: 3,
    species: species(pigments.pink, pigments.green),
  };
}
function flat(w, h, refl, alpha = 255) {
  const m = { width: w, height: h, refl: new Float32Array(w * h * B), alpha: new Uint8Array(w * h).fill(alpha) };
  for (let i = 0; i < w * h; i++) m.refl.set(typeof refl === "number" ? new Array(B).fill(refl) : refl, i * B);
  return m;
}
// a mask of w x h opaque where `on(i, j)`
function mask(w, h, on) {
  const m = flat(w, h, 1, 0);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) m.alpha[j * w + i] = on(i, j) ? 255 : 0;
  return m;
}
const DARK_GREEN = BAND_NM.map((nm) => (nm > 490 && nm < 580 ? 0.3 : 0.05));
const PINKISH = BAND_NM.map((nm) => (nm > 580 ? 0.6 : 0.2));
// one polyp frame: its centre pixel and the one right of it opaque, in every frame
const polypOpaque = (i, j) => j === 1 && i % 3 >= 1;
function materials(over = {}) {
  const p = SPRITES.pocillopora;
  const m = {
    [p.pink.tissue]: flat(16, 16, PINKISH),
    [p.green.tissue]: flat(16, 16, DARK_GREEN),
    [p.pink.skeleton]: flat(16, 16, 0.9),
    [p.pink.swatch]: flat(8, 8, 0.4),
    [p.green.swatch]: flat(8, 8, 0.4),
    [p.pink.tip]: flat(8, 8, PINKISH),
    [p.green.tip]: flat(8, 8, DARK_GREEN),
    [p.pink.tip45]: flat(16, 8, PINKISH),
    [p.green.tip45]: flat(16, 8, DARK_GREEN),
    [p.green.tissueGlow]: mask(16, 16, () => false),
    [p.green.tipGlow]: mask(8, 8, () => false),
    [p.green.tip45Glow]: mask(16, 8, () => false),
  };
  for (const lean of ["upright", "slight", "strong"]) {
    m[p.pink.polyp[lean]] = mask(12, 3, polypOpaque);
    m[p.pink.polyp[lean]].refl = flat(12, 3, PINKISH).refl;
    m[p.green.polyp[lean]] = mask(12, 3, polypOpaque);
    m[p.green.polyp[lean]].refl = flat(12, 3, DARK_GREEN).refl;
    m[p.green.polypGlow[lean]] = mask(12, 3, () => false);
  }
  return Object.assign(m, over);
}
// The coral scene of a tank with one stony colony of form `form` (0 pink, 1 green): the patch
// cell (1, 1) with a tip on it pointing up, under `light` (16 bytes) on the patch, host byte
// 127, drawn. `withHost(host)` draws it again after a state of the same light with that host byte.
function drawn({ form, light, pigments = { pink: [], green: [] }, full = new Array(B).fill(100), mats = materials() }) {
  const h = hello(pigments, full);
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  const lightPic = new Uint8Array(16 * B);
  scene.update(lightPic, new Uint8Array(0));
  // shapes: one cell, no stalks, one tip
  const sb = [1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, PATCH, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0];
  const shapes = parseShapes(Uint8Array.from(sb));
  const st = new Uint8Array(20);
  st[0] = 255; // polyps out
  st[2] = 255;
  st[3] = 127;
  st.set(light, 4);
  const colonies = [{ id: 1, species: 0, form, layer: 0, cells: 1, alive: true, flow: [0, 0] }];
  const tank = { hello: h, frame: { step: 1, colonies }, light: lightPic, frontKinds: null, shapes, coralState: parseState(st, shapes) };
  const corals = new Corals();
  corals.setShapes(shapes, 0);
  corals.setState(tank.coralState, 0);
  corals.setColonies(colonies, 0);
  const cs = new CoralScene(scene, h, mats, { grain: 0, rockTexture: 0 });
  cs.draw(tank, corals, 0);
  cs.withHost = (host) => {
    const next = Uint8Array.from(st);
    next[3] = host;
    tank.coralState = parseState(next, shapes);
    corals.setState(tank.coralState, 1);
    cs.draw(tank, corals, 1);
    return cs.pixels;
  };
  return cs;
}
// its picture
const draw = (o) => drawn(o).pixels;
const px = (pixels, x, y) => Array.from(pixels.subarray((y * PX + x) * 4, (y * PX + x) * 4 + 3));
// the cell's four pixels (2, 2) to (3, 3); the tip's 8 x 8 sprite from (-1, -1), cut at the
// picture's edge, covers the cell and the polyp covers (3, 3), so each is drawn without the other
const CELL = [[2, 2], [3, 2], [2, 3], [3, 3]];
const TIP_PX = [[0, 0], [5, 5], [6, 1]];
// the polyp: its frame's centre at the cell's lower right pixel (3, 3) and the pixel right of it
const POLYP_PX = [[3, 3], [4, 3]];
const noTip = (m) => {
  const p = SPRITES.pocillopora;
  for (const f of ["pink", "green"]) {
    m[p[f].tip] = flat(8, 8, 0, 0);
    m[p[f].tip45] = flat(16, 8, 0, 0);
  }
  return m;
};
const noPolyp = (m) => {
  const p = SPRITES.pocillopora;
  for (const f of ["pink", "green"]) for (const lean of ["upright", "slight", "strong"]) m[p[f].polyp[lean]] = flat(12, 3, 0, 0);
  return m;
};

test("greener_under_blue_than_under_white_at_equal_par", () => {
  // the default reef lamp's channels (crates/reef-core/src/light.rs: Lamp::default_lamp)
  const norm = (s) => s.map((v) => v / sum(s));
  const blue = norm(Array.from(gaussianBands(470, 12, BAND_NM)));
  const b450 = norm(Array.from(gaussianBands(450, 12, BAND_NM)));
  const hump = norm(Array.from(gaussianBands(570, 60, BAND_NM)));
  const white = b450.map((v, b) => 0.35 * v + 0.65 * hump[b]);
  const full = new Array(B).fill(400);
  // 150 µmol/m²/s of PAR (400 to 700 nm, bands 1 to 15) as light bytes
  const atPar = (s) => {
    const par = sum(s.slice(1));
    return s.map((v) => Math.round(((150 * v) / par / full[0]) * 255));
  };
  const green = (light, pigments) => {
    const m = noPolyp(noTip(materials()));
    m[SPRITES.pocillopora.green.tissueGlow] = mask(16, 16, () => true);
    return px(draw({ form: 1, light, pigments: { pink: [], green: pigments }, full, mats: m }), 2, 2)[1];
  };
  const underBlue = green(atPar(blue), [GREEN]);
  const underWhite = green(atPar(white), [GREEN]);
  assert.ok(underBlue > underWhite, `green ${underBlue} under blue, ${underWhite} under white`);
  // and it is the glow that does it: without the pigment the white light gives the greener tissue
  assert.ok(green(atPar(blue), []) < green(atPar(white), []));
});

test("the_pink_form_glows_over_its_whole_tile", () => {
  const light = new Array(B).fill(200);
  const pigments = { pink: [POCILLOPORIN, RED], green: [] };
  const lit = draw({ form: 0, light, pigments, mats: noTip(materials()) });
  const plain = draw({ form: 0, light, mats: noTip(materials()) });
  for (const [x, y] of CELL) assert.ok(px(lit, x, y)[0] > px(plain, x, y)[0], `tissue (${x}, ${y})`);
  for (const [x, y] of POLYP_PX) assert.ok(px(lit, x, y)[0] > px(plain, x, y)[0], `polyp (${x}, ${y})`);
  const litTip = draw({ form: 0, light, pigments, mats: noPolyp(materials()) });
  const plainTip = draw({ form: 0, light, mats: noPolyp(materials()) });
  for (const [x, y] of TIP_PX) assert.ok(px(litTip, x, y)[0] > px(plainTip, x, y)[0], `tip (${x}, ${y})`);
  // the chromoprotein alone does not glow
  assert.deepEqual(draw({ form: 0, light, pigments: { pink: [POCILLOPORIN], green: [] }, mats: noTip(materials()) }), plain);
});

test("the_green_glow_stays_inside_its_mask", () => {
  const light = new Array(B).fill(200);
  const pigments = { pink: [], green: [GREEN] };
  const p = SPRITES.pocillopora.green;
  // the tissue mask on the cell's pixels (2, 2) and (3, 3) only; the polyps' on their centre
  // pixel only; the tip's on its pixel (1, 1) only
  const masked = (m) => {
    m[p.tissueGlow] = mask(16, 16, (i, j) => (i === 2 && j === 2) || (i === 3 && j === 3));
    for (const lean of ["upright", "slight", "strong"]) m[p.polypGlow[lean]] = mask(12, 3, (i, j) => j === 1 && i % 3 === 1);
    m[p.tipGlow] = mask(8, 8, (i, j) => i === 1 && j === 1);
    return m;
  };
  const lit = draw({ form: 1, light, pigments, mats: masked(noTip(materials())) });
  const plain = draw({ form: 1, light, mats: masked(noTip(materials())) });
  const brighter = (a, b, x, y) => px(a, x, y)[1] > px(b, x, y)[1];
  assert.ok(brighter(lit, plain, 2, 2), "tissue inside the mask");
  assert.deepEqual(px(lit, 3, 2), px(plain, 3, 2), "tissue outside the mask");
  assert.deepEqual(px(lit, 2, 3), px(plain, 2, 3), "tissue outside the mask");
  // (3, 3) is the polyp's centre pixel, inside the polyp's mask; (4, 3) is outside
  assert.ok(brighter(lit, plain, 3, 3), "polyp inside the mask");
  assert.deepEqual(px(lit, 4, 3), px(plain, 4, 3), "polyp outside the mask");
  const litTip = draw({ form: 1, light, pigments, mats: masked(noPolyp(materials())) });
  const plainTip = draw({ form: 1, light, mats: masked(noPolyp(materials())) });
  // the tip sprite's pixel (1, 1) is art pixel (0, 0)
  assert.ok(brighter(litTip, plainTip, 0, 0), "tip inside the mask");
  for (const [x, y] of [[5, 5], [6, 1]]) assert.deepEqual(px(litTip, x, y), px(plainTip, x, y), "tip outside the mask");
});

test("a_new_host_byte_changes_the_glow", () => {
  // the light stays, the tissue thins: the patch is coloured again, with less glow
  const light = new Array(B).fill(200);
  const cs = drawn({ form: 0, light, pigments: { pink: [RED], green: [] }, mats: noPolyp(noTip(materials())) });
  const thick = px(cs.pixels, 2, 2);
  const thin = px(cs.withHost(20), 2, 2);
  assert.ok(thin[0] < thick[0], `red ${thin[0]} with less tissue, ${thick[0]} before`);
  const plain = px(draw({ form: 0, light, mats: noPolyp(noTip(materials())) }), 2, 2);
  assert.deepEqual(px(cs.withHost(0), 2, 2), plain, "no tissue carbon, no glow");
});
