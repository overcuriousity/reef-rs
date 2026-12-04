// Spectrum to screen colour (pure: no DOM, no imports beyond palette.js).
//
// What one pixel's colour is made from: the light arriving at it, per band, times the
// reflectance of the surface there, per band. The steps, in order:
//
// 1. Light. A light byte s (0 to 255, as on the wire) stands for the photon flux
//    s / 255 × band_full_umol[b] in µmol photons/m²/s.
// 2. Reflected light: times the surface's reflectance r[b] (0 to 1).
// 3. Energy. The colour matching functions weigh radiant power, and a photon of wavelength
//    λ carries energy h c / λ, so the power in band b is proportional to flux / λ_b. The
//    constant h c (and the band width, the same for every band) cancels in step 6.
// 4. CIE XYZ: X = Σ_b P_b x̄_b, Y = Σ_b P_b ȳ_b, Z = Σ_b P_b z̄_b, with x̄, ȳ, z̄ the CIE 1931
//    2° matching functions averaged over each band (palette.js).
// 4a. The eye's adaptation to the lamp: a von Kries gain per cone in Bradford cone space
//    (palette.js: BRADFORD), from the full lamp's white on a perfect white toward D65, to the
//    degree ADAPTATION (0 none, 1 the full lamp on white is neutral). Fixed to the FULL lamp,
//    so a dimmer or differently mixed light (dawn, dusk, moonlight) still shows its colour.
//    A cone's gain ratio is capped at ADAPTATION_GAIN_CAP, so a lamp of one narrow channel
//    cannot blow up. It is linear, so it folds into the per-band weights.
// 5. Linear sRGB: the IEC 61966-2-1 matrix (palette.js), D65 white = 1, 1, 1.
// 6. Exposure, one fixed scale for the lamp, after the adaptation. It is chosen when the
//    converter is made so that a perfect white surface under the full lamp at the water
//    surface (every band at 255, reflectance 1) has its largest linear sRGB channel equal to
//    the exposure (palette.js: EXPOSURE, 2.2, set for lit sand, so such a white clips in step
//    8). There is no white balance beyond step 4a: the picture keeps what is left of the
//    lamp's colour. The scale does not follow the light, so dim light gives a dark pixel.
//    At an exposure of 1, light that is the lamp's own colour, at or below full, does not go
//    above 1, but a surface, film or water that makes the light MORE saturated than the lamp
//    can: some matching-function weights are negative (blue gets a negative share from green
//    and yellow light, for example), so taking the green and yellow out of the full lamp
//    raises blue. With the default reef lamp this is at most 1.2% in blue without adaptation,
//    2.6% at a degree of 0.5 and 4.1% at 0.7 (more at higher degrees: fully adapted, red light
//    alone can reach 2.3 times full scale, the lamp having little red). Steps 7 and 8 handle
//    it. A lamp whose own colour is outside the gamut after step 4a (a channel below 0 under
//    the full lamp, e.g. one of only blue LEDs, unadapted) has white added to its full light
//    on white by step 7, so at an exposure of 1 its brightest channel ends above full scale
//    and step 8 divides it down.
// 7. Out of gamut below: a channel below 0 is a colour more saturated than the screen can
//    show. White is added to it until its lowest channel is 0: r, g, b each minus the lowest
//    of them. Source: John Walker, "Colour Rendering of Spectra" (fourmilab.ch), function
//    `constrain_rgb`: "add white to the colour to bring it into gamut". The hue stays, some
//    saturation is given up, and the luminance rises a little; the colour is not lost. (Until
//    2026-12-04 the colour was instead moved toward the grey of its own luminance Y. That
//    scales it down with Y, so the deep blues and violets, whose Y is near 0 and after step
//    4a can be below 0, came out nearly or wholly black.) Channels are not clipped one by one.
// 8. Out of gamut above: a colour brighter than the screen (a channel above 1) is divided
//    by its largest channel, which keeps hue and saturation and loses brightness.
// 9. The sRGB transfer curve (IEC 61966-2-1), then bytes 0 to 255.
//
// Steps 1 to 6 are linear in the reflected light, so makeConverter folds them into four
// weights per band (R, G, B and Y; Y, the luminance, in the same scale, for `linear` and
// `shown`; no step uses it). A call of toRgb then costs 80 multiplications for steps
// 1 to 6 (16 for the reflected light, 64 for the four weighted sums), 3 subtractions for
// step 7 and 3 divisions for step 8 (each only when needed), and for step 9
// 2 multiplications and one Math.pow (or one multiplication) per channel. It allocates
// nothing.

