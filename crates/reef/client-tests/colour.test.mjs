// Spectrum to screen colour: palette.js (the display constants) and colour.js (the conversion).
import { test } from "node:test";
import assert from "node:assert/strict";

import { CMF, XYZ_TO_SRGB, REFLECTANCE, EXPOSURE, GRAIN, CONES, ADAPTATION, HIGHLIGHT_KNEE } from "../client/js/palette.js";

// The tests of the conversion itself make their converters with an exposure of 1 (a perfect
// white under the full lamp just reaches full scale); `the_exposure_is_set_for_lit_sand` is
// about the palette's exposure.
import { makeConverter, srgbByte, adaptationMatrix, shoulder } from "../client/js/colour.js";

const BAND_NM = Array.from({ length: 16 }, (_, b) => 390 + 20 * b);
// An equal-photon lamp: every band has the same photon flux at full power.
const FLAT = new Array(16).fill(100);
const WHITE = new Array(16).fill(1);
// A hand copy of reef-core's default reef lamp (`Lamp::default_lamp` in
// crates/reef-core/src/light.rs), not read from it: violet 420/10 nm 10%, royal blue
// 450/12 nm 40%, blue 470/12 nm 15%, white (0.35 of 450/12 nm and 0.65 of 570/60 nm) 35%,
// and the warm channel (half 595/9 nm, half 660/10 nm) adding 5%, as photon flux per band at
// a surface PAR of 300 for the first four. If that lamp changes, update this copy and
// re-check the tests' premise that its full light on white is just inside the sRGB gamut
// (linear green +0.039 now; full_lamp_on_white_is_as_bright_as_it_gets relies on it).
const REEF_LAMP = (() => {
  const bell = (centre, sigma) => {
    const s = BAND_NM.map((_, b) => {
      let t = 0;
      for (let i = 0; i < 20; i++) t += Math.exp(-0.5 * ((380 + 20 * b + i + 0.5 - centre) / sigma) ** 2);
      return t;
    });
    const total = s.reduce((a, v) => a + v, 0);
    return s.map((v) => v / total);
  };
  const blue450 = bell(450, 12);
  const hump = bell(570, 60);
  const white = blue450.map((v, b) => 0.35 * v + 0.65 * hump[b]);
  const amber = bell(595, 9);
  const red = bell(660, 10);
  const warm = amber.map((v, b) => 0.5 * v + 0.5 * red[b]);
  const channels = [[bell(420, 10), 0.1], [blue450, 0.4], [bell(470, 12), 0.15], [white, 0.35], [warm, 0.05]];
  return BAND_NM.map((_, b) => channels.reduce((a, [s, share]) => a + s[b] * share * 300, 0));
})();
// Only the bands below 500 nm lit.
const BLUE_LAMP = BAND_NM.map((nm) => (nm < 500 ? 100 : 0));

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
  const conv = makeConverter(BAND_NM, FLAT, ADAPTATION, 1);
  assert.deepEqual(rgb(conv, new Array(16).fill(0), WHITE), [0, 0, 0]);
});

