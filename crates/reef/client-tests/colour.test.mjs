// Spectrum to screen colour: palette.js (the display constants) and colour.js (the conversion).
import { test } from "node:test";
import assert from "node:assert/strict";

import { CMF, XYZ_TO_SRGB, REFLECTANCE, EXPOSURE, GRAIN } from "../client/js/palette.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";

const BAND_NM = Array.from({ length: 16 }, (_, b) => 390 + 20 * b);
// An equal-photon lamp: every band has the same photon flux at full power.
const FLAT = new Array(16).fill(100);
const WHITE = new Array(16).fill(1);

function rgb(conv, spectrum, reflectance) {
  const out = new Uint8ClampedArray(4);
  conv.toRgb(spectrum, reflectance, out, 0);
  return [out[0], out[1], out[2]];
}

function only(band, value = 255) {
  const s = new Array(16).fill(0);
  s[band] = value;
  return s;
}

// The sRGB decoding curve, to compare bytes as linear light.
function linear(byte) {
  const v = byte / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

test("darkness_is_black", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  assert.deepEqual(rgb(conv, new Array(16).fill(0), WHITE), [0, 0, 0]);
});

test("full_lamp_on_white_is_as_bright_as_it_gets", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  assert.equal(Math.max(...rgb(conv, new Array(16).fill(255), WHITE)), 255);
});

test("a_blue_lamp_gives_a_blue_pixel", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  const [r, g, b] = rgb(conv, only(BAND_NM.indexOf(450)), WHITE);
  assert.ok(b > 2 * g && b > 2 * r, `450 nm gives ${[r, g, b]}`);
  // Red is not the smallest at 450 nm: 450 nm lies on the violet side of the sRGB blue
  // primary. Its XYZ (x̄ 0.336, ȳ 0.038, z̄ 1.772) is linear sRGB R +0.15, G -0.18, B +1.88,
  // so after desaturation red stays above green. Red is the smallest from the 470 nm band on.
  const [r2, g2, b2] = rgb(conv, only(BAND_NM.indexOf(470)), WHITE);
  assert.ok(b2 > g2 && g2 > r2, `470 nm gives ${[r2, g2, b2]}`);
});

test("red_light_gives_a_red_pixel", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  const [r, g, b] = rgb(conv, only(BAND_NM.indexOf(650)), WHITE);
  assert.ok(r > g && r > b, `650 nm gives ${[r, g, b]}`);
});

test("half_the_light_is_darker_but_the_same_hue", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  const full = rgb(conv, new Array(16).fill(255), WHITE).map(linear);
  const half = rgb(conv, new Array(16).fill(127.5), WHITE).map(linear);
  assert.ok(Math.max(...half) < Math.max(...full));
  for (const [i, j] of [[1, 0], [2, 0], [2, 1]]) {
    const a = full[i] / full[j];
    const b = half[i] / half[j];
    assert.ok(Math.abs(a / b - 1) < 0.02, `channel ${i}/${j}: ${a} full, ${b} half`);
  }
});

test("a_dark_surface_is_darker", () => {
  const conv = makeConverter(BAND_NM, FLAT);
  const spectrum = new Array(16).fill(200);
  const bright = rgb(conv, spectrum, WHITE);
  const dark = rgb(conv, spectrum, new Array(16).fill(0.1));
  for (let c = 0; c < 3; c++) assert.ok(dark[c] <= bright[c], `${dark} against ${bright}`);
  assert.ok(Math.max(...dark) < Math.max(...bright), `${dark} against ${bright}`);
});

test("no_channel_is_ever_negative_or_above_255", () => {
  // A Float64Array as `out` shows the values toRgb writes before any clamping by the array.
  let seed = 12345;
  const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const lamps = [FLAT, BAND_NM.map((nm) => (nm < 500 ? 300 : 20))];
  const out = new Float64Array(3);
  for (let i = 0; i < 1000; i++) {
    const conv = makeConverter(BAND_NM, lamps[i % 2]);
    const spectrum = Array.from({ length: 16 }, () => (rand() < 0.3 ? 0 : rand() * 255));
    const reflectance = Array.from({ length: 16 }, () => rand());
    if (i % 10 === 0) spectrum.fill(0, 0, 15); // single-band light: far outside the gamut
    conv.toRgb(spectrum, reflectance, out, 0);
    for (const v of out) assert.ok(Number.isInteger(v) && v >= 0 && v <= 255, `${out}`);
  }
});

test("the_transfer_curve_matches_srgb", () => {
  assert.equal(srgbByte(0.5), 188);
  assert.ok(Math.abs(srgbByte(0.0031308) - 10) <= 1);
  assert.equal(srgbByte(0), 0);
  assert.equal(srgbByte(1), 255);
});

test("the_matching_functions_look_right", () => {
  const peak = CMF.y.indexOf(Math.max(...CMF.y));
  assert.equal(BAND_NM[peak], 550);
  const integral = (f) => f.reduce((a, v) => a + v, 0) * 20;
  assert.ok(Math.abs(integral(CMF.y) - 106.9) <= 2, `ȳ integral ${integral(CMF.y)}`);
  // The CIE table integrals of x̄, ȳ and z̄ are nearly equal (equal-energy white has x = y = 1/3).
  assert.ok(Math.abs(integral(CMF.x) - 106.9) <= 3, `x̄ integral ${integral(CMF.x)}`);
  assert.ok(Math.abs(integral(CMF.z) - 106.9) <= 3, `z̄ integral ${integral(CMF.z)}`);
  for (const f of [CMF.x, CMF.y, CMF.z]) assert.equal(f.length, 16);
});