import { CMF, XYZ_TO_SRGB, EXPOSURE, BRADFORD, D65_WHITE, ADAPTATION, ADAPTATION_GAIN_CAP } from "./palette.js";

const N_BANDS = 16;

// A linear sRGB value (0 to 1; outside is clamped) as an sRGB byte.
export function srgbByte(linear) {
  const v = linear <= 0 ? 0 : linear >= 1 ? 1 : linear;
  const encoded = v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055;
  return Math.round(255 * encoded);
}

// A converter for one lamp: `bandNm` the band centres in nm and `bandFullUmol` the photon
// flux per band at the surface under the full lamp (hello's `band_centres_nm` and
// `band_full_umol`).
// `adaptation` is the degree of the eye's adaptation to the full lamp (step 4a), 0 to 1, and
// `exposure` the scale of step 6; both default to the palette's values.
export function makeConverter(bandNm, bandFullUmol, adaptation = ADAPTATION, exposure = EXPOSURE) {
  if (bandNm.length !== N_BANDS || bandFullUmol.length !== N_BANDS) {
    throw new Error(`need ${N_BANDS} bands, got ${bandNm.length} and ${bandFullUmol.length}`);
  }
  if (!Array.prototype.some.call(bandFullUmol, (v) => v > 0)) {
    throw new Error("the full lamp gives no light in any band");
  }
  // Steps 1 and 3: radiant power (up to the constant h c) per light byte, per band.
  const power = new Float64Array(N_BANDS);
  for (let b = 0; b < N_BANDS; b++) {
    const flux = bandFullUmol[b] > 0 ? bandFullUmol[b] : 0;
    power[b] = flux / 255 / bandNm[b];
  }
  // Steps 4 and 5 per band: what one unit of reflected light byte adds to linear R, G, B and
  // to Y, before exposure.
  const wr = new Float64Array(N_BANDS);
  const wg = new Float64Array(N_BANDS);
  const wb = new Float64Array(N_BANDS);
  const wy = new Float64Array(N_BANDS);
  const m = XYZ_TO_SRGB;
  const lamp = lampWhite(power);
  const adapt = adaptationMatrix(lamp, D65_WHITE.map((v) => v * lamp[1]), adaptation);
  for (let b = 0; b < N_BANDS; b++) {
    const x0 = power[b] * CMF.x[b];
    const y0 = power[b] * CMF.y[b];
    const z0 = power[b] * CMF.z[b];
    // step 4a
    const x = adapt[0][0] * x0 + adapt[0][1] * y0 + adapt[0][2] * z0;
    const y = adapt[1][0] * x0 + adapt[1][1] * y0 + adapt[1][2] * z0;
    const z = adapt[2][0] * x0 + adapt[2][1] * y0 + adapt[2][2] * z0;
    wr[b] = m[0][0] * x + m[0][1] * y + m[0][2] * z;
    wg[b] = m[1][0] * x + m[1][1] * y + m[1][2] * z;
    wb[b] = m[2][0] * x + m[2][1] * y + m[2][2] * z;
    wy[b] = y;
  }
  // Step 6: the full lamp on white, and the scale that brings its largest channel to `exposure`.
  let fullR = 0;
  let fullG = 0;
  let fullB = 0;
  for (let b = 0; b < N_BANDS; b++) {
    fullR += 255 * wr[b];
    fullG += 255 * wg[b];
    fullB += 255 * wb[b];
  }
  const brightest = Math.max(fullR, fullG, fullB);
  if (!(brightest > 0)) throw new Error(`the full lamp on white has no positive channel: ${brightest}`);
  const scale = exposure / brightest;
  for (let b = 0; b < N_BANDS; b++) {
    wr[b] *= scale;
    wg[b] *= scale;
    wb[b] *= scale;
    wy[b] *= scale;
  }

  // Steps 1 to 6 for one pixel: linear R, G, B and Y into `out[at]` to `out[at + 3]`. The one
  // place the sum is made; toRgb and linear both call it.
  function sum(spectrum, reflectance, out, at) {
    let r = 0;
    let g = 0;
    let bl = 0;
    let y = 0;
    for (let b = 0; b < N_BANDS; b++) {
      const s = spectrum[b] * reflectance[b]; // step 2
      r += wr[b] * s;
      g += wg[b] * s;
      bl += wb[b] * s;
      y += wy[b] * s;
    }
    out[at] = r;
    out[at + 1] = g;
    out[at + 2] = bl;
    out[at + 3] = y;
  }
  // Steps 7 and 8 on the sum in `out[at]` to `out[at + 3]`, in place: R, G, B become the linear
  // values the screen shows (0 to 1).
  function gamut(out, at) {
    let r = out[at];
    let g = out[at + 1];
    let bl = out[at + 2];
    // Step 7: white is added until the lowest channel is 0.
    const low = r < g ? (r < bl ? r : bl) : g < bl ? g : bl;
    if (low < 0) {
      r -= low;
      g -= low;
      bl -= low;
    }
    // Step 8: divide by the largest channel when it is above 1.
    const high = r > g ? (r > bl ? r : bl) : g > bl ? g : bl;
    if (high > 1) {
      r /= high;
      g /= high;
      bl /= high;
    }
    out[at] = r;
    out[at + 1] = g;
    out[at + 2] = bl;
  }
  // Made once per converter, so toRgb allocates nothing.
  const scratch = new Float64Array(4);

  // One code path: toRgb = sum, gamut, transfer curve; linear and shown stop after the first
  // and second of these.
  return {
    // Writes linear sRGB R, G, B and luminance Y of the reflected light after exposure and
    // before any gamut handling (steps 1 to 6) at `out[at]` to `out[at + 3]`. For tests.
    linear(spectrum, reflectance, out, at) {
      sum(spectrum, reflectance, out, at);
    },
    // Writes the linear sRGB values the screen shows (steps 1 to 8, each 0 to 1) at `out[at]`
    // to `out[at + 2]`; `out` needs room for four values (`out[at + 3]` gets Y). For tests.
    shown(spectrum, reflectance, out, at) {
      sum(spectrum, reflectance, out, at);
      gamut(out, at);
    },
    // Writes the screen colour of a surface of `reflectance` lit by `spectrum` (light bytes,
    // 0 to 255 per band) as R, G, B at `out[at]`, `out[at + 1]`, `out[at + 2]`; `out[at + 3]`
    // is left alone.
    toRgb(spectrum, reflectance, out, at) {
      sum(spectrum, reflectance, scratch, 0);
      gamut(scratch, 0);
      // Step 9.
      out[at] = srgbByte(scratch[0]);
      out[at + 1] = srgbByte(scratch[1]);
      out[at + 2] = srgbByte(scratch[2]);
    },
  };
}