test("full_lamp_on_white_is_as_bright_as_it_gets", () => {
  // Exposure: at an exposure of 1 the full lamp on white has its largest linear channel at 1,
  // and no channel is clipped: each byte is the transfer curve of its own linear value after
  // the highlight shoulder (step 8).
  const full = new Array(16).fill(255);
  const lin = new Float64Array(4);
  for (const lamp of [FLAT, REEF_LAMP, BLUE_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    conv.linear(full, WHITE, lin, 0);
    assert.ok(Math.abs(Math.max(lin[0], lin[1], lin[2]) - 1) < 1e-12, `${lin}`);
  }
  // On screen, for lamps whose own colour is inside the sRGB gamut (the reef lamp just is:
  // its green is +0.04).
  for (const lamp of [FLAT, REEF_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    conv.linear(full, WHITE, lin, 0);
    assert.ok(Math.min(lin[0], lin[1], lin[2]) >= 0, `${lin}`);
    const bytes = rgb(conv, full, WHITE);
    assert.equal(Math.max(...bytes), srgbByte(shoulder(1)));
    assert.deepEqual(bytes, [srgbByte(shoulder(lin[0])), srgbByte(shoulder(lin[1])), srgbByte(shoulder(lin[2]))]);
  }
  // A lamp of only the bands below 500 nm is itself outside the gamut (green below 0) when
  // the eye does not adapt: its full light on white has white added (step 7), which lifts its
  // blue above full scale, and the shoulder (step 8) brings it below full scale: blue on top,
  // the lowest channel at 0.
  const unadapted = makeConverter(BAND_NM, BLUE_LAMP, 0, 1);
  unadapted.linear(full, WHITE, lin, 0);
  assert.ok(Math.min(lin[0], lin[1], lin[2]) < 0, `${lin}`);
  const blue = rgb(unadapted, full, WHITE);
  assert.ok(blue[2] > 230 && blue[2] < 255 && Math.min(...blue) === 0 && blue[2] > 2 * blue[0] && blue[2] > 2 * blue[1], `${blue}`);
});

test("rock_sand_and_white_differ_under_the_full_lamp", () => {
  const conv = makeConverter(BAND_NM, REEF_LAMP, ADAPTATION, 1);
  const full = new Array(16).fill(255);
  const white = rgb(conv, full, WHITE);
  const sand = rgb(conv, full, REFLECTANCE.sand);
  const rock = rgb(conv, full, REFLECTANCE.rock);
  const apart = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])));
  assert.ok(apart(white, sand) >= 20 && apart(sand, rock) >= 10, `${white} / ${sand} / ${rock}`);
  assert.ok(Math.max(...white) > Math.max(...sand) && Math.max(...sand) > Math.max(...rock), `${white} / ${sand} / ${rock}`);
  for (let c = 0; c < 3; c++) assert.ok(white[c] >= sand[c] && sand[c] >= rock[c], `${white} / ${sand} / ${rock}`);
});