test("the_band_means_are_the_5nm_table_averaged", () => {
  // CIE 1931 2° observer at 5 nm, 380 to 700 nm (the rows palette.js averages, as there).
  const T = [
    [0.001368, 0.000039, 0.006450001], [0.002236, 0.000064, 0.01054999], [0.004243, 0.00012, 0.02005001],
    [0.00765, 0.000217, 0.03621], [0.01431, 0.000396, 0.06785001], [0.02319, 0.00064, 0.1102],
    [0.04351, 0.00121, 0.2074], [0.07763, 0.00218, 0.3713], [0.13438, 0.004, 0.6456],
    [0.21477, 0.0073, 1.0390501], [0.2839, 0.0116, 1.3856], [0.3285, 0.01684, 1.62296],
    [0.34828, 0.023, 1.74706], [0.34806, 0.0298, 1.7826], [0.3362, 0.038, 1.77211],
    [0.3187, 0.048, 1.7441], [0.2908, 0.06, 1.6692], [0.2511, 0.0739, 1.5281],
    [0.19536, 0.09098, 1.28764], [0.1421, 0.1126, 1.0419], [0.09564, 0.13902, 0.8129501],
    [0.05795001, 0.1693, 0.6162], [0.03201, 0.20802, 0.46518], [0.0147, 0.2586, 0.3533],
    [0.0049, 0.323, 0.272], [0.0024, 0.4073, 0.2123], [0.0093, 0.503, 0.1582],
    [0.0291, 0.6082, 0.1117], [0.06327, 0.71, 0.07824999], [0.1096, 0.7932, 0.05725001],
    [0.1655, 0.862, 0.04216], [0.2257499, 0.9148501, 0.02984], [0.2904, 0.954, 0.0203],
    [0.3597, 0.9803, 0.0134], [0.4334499, 0.9949501, 0.008749999], [0.5120501, 1.0, 0.005749999],
    [0.5945, 0.995, 0.0039], [0.6784, 0.9786, 0.002749999], [0.7621, 0.952, 0.0021],
    [0.8425, 0.9154, 0.0018], [0.9163, 0.87, 0.001650001], [0.9786, 0.8163, 0.0014],
    [1.0263, 0.757, 0.0011], [1.0567, 0.6949, 0.001], [1.0622, 0.631, 0.0008],
    [1.0456, 0.5668, 0.0006], [1.0026, 0.503, 0.00034], [0.9384, 0.4412, 0.00024],
    [0.8544499, 0.381, 0.00019], [0.7514, 0.321, 0.0001], [0.6424, 0.265, 0.00004999999],
    [0.5419, 0.217, 0.00003], [0.4479, 0.175, 0.00002], [0.3608, 0.1382, 0.00001],
    [0.2835, 0.107, 0], [0.2187, 0.0816, 0], [0.1649, 0.061, 0],
    [0.1212, 0.04458, 0], [0.0874, 0.032, 0], [0.0636, 0.0232, 0],
    [0.04677, 0.017, 0], [0.0329, 0.01192, 0], [0.0227, 0.00821, 0],
    [0.01584, 0.005723, 0], [0.01135916, 0.004102, 0],
  ];
  assert.equal(T.length, 65);
  ["x", "y", "z"].forEach((name, k) => {
    for (let b = 0; b < 16; b++) {
      const p = [0, 1, 2, 3, 4].map((i) => T[4 * b + i][k]);
      const mean = (p[0] / 2 + p[1] + p[2] + p[3] + p[4] / 2) / 4; // trapezoid over the band
      const got = CMF[name][b];
      assert.ok(Math.abs(got - mean) <= 1e-5 * Math.max(mean, 1e-3), `${name} band ${b}: ${got} vs ${mean}`);
    }
  });
});

test("the_srgb_matrix_maps_d65_white_to_white", () => {
  // D65 white point, Y = 1 (x = 0.3127, y = 0.3290 in IEC 61966-2-1).
  const d65 = [0.3127 / 0.329, 1, (1 - 0.3127 - 0.329) / 0.329];
  for (const row of XYZ_TO_SRGB) {
    const v = row[0] * d65[0] + row[1] * d65[1] + row[2] * d65[2];
    assert.ok(Math.abs(v - 1) < 2e-3, `row ${row} gives ${v}`);
  }
});

test("reflectances_are_fractions_per_band", () => {
  for (const name of ["rock", "sand", "backWall"]) {
    const r = REFLECTANCE[name];
    assert.equal(r.length, 16, name);
    for (const v of r) assert.ok(v > 0 && v < 1, `${name}: ${v}`);
  }
  assert.ok(REFLECTANCE.backWall.every((v) => v === 0.06));
  assert.equal(EXPOSURE, 1.0);
  assert.equal(GRAIN, 0.12);
});