// The lamp's white: the full lamp on a perfect white (`power` per light byte, every band at
// 255), CIE XYZ before exposure.
function lampWhite(power) {
  const lamp = [0, 0, 0];
  for (let b = 0; b < N_BANDS; b++) {
    lamp[0] += 255 * power[b] * CMF.x[b];
    lamp[1] += 255 * power[b] * CMF.y[b];
    lamp[2] += 255 * power[b] * CMF.z[b];
  }
  return lamp;
}

// Step 4a as one 3 × 3 matrix on CIE XYZ (rows: X, Y, Z out): into Bradford cone space, a
// gain per cone, back. `source` and `target` are the two whites in XYZ; per cone,
// gain = degree · target / source + (1 − degree), the ratio capped at ADAPTATION_GAIN_CAP
// (also where the source white gives a cone no response at all). Pure; the converter calls
// it with the lamp's white and D65 scaled to the lamp white's Y, so the gains change colour,
// not brightness.
export function adaptationMatrix(source, target, degree) {
  const coneSource = times(BRADFORD, source);
  const coneTarget = times(BRADFORD, target);
  const gain = [0, 1, 2].map((i) => {
    const ratio = coneSource[i] > 0 ? Math.min(coneTarget[i] / coneSource[i], ADAPTATION_GAIN_CAP) : ADAPTATION_GAIN_CAP;
    return degree * ratio + (1 - degree);
  });
  const back = inverse(BRADFORD);
  // back · diag(gain) · BRADFORD
  return [0, 1, 2].map((i) =>
    [0, 1, 2].map((j) => back[i][0] * gain[0] * BRADFORD[0][j] + back[i][1] * gain[1] * BRADFORD[1][j] +
      back[i][2] * gain[2] * BRADFORD[2][j]));
}

function times(mat, v) {
  return mat.map((row) => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
}

function inverse(a) {
  const [[p, q, r], [s, t, u], [v, w, x]] = a;
  const c = [
    [t * x - u * w, r * w - q * x, q * u - r * t],
    [u * v - s * x, p * x - r * v, r * s - p * u],
    [s * w - t * v, q * v - p * w, p * t - q * s],
  ];
  const det = p * c[0][0] + q * c[1][0] + r * c[2][0];
  return c.map((row) => row.map((e) => e / det));
}
