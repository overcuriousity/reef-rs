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
const POCILLOPORIN = { absorb_nm: 560, absorb_width_nm: 34, emit_nm: 560, emit_width_nm: 30, quantum_yield: 0, peak_m2_per_mol_c: 0.23 };
// (a red protein as the rules' example; no form of Pocillopora holds one)
const RED = { absorb_nm: 560, absorb_width_nm: 25, emit_nm: 590, emit_width_nm: 25, quantum_yield: 0.1, peak_m2_per_mol_c: 0.2 };
const GREEN = { absorb_nm: 486, absorb_width_nm: 15, emit_nm: 516, emit_width_nm: 15, quantum_yield: 0.58, peak_m2_per_mol_c: 1.29 };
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
    1.314338e-8, 0.0000144734, 0.0028876489, 0.1085620521, 0.8141892762, 1.29, 0.4394842942, 0.0309860511,
    0.0004252779, 1.080318e-6, 4.917655e-10, 3.934840e-14, 5.470330e-19, 1.311708e-24, 5.398736e-31, 3.801193e-38,
  ];
  const emit = [
    5.179742e-15, 7.708321e-11, 2.013497e-7, 0.0000940206, 0.0080933643, 0.1348289802, 0.4621395429, 0.3400774662,
    0.0530926379, 0.0016639007, 9.875059e-6, 1.065167e-8, 2.036569e-12, 6.800119e-17, 3.929062e-22, 3.905204e-28,
  ];
  const got = pigmentBands(GREEN, BAND_NM);
  for (let b = 0; b < B; b++) {
    assert.ok(Math.abs(got.absorb[b] - absorb[b]) < 1e-6, `absorb, band ${b}: ${got.absorb[b]}`);
    assert.ok(Math.abs(got.emit[b] - emit[b]) < 1e-6, `emit, band ${b}: ${got.emit[b]}`);
  }
  // the bell's own rules
  assert.equal(Math.max(...got.absorb), Math.fround(1.29));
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
  // The green pigment's absorption is a bell (486 nm, 15 nm wide), so it still takes a little
  // light in the bands just above 520 nm, and gives back exactly that much times its yield;
  // from 600 nm up its emission is negligible beside that of the excitation band.
  const full = new Array(B).fill(100);
  const out = new Float64Array(B);
  const pigments = formPigments([GREEN], BAND_NM);
  const above = (nm) => BAND_NM.map((c) => (c - 10 >= nm ? 255 : 0));
  emitted(above(520), pigments, HOST_C_M2, out, full);
  const tail = GREEN.quantum_yield * absorbedPhotons(above(520), [GREEN], HOST_C_M2, full);
  assert.ok(tail > 0 && Math.abs(photonsOf(out, full) - tail) < 1e-6 * tail);
  emitted(above(600), pigments, HOST_C_M2, out, full);
  assert.ok(sum(out) < 1e-3 * tail, `${sum(out)} light bytes against ${tail} from above 520`);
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

const W = 20, H = 90, PW = 80;
const PATCH = 1;
const species = (pink, green) => [{
  name: "pocillopora_damicornis", plan: "StonyBranching", host_c_m2: HOST_C_M2,
  sym_c_m2_max: 0.4, forms: [{ name: "pink", pigments: pink }, { name: "green", pigments: green }],
}];
function hello(pigments, full) {
  return {
    protocol: 16, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W, height: H, band_centres_nm: BAND_NM, band_full_umol: full,
    scatter: 0.3, scatter_reach: 3, species: species(pigments.pink, pigments.green),
  };
}
function flat(w, h, refl, alpha = 255) {
  const m = { width: w, height: h, refl: new Float32Array(w * h * B), alpha: new Uint8Array(w * h).fill(alpha) };
  for (let i = 0; i < w * h; i++) m.refl.set(typeof refl === "number" ? new Array(B).fill(refl) : refl, i * B);
  return m;
}
function materials() {
  const p = SPRITES.pocillopora;
  return { [p.pink.swatch]: flat(8, 8, 0.4), [p.green.swatch]: flat(8, 8, 0.4) };
}
function drawn({ form, light, pigments = { pink: [], green: [] }, full = new Array(B).fill(100), mats = materials() }) {
  const h = hello(pigments, full);
  const scene = new Scene(h, { grain: 0, rockTexture: 0, shafts: 0, shading: 0 });
  const lightPic = new Uint8Array(W * H * B).fill(120);
  scene.update(lightPic, new Uint8Array(0));
  const cells = [];
  for (let y = 98; y < 102; y++) for (let x = 8; x < 12; x++) cells.push({ x, y });
  const sb = [];
  const u16 = (v) => sb.push(v & 255, v >> 8);
  sb.push(cells.length, 0, 0, 0);
  for (const c of cells) { u16(c.x); u16(c.y); u16(0); sb.push(0, PATCH); }
  sb.push(0, 0, 0, 0);
  const shapes = parseShapes(Uint8Array.from(sb));
  const st = new Uint8Array(21 * cells.length + 1);
  for (let p = 0; p < cells.length; p++) {
    // (polyps in: the glow of the tissue alone; the polyps' own glow is coralscene.test.mjs's)
    st[21 * p] = 0; st[21 * p + 2] = 255; st[21 * p + 3] = 127; st[21 * p + 4] = 255;
    st.set(light, 21 * p + 5);
  }
  const colonies = [{ id: 1, species: 0, form, layer: 0, cells: cells.length, alive: true, flow: [0, 0, 0] }];
  const tank = { hello: h, frame: { step: 1, colonies, readings: {} }, light: lightPic, frontKinds: null,
    current: null, kinds: scene.kinds, shapes, coralState: parseState(st, shapes) };
  const corals = new Corals();
  corals.setShapes(shapes, 0); corals.setState(tank.coralState, 0); corals.setColonies(colonies, 0);
  const cs = new CoralScene(scene, h, mats, { grain: 0, rockTexture: 0, shading: 0 });
  cs.draw(tank, corals, 0);
  cs.withHost = (host) => {
    const next = Uint8Array.from(st);
    for (let p = 0; p < cells.length; p++) next[21 * p + 3] = host;
    tank.coralState = parseState(next, shapes);
    corals.setState(tank.coralState, 1);
    cs.draw(tank, corals, 1);
    return cs.pixels;
  };
  return cs;
}
function patterned(cs, pattern = true) {
  const out = [];
  for (let y = 0; y < cs.scene.height; y++) for (let x = 0; x < PW; x++) {
    if (cs.colonyAt(x, y) && ((x * 3 + y * 5) % 7 === 0) === pattern) {
      const at = 4 * (y * PW + x);
      out.push(Array.from(cs.pixels.subarray(at, at + 3)));
    }
  }
  return out;
}
function meanChannel(cs, channel, pattern = true) {
  const values = patterned(cs, pattern);
  assert.ok(values.length > 0);
  return values.reduce((s, c) => s + c[channel], 0) / values.length;
}