test("nothing_at_or_below_full_lamp_clips", () => {
  let seed = 777;
  const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const lin = new Float64Array(4);
  const top = () => Math.max(lin[0], lin[1], lin[2]);
  for (const lamp of [FLAT, REEF_LAMP, BLUE_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    // Light of the lamp's own colour, dimmed, on any grey: never above 1.
    for (let i = 0; i < 200; i++) {
      conv.linear(new Array(16).fill(255 * rand()), new Array(16).fill(rand()), lin, 0);
      assert.ok(top() <= 1 + 1e-12, `${lin}`);
    }
  }
  // Random light at or below full on random surfaces at or below 1, under the reef lamp and a
  // blue-only lamp: at or below 1. This is not a guarantee for every spectrum: light more
  // saturated than the lamp can pass 1 a little (next test: at most 1.2% for the reef lamp).
  // The equal-photon lamp is left out here because there a surface reflecting only red light
  // reaches 1.32 in red, its own colour being far from its brightest channel.
  for (const lamp of [REEF_LAMP, BLUE_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    for (let i = 0; i < 1000; i++) {
      const spectrum = Array.from({ length: 16 }, () => 255 * rand());
      const reflectance = Array.from({ length: 16 }, () => rand());
      conv.linear(spectrum, reflectance, lin, 0);
      assert.ok(top() <= 1 + 1e-12, `${lin}`);
    }
  }
});

test("light_more_saturated_than_the_lamp_can_pass_full_scale_a_little", () => {
  // Blue has negative weights in green and yellow light, so a surface that reflects only the
  // bands below 500 nm under the full reef lamp is bluer than full scale, by about 1.2%: the
  // most any light at or below the full reef lamp can reach in blue (every band with a
  // positive blue weight at full, the others at 0). Such light is also below 0 in green, so
  // step 7 adds white (which lifts blue a little more) and step 8 divides it down; the bytes
  // are valid either way. Without adaptation; adapted to the lamp at the default degree (0.7)
  // the most is about 4.1% (2.6% at 0.5).
  const conv = makeConverter(BAND_NM, REEF_LAMP, 0, 1);
  const lin = new Float64Array(4);
  const blueOnly = BAND_NM.map((nm) => (nm < 500 ? 1 : 0));
  conv.linear(new Array(16).fill(255), blueOnly, lin, 0);
  assert.ok(lin[2] > 1 && lin[2] < 1.02, `${lin}`);
  makeConverter(BAND_NM, REEF_LAMP, ADAPTATION, 1).linear(new Array(16).fill(255), blueOnly, lin, 0);
  assert.ok(lin[2] > 1 && lin[2] < 1.045, `${lin}`);
  const out = new Float64Array(3);
  conv.toRgb(new Array(16).fill(255), blueOnly, out, 0);
  for (const v of out) assert.ok(Number.isInteger(v) && v >= 0 && v <= 255, `${out}`);
  assert.ok(out[2] > out[0] && out[2] > out[1], `${out}`);
});

test("the_shoulder_keeps_what_is_below_its_knee_and_bends_smoothly_above", () => {
  assert.equal(shoulder(0), 0);
  for (const x of [0.1, 0.3, HIGHLIGHT_KNEE]) assert.equal(shoulder(x), x);
  // continuous with slope 1 at the knee, rising, and below 1 however bright
  const e = 1e-6;
  assert.ok(Math.abs((shoulder(HIGHLIGHT_KNEE + e) - shoulder(HIGHLIGHT_KNEE)) / e - 1) < 1e-4);
  let last = HIGHLIGHT_KNEE;
  for (const x of [0.7, 1, 2, 5]) {
    const y = shoulder(x);
    assert.ok(y > last && y < 1 && y < x, `${x}: ${y}`);
    last = y;
  }
  assert.ok(shoulder(1e6) <= 1);
});

test("light_above_full_washes_toward_white", () => {
  // Twice and four times the full lamp on white are above full scale; each channel is bent on
  // its own, so the colour is brighter than the full lamp's and less saturated: its lowest
  // channel comes closer to its highest, as an eye or a camera sees a strongly lit surface.
  const sat = ([r, g, b]) => 1 - Math.min(r, g, b) / Math.max(r, g, b);
  for (const lamp of [FLAT, REEF_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    const one = rgb(conv, new Array(16).fill(255), WHITE);
    const two = rgb(conv, new Array(16).fill(510), WHITE);
    const four = rgb(conv, new Array(16).fill(1020), WHITE);
    for (let c = 0; c < 3; c++) assert.ok(one[c] <= two[c] && two[c] <= four[c], `${one} / ${two} / ${four}`);
    if (lamp === REEF_LAMP) assert.ok(sat(one) > sat(two) && sat(two) > sat(four), `${one} / ${two} / ${four}`);
    for (const v of four) assert.ok(v <= 255, `${four}`);
  }
});

test("a_blue_lamp_gives_a_blue_pixel", () => {
  const conv = makeConverter(BAND_NM, FLAT, ADAPTATION, 1);
  const [r, g, b] = rgb(conv, only(BAND_NM.indexOf(450)), WHITE);
  assert.ok(b > 2 * g && b > 2 * r, `450 nm gives ${[r, g, b]}`);
  // Red is not the smallest at 450 nm: 450 nm lies on the violet side of the sRGB blue
  // primary. Its XYZ (x̄ 0.336, ȳ 0.038, z̄ 1.772) is linear sRGB R +0.15, G -0.18, B +1.88,
  // so after desaturation red stays above green. Red is the smallest from the 470 nm band on.
  const [r2, g2, b2] = rgb(conv, only(BAND_NM.indexOf(470)), WHITE);
  assert.ok(b2 > g2 && g2 > r2, `470 nm gives ${[r2, g2, b2]}`);
});

test("red_light_gives_a_red_pixel", () => {
  const conv = makeConverter(BAND_NM, FLAT, ADAPTATION, 1);
  const [r, g, b] = rgb(conv, only(BAND_NM.indexOf(650)), WHITE);
  assert.ok(r > g && r > b, `650 nm gives ${[r, g, b]}`);
});

test("half_the_light_is_darker_but_the_same_hue", () => {
  // Below the highlight shoulder's knee (exposure 0.5), where step 8 changes nothing.
  const conv = makeConverter(BAND_NM, FLAT, ADAPTATION, 0.5);
  const full = rgb(conv, new Array(16).fill(255), WHITE).map(linear);
  const half = rgb(conv, new Array(16).fill(127.5), WHITE).map(linear);
  assert.ok(Math.max(...half) < Math.max(...full));
  for (const [i, j] of [[1, 0], [2, 0], [2, 1]]) {
    const a = full[i] / full[j];
    const b = half[i] / half[j];
    assert.ok(Math.abs(a / b - 1) < 0.02, `channel ${i}/${j}: ${a} full, ${b} half`);
  }
  // Out of gamut: the 450 nm band alone (of a lamp that is only that band) is below 0 in
  // green, so it goes through step 7 (without adaptation, which would pull it toward grey).
  // Compared as the linear values the screen shows, at a half and a quarter of the full light:
  // at exposure 0.5 both stay below the shoulder's knee.
  const lamp450 = BAND_NM.map((nm) => (nm === 450 ? 100 : 0));
  const conv450 = makeConverter(BAND_NM, lamp450, 0, 0.5);
  const lin = new Float64Array(4);
  const at = (v) => {
    const spectrum = lamp450.map((x) => (x > 0 ? v : 0));
    conv450.linear(spectrum, WHITE, lin, 0);
    assert.ok(lin[1] < 0, `${lin}`); // out of gamut before step 7
    const shown = new Float64Array(4);
    conv450.shown(spectrum, WHITE, shown, 0);
    return [shown[0], shown[1], shown[2]];
  };
  const half450 = at(127.5);
  const quarter450 = at(63.75);
  assert.equal(half450[1], 0);
  assert.equal(quarter450[1], 0);
  assert.ok(quarter450[2] < half450[2] && half450[2] < HIGHLIGHT_KNEE, `${half450}`);
  for (const c of [0, 2]) assert.ok(Math.abs(quarter450[c] / half450[c] - 0.5) < 1e-9, `${half450} / ${quarter450}`);
});

test("a_colour_out_of_gamut_takes_white_until_its_lowest_channel_is_zero", () => {
  // Step 7 (Walker's `constrain_rgb`): r, g, b each minus the lowest of them, when that is
  // below 0. Checked on dim light, which step 8 leaves alone.
  let seed = 4242;
  const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const lin = new Float64Array(4);
  const shown = new Float64Array(4);
  let outside = 0;
  let inside = 0;
  for (const lamp of [FLAT, REEF_LAMP, BLUE_LAMP]) {
    const conv = makeConverter(BAND_NM, lamp, ADAPTATION, 1);
    for (let i = 0; i < 300; i++) {
      // every third: one or two bands only, far outside the gamut
      const spectrum = Array.from({ length: 16 }, () => (i % 3 === 0 && rand() < 0.9 ? 0 : 60 * rand()));
      const reflectance = Array.from({ length: 16 }, () => rand());
      conv.linear(spectrum, reflectance, lin, 0);
      conv.shown(spectrum, reflectance, shown, 0);
      const low = Math.min(lin[0], lin[1], lin[2]);
      if (Math.max(lin[0], lin[1], lin[2]) - Math.min(low, 0) > HIGHLIGHT_KNEE) continue; // step 8's business
      if (low < 0) {
        outside++;
        for (let c = 0; c < 3; c++) assert.equal(shown[c], lin[c] - low);
        assert.equal(Math.min(shown[0], shown[1], shown[2]), 0);
      } else {
        // a colour inside the gamut is not touched
        inside++;
        for (let c = 0; c < 3; c++) assert.equal(shown[c], lin[c]);
      }
      for (let c = 0; c < 3; c++) assert.ok(shown[c] >= 0, `${shown}`);
    }
  }
  assert.ok(outside > 50 && inside > 50, `${outside} outside, ${inside} inside`);
});

test("deep_blue_and_violet_light_are_shown_not_lost", () => {
  // Light of one narrow band has almost no luminance (after the adaptation it can even be
  // below 0); mixed toward the grey of its luminance it was black. With white added it keeps
  // its colour.
  const full = new Array(16).fill(255);
  // a lamp of the 450 nm band alone, on white, at D 0.5 and exposure 1 (at the palette's
  // exposure the shoulder washes it toward white, as it should a light that bright)
  const lamp450 = BAND_NM.map((nm) => (nm === 450 ? 100 : 0));
  const blue = rgb(makeConverter(BAND_NM, lamp450, 0.5, 1), full, WHITE);
  assert.ok(blue[2] >= srgbByte(shoulder(1)), `${blue}`);
  assert.equal(blue[1], 0, `${blue}`);
  // Half adapted to a lamp of this one band, the eye's red cone gain is high (the lamp's white
  // has little for that cone), so much red comes with the blue: a violet, blue still on top.
  assert.ok(blue[2] > blue[0], `${blue}`);
  // not adapted, it is plainly blue
  const plain = rgb(makeConverter(BAND_NM, lamp450, 0, 1), full, WHITE);
  assert.ok(plain[2] >= srgbByte(shoulder(1)) && plain[2] > 2 * plain[0] && plain[1] === 0, `${plain}`);
  // one of the 410 nm band alone (where the reef lamp's 420 nm violet channel has most light)
  const violet = rgb(makeConverter(BAND_NM, BAND_NM.map((nm) => (nm === 410 ? 100 : 0)), 0.5, 1), full, WHITE);
  assert.ok(Math.max(...violet) > 100 && violet[2] > violet[1], `${violet}`);
  // under the reef lamp: the lamp's light in the 410 and 430 nm bands alone, and in the 450 nm
  // band alone, on white
  const reef = makeConverter(BAND_NM, REEF_LAMP, 0.5, 1);
  const lin = new Float64Array(4);
  reef.linear(full, WHITE, lin, 0);
  const lampY = lin[3];
  for (const bands of [[410, 430], [450]]) {
    const spectrum = BAND_NM.map((nm) => (bands.includes(nm) ? 255 : 0));
    reef.linear(spectrum, WHITE, lin, 0);
    // under a tenth of the full lamp's luminance (unadapted as adapted: the adaptation keeps it)
    assert.ok(lin[3] < 0.1 * lampY, `${bands}: luminance ${lin[3]} of ${lampY}`);
    const got = rgb(reef, spectrum, WHITE);
    assert.ok(got[2] > 100 && got[2] > 2 * got[1], `${bands}: ${got}`);
  }
});

test("a_lamp_without_light_is_refused", () => {
  assert.throws(() => makeConverter(BAND_NM, new Array(16).fill(0)), /no light/);
  assert.throws(() => makeConverter(BAND_NM, new Array(16).fill(-1)), /no light/);
  assert.throws(() => makeConverter(BAND_NM, new Array(15).fill(1)), /16 bands/);
});

test("shown_is_what_to_rgb_encodes", () => {
  // One code path: the bytes are the transfer curve of the values `shown` gives.
  let seed = 99;
  const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const conv = makeConverter(BAND_NM, REEF_LAMP, ADAPTATION, 1);
  const shown = new Float64Array(4);
  for (let i = 0; i < 200; i++) {
    const spectrum = Array.from({ length: 16 }, () => 300 * rand());
    const reflectance = Array.from({ length: 16 }, () => rand());
    conv.shown(spectrum, reflectance, shown, 0);
    for (const v of [shown[0], shown[1], shown[2]]) assert.ok(v >= 0 && v <= 1 + 1e-12, `${shown}`);
    assert.deepEqual(rgb(conv, spectrum, reflectance), [0, 1, 2].map((c) => srgbByte(shown[c])));
  }
});

test("a_dark_surface_is_darker", () => {
  const conv = makeConverter(BAND_NM, FLAT, ADAPTATION, 1);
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
  assert.ok(REFLECTANCE.backWall.every((v) => v === 0.03));
  assert.equal(EXPOSURE, 12.0);
  assert.equal(HIGHLIGHT_KNEE, 0.6);
  assert.equal(ADAPTATION, 0.7);
  assert.equal(GRAIN, 0.12);
});

// Eight cases under the full lamp (every band 255) at exposure 1, as the converter gave them
// before the adaptation to the lamp existed: equal-photon and reef lamp, on white, rock, sand
// and the back pane (reflectance 0.03, without the scatter share). The reef lamp's rows were
// taken again when the lamp gained its warm channel (2026-12-07): a little more red; all rows
// again with the highlight shoulder (2026-12-13), which lowers the channels above its knee.
const UNADAPTED = [
  ["flat", "white", [233, 229, 238]],
  ["flat", "rock", [164, 147, 143]],
  ["flat", "sand", [187, 169, 166]],
  ["flat", "backWall", [46, 44, 48]],
  ["reef", "white", [115, 59, 238]],
  ["reef", "rock", [71, 38, 145]],
  ["reef", "sand", [83, 45, 168]],
  ["reef", "backWall", [16, 4, 48]],
];
const LAMPS = { flat: FLAT, reef: REEF_LAMP };
const surface = (name) => (name === "white" ? WHITE : REFLECTANCE[name]);

test("with_no_adaptation_nothing_changes", () => {
  for (const [lamp, name, bytes] of UNADAPTED) {
    const conv = makeConverter(BAND_NM, LAMPS[lamp], 0, 1);
    assert.deepEqual(rgb(conv, new Array(16).fill(255), surface(name)), bytes, `${lamp} ${name}`);
  }
});

test("with_full_adaptation_the_full_lamp_on_white_is_neutral", () => {
  for (const lamp of [FLAT, REEF_LAMP]) {
    const [r, g, b] = rgb(makeConverter(BAND_NM, lamp, 1, 1), new Array(16).fill(255), WHITE);
    assert.ok(Math.max(r, g, b) - Math.min(r, g, b) <= 1, `${[r, g, b]}`);
    assert.equal(Math.max(r, g, b), srgbByte(shoulder(1)));
  }
});

test("partial_adaptation_lies_between", () => {
  // the reef lamp's white: blue over red falls as the degree rises
  const ratio = (d) => {
    const [r, , b] = rgb(makeConverter(BAND_NM, REEF_LAMP, d, 1), new Array(16).fill(255), WHITE);
    return b / r;
  };
  assert.ok(ratio(0) > ratio(ADAPTATION) && ratio(ADAPTATION) > ratio(1), `${ratio(0)} ${ratio(ADAPTATION)} ${ratio(1)}`);
  assert.ok(ADAPTATION > 0 && ADAPTATION < 1);
});

test("adaptation_keeps_darkness_black", () => {
  for (const d of [0, 0.5, ADAPTATION, 1]) {
    for (const lamp of [FLAT, REEF_LAMP, BLUE_LAMP]) {
      assert.deepEqual(rgb(makeConverter(BAND_NM, lamp, d, 1), new Array(16).fill(0), WHITE), [0, 0, 0]);
    }
  }
});

test("a_lamp_with_one_channel_does_not_blow_up", () => {
  // Lamps of a single band: the lamp's white has almost no response in some cone, and the
  // gain there is capped. The full lamp on white is still exactly full scale in its brightest
  // channel, every byte is valid, and other light under it stays finite.
  const lin = new Float64Array(4);
  const out = new Float64Array(3);
  for (const nm of [390, 450, 470, 530, 650, 690]) {
    const lamp = BAND_NM.map((v) => (v === nm ? 100 : 0));
    for (const d of [ADAPTATION, 1]) {
      const conv = makeConverter(BAND_NM, lamp, d, 1);
      conv.linear(new Array(16).fill(255), WHITE, lin, 0);
      assert.ok(Math.abs(Math.max(lin[0], lin[1], lin[2]) - 1) < 1e-9, `${nm} nm, D ${d}: ${lin}`);
      conv.toRgb(new Array(16).fill(255), REFLECTANCE.rock, out, 0);
      for (const v of out) assert.ok(Number.isInteger(v) && v >= 0 && v <= 255, `${nm} nm: ${out}`);
      conv.linear(new Array(16).fill(255), REFLECTANCE.sand, lin, 0);
      for (const v of lin) assert.ok(Number.isFinite(v) && Math.abs(v) < 10, `${nm} nm: ${lin}`);
    }
  }
});

test("the_cone_matrix_maps_white_to_equal_cones", () => {
  // the equal-energy white (X = Y = Z = 1) gives equal responses
  for (const row of CONES) assert.ok(Math.abs(row[0] + row[1] + row[2] - 1) < 1e-3, `${row}`);
});

test("daylight_is_never_green_to_an_eye_adapted_to_the_reef_lamp", () => {
  // CIE D65 (relative power, 390 to 690 nm by 20 nm) as photons, on grey, through a converter
  // adapted to the reef lamp: a blue lamp leaves the eye seeing white light warm (less blue),
  // never greener than red
  const power = [54.6, 91.5, 86.7, 117.0, 114.9, 108.8, 107.8, 107.7, 104.0, 96.3, 88.7, 89.6, 83.3, 80.0, 82.3, 69.7];
  const photons = power.map((e, b) => e * BAND_NM[b]);
  const scale = 255 / Math.max(...photons.map((v, b) => v / REEF_LAMP[b]));
  const day = photons.map((v, b) => (v / REEF_LAMP[b]) * scale);
  const lin = new Float64Array(4);
  const grey = new Array(16).fill(0.5);
  makeConverter(BAND_NM, REEF_LAMP).linear(day, grey, lin, 0);
  assert.ok(lin[1] <= lin[0] && lin[2] < lin[0], `daylight shows as ${[...lin].slice(0, 3)}`);
  // unadapted, daylight on grey is grey
  makeConverter(BAND_NM, REEF_LAMP, 0).linear(day, grey, lin, 0);
  const top = Math.max(lin[0], lin[1], lin[2]);
  for (let c = 0; c < 3; c++) assert.ok(lin[c] / top > 0.95, `unadapted ${[...lin].slice(0, 3)}`);
});

test("the_exposure_is_set_for_the_default_lamp", () => {
  // The reference ("full", byte 255) is the lamp at its greatest strength, twice the default.
  // With the palette's exposure, sand at the bed in the open under the default lamp at noon
  // (half the reference, and about 0.41 of the surface's light at the bed of a 54 cm tank: 214
  // of 520 in the live tank, 2026-12-08) reaches about full scale in its largest channel before
  // the shoulder: shown bright and a little washed toward white, as lit sand in photographs of
  // reef tanks; a perfect white under the full reference is nearly white.
  const conv = makeConverter(BAND_NM, REEF_LAMP);
  const full = new Array(16).fill(255);
  const bed = new Array(16).fill(255 * 0.5 * 0.41);
  const lin = new Float64Array(4);
  conv.linear(bed, REFLECTANCE.sand, lin, 0);
  const top = Math.max(lin[0], lin[1], lin[2]);
  assert.ok(top > 0.85 && top < 1.2, `${lin}`);
  const sand = rgb(conv, bed, REFLECTANCE.sand);
  assert.deepEqual(sand, [srgbByte(shoulder(lin[0])), srgbByte(shoulder(lin[1])), srgbByte(shoulder(lin[2]))]);
  assert.ok(Math.max(...sand) < 255, `${sand}`);
  conv.linear(full, WHITE, lin, 0);
  assert.ok(Math.abs(Math.max(lin[0], lin[1], lin[2]) - EXPOSURE) < 1e-9, `${lin}`);
  assert.ok(Math.min(...rgb(conv, full, WHITE)) > 200, `${rgb(conv, full, WHITE)}`);
});

// Bruce Lindbloom's white points (brucelindbloom.com, reference white table), Y = 1.
const LINDBLOOM_D65 = [0.95047, 1.0, 1.08883];
const LINDBLOOM_D50 = [0.96422, 1.0, 0.82521];

test("full_adaptation_takes_one_white_to_the_other", () => {
  const m = adaptationMatrix(LINDBLOOM_D65, LINDBLOOM_D50, 1);
  const got = m.map((row) => row[0] * LINDBLOOM_D65[0] + row[1] * LINDBLOOM_D65[1] + row[2] * LINDBLOOM_D65[2]);
  for (let i = 0; i < 3; i++) assert.ok(Math.abs(got[i] - LINDBLOOM_D50[i]) < 1e-9, `${got}`);
  // no adaptation is no change
  const none = adaptationMatrix(LINDBLOOM_D65, LINDBLOOM_D50, 0);
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) assert.ok(Math.abs(none[i][j] - (i === j ? 1 : 0)) < 1e-12);
});

test("partial_adaptation_mixes_linearly_with_no_change", () => {
  // matrix(D) = (1 − D) · I + D · matrix(1): the degree mixes the gains, which are linear
  const full = adaptationMatrix(LINDBLOOM_D65, LINDBLOOM_D50, 1);
  const half = adaptationMatrix(LINDBLOOM_D65, LINDBLOOM_D50, 0.5);
  for (let i = 0; i < 3; i++) {
    for (let j = 0; j < 3; j++) {
      const want = 0.5 * (i === j ? 1 : 0) + 0.5 * full[i][j];
      assert.ok(Math.abs(half[i][j] - want) < 1e-12, `[${i}][${j}] ${half[i][j]} against ${want}`);
    }
  }
});

test("the_reef_lamp_at_half_adaptation_gives_these_colours", () => {
  // Worked out here, step by step, from the matrix checked above (not from the converter):
  // photon flux / wavelength → XYZ by the matching functions; the lamp's white; adaptation
  // toward D65 at the lamp white's Y, degree 0.5; linear sRGB; exposure 1 on the lamp's
  // white, then the palette's EXPOSURE; the transfer curve. Rock, sand and the back pane at the scatter share (0.30)
  // under the default lamp (half the reference) at the bed (0.41 of the surface's light), all
  // inside the gamut, so step 7 does nothing; step 8 is the shoulder on each channel.
  const level = 255 * 0.5 * 0.41;
  const xyzOf = (reflectance, at = level) => {
    const v = [0, 0, 0];
    for (let b = 0; b < 16; b++) {
      const p = (at * reflectance[b] * REEF_LAMP[b]) / 255 / BAND_NM[b];
      v[0] += p * CMF.x[b];
      v[1] += p * CMF.y[b];
      v[2] += p * CMF.z[b];
    }
    return v;
  };
  const mul = (m, v) => m.map((r) => r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
  const white = xyzOf(WHITE, 255);
  const adapt = adaptationMatrix(white, LINDBLOOM_D65.map((v) => v * white[1]), 0.5);
  const rgbOf = (r) => mul(XYZ_TO_SRGB, mul(adapt, xyzOf(r)));
  const rgbOfFull = (r) => mul(XYZ_TO_SRGB, mul(adapt, xyzOf(r, 255)));
  const scale = EXPOSURE / Math.max(...rgbOfFull(WHITE));
  const conv = makeConverter(BAND_NM, REEF_LAMP, 0.5);
  const pane = REFLECTANCE.backWall.map((v) => v * 0.3);
  for (const [name, r] of [["rock", REFLECTANCE.rock], ["sand", REFLECTANCE.sand], ["back pane", pane]]) {
    const lin = rgbOf(r).map((v) => v * scale);
    for (const v of lin) assert.ok(v >= 0, `${name}: ${lin}`);
    const want = lin.map((v) => srgbByte(shoulder(v)));
    const got = rgb(conv, new Array(16).fill(level), r);
    for (let c = 0; c < 3; c++) assert.ok(Math.abs(got[c] - want[c]) <= 1, `${name}: ${got} against ${want}`);
  }
});
