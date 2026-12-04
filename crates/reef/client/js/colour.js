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
// 5. Linear sRGB: the IEC 61966-2-1 matrix (palette.js), D65 white = 1, 1, 1.
// 6. Exposure, one fixed scale for the lamp. It is chosen when the converter is made so that
//    a perfect white surface under the full lamp at the water surface (every band at 255,
//    reflectance 1) has its largest linear sRGB channel equal to EXPOSURE. There is no white
//    balance: the picture is as blue as the lamp is. The scale does not follow the light, so
//    dim light gives a dark pixel. Light that is the lamp's own colour, at or below full, does
//    not go above 1. A surface, film or water that makes the light MORE saturated than the
//    lamp can still: some matching-function weights are negative (blue gets a negative share
//    from green and yellow light, for example), so taking the green and yellow out of the
//    full lamp raises blue. With the default reef lamp this is at most 1.2% in blue; steps 7
//    and 8 handle it. A lamp whose own colour is outside the gamut (a channel below 0 under
//    the full lamp, e.g. one of only blue LEDs) has its full light on white moved toward grey
//    by step 7, so its brightest channel ends below full scale.
// 7. Out of gamut below: a channel below 0 is a colour more saturated than the screen can
//    show. The colour is moved toward the grey of the same luminance Y (that is, mixed with
//    white of equal luminance) just far enough that its lowest channel is 0. Luminance and
//    hue stay; only saturation is lost. Channels are not clipped one by one.
// 8. Out of gamut above: a colour brighter than the screen (a channel above 1) is divided
//    by its largest channel, which keeps hue and saturation and loses brightness.
// 9. The sRGB transfer curve (IEC 61966-2-1), then bytes 0 to 255.
//
// Steps 1 to 6 are linear in the reflected light, so makeConverter folds them into four
// weights per band (R, G, B and Y; Y in the same scale, so that the grey of luminance Y is
// Y, Y, Y). A call of toRgb then costs 80 multiplications for steps
// 1 to 6 (16 for the reflected light, 64 for the four weighted sums), 3 multiplications and
// 1 division for step 7 and 3 divisions for step 8 (each only when needed), and for step 9
// 2 multiplications and one Math.pow (or one multiplication) per channel. It allocates
// nothing.

import { CMF, XYZ_TO_SRGB, EXPOSURE } from "./palette.js";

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
export function makeConverter(bandNm, bandFullUmol) {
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
  for (let b = 0; b < N_BANDS; b++) {
    const x = power[b] * CMF.x[b];
    const y = power[b] * CMF.y[b];
    const z = power[b] * CMF.z[b];
    wr[b] = m[0][0] * x + m[0][1] * y + m[0][2] * z;
    wg[b] = m[1][0] * x + m[1][1] * y + m[1][2] * z;
    wb[b] = m[2][0] * x + m[2][1] * y + m[2][2] * z;
    wy[b] = y;
  }
  // Step 6: the full lamp on white, and the scale that brings its largest channel to EXPOSURE.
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
  const scale = EXPOSURE / brightest;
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
    const y = out[at + 3];
    // Step 7: toward the grey of luminance y until the lowest channel is 0.
    const low = r < g ? (r < bl ? r : bl) : g < bl ? g : bl;
    if (low < 0) {
      if (y > 0) {
        const t = y / (y - low);
        r = y + t * (r - y);
        g = y + t * (g - y);
        bl = y + t * (bl - y);
        // The lowest channel is now 0 up to rounding (about 1e-17); make it exactly 0.
        if (r < 0) r = 0;
        if (g < 0) g = 0;
        if (bl < 0) bl = 0;
      } else {
        r = g = bl = 0;
      }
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