test("greener_under_blue_than_under_white_at_equal_par", () => {
  // the default reef lamp's channels (crates/reef-core/src/light.rs: Lamp::default_lamp)
  const norm = (s) => s.map((v) => v / sum(s));
  const blue = norm(Array.from(gaussianBands(470, 12, BAND_NM)));
  const b450 = norm(Array.from(gaussianBands(450, 12, BAND_NM)));
  const hump = norm(Array.from(gaussianBands(570, 60, BAND_NM)));
  const white = b450.map((v, b) => 0.35 * v + 0.65 * hump[b]);
  const full = new Array(B).fill(400);
  const atPar = (s) => {
    const par = sum(s.slice(1));
    return s.map((v) => Math.round(((150 * v) / par / full[0]) * 255));
  };
  const green = (light, pigments) => meanChannel(drawn({ form: 1, light, pigments: { pink: [], green: pigments }, full }), 1);
  const adapted = drawn({ form: 1, light: atPar(blue), pigments: { pink: [], green: [GREEN] }, full });
  const underBlue = meanChannel(adapted, 1);
  const underWhite = green(atPar(white), [GREEN]);
  assert.ok(underBlue > underWhite, `green ${underBlue} under blue, ${underWhite} under white`);
  assert.ok(underBlue > meanChannel(adapted, 0) && underBlue > meanChannel(adapted, 2), "the green form stays green under the reef lamp");
  assert.ok(green(atPar(blue), []) < green(atPar(white), []));
});

test("a_form_with_a_red_protein_glows_throughout_living_tissue", () => {
  const light = new Array(B).fill(50);
  const lit = drawn({ form: 0, light, pigments: { pink: [POCILLOPORIN, RED], green: [] } });
  const plain = drawn({ form: 0, light, pigments: { pink: [POCILLOPORIN, { ...RED, quantum_yield: 0 }], green: [] } });
  assert.ok(meanChannel(lit, 0) > meanChannel(plain, 0));
  assert.ok(meanChannel(lit, 0, false) > meanChannel(plain, 0, false));
});

test("the_green_form_glows_throughout_living_tissue", () => {
  const light = new Array(B).fill(50);
  const noYield = [{ ...GREEN, quantum_yield: 0 }];
  const lit = drawn({ form: 1, light, pigments: { pink: [], green: [GREEN] } });
  const plain = drawn({ form: 1, light, pigments: { pink: [], green: noYield } });
  assert.ok(meanChannel(lit, 1) > meanChannel(plain, 1));
  assert.ok(meanChannel(lit, 1, false) > meanChannel(plain, 1, false));
});

test("a_new_host_byte_changes_transmission_and_glow", () => {
  const light = new Array(B).fill(50);
  const reflective = drawn({ form: 0, light, pigments: { pink: [{ ...RED, quantum_yield: 0 }], green: [] } });
  const thickTransmission = meanChannel(reflective, 0);
  reflective.withHost(20);
  const thinTransmission = meanChannel(reflective, 0);
  assert.ok(thinTransmission > thickTransmission, `red ${thinTransmission} with less absorbing tissue, ${thickTransmission} before`);

  // the glow alone: the same tissue with the pigment glowing, less the same without
  const cs = drawn({ form: 0, light, pigments: { pink: [RED], green: [] } });
  const dull = drawn({ form: 0, light, pigments: { pink: [{ ...RED, quantum_yield: 0 }], green: [] } });
  const thickGlow = meanChannel(cs, 0) - meanChannel(dull, 0);
  cs.withHost(20);
  dull.withHost(20);
  const thinGlow = meanChannel(cs, 0) - meanChannel(dull, 0);
  assert.ok(thickGlow > thinGlow && thinGlow >= 0, `red fluorescence ${thinGlow} with less pigment, ${thickGlow} before`);
  cs.withHost(0);
  const plain = drawn({ form: 0, light });
  assert.deepEqual(cs.pixels, plain.pixels, "no tissue carbon, no glow");
});
