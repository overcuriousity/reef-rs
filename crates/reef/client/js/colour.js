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
//    constant h c (and the band width, the same for every band) cancels in step 5.
// 4. CIE XYZ: X = Σ_b P_b x̄_b, Y = Σ_b P_b ȳ_b, Z = Σ_b P_b z̄_b, with x̄, ȳ, z̄ the CIE 1931
//    2° matching functions averaged over each band (palette.js).
// 5. Exposure. XYZ are scaled so that every band at 255 on reflectance 1 (a white surface
//    under the full lamp at the water surface) has Y = EXPOSURE, the luminance of screen
//    white. The scale is fixed: dim light gives a dark pixel.
// 6. Linear sRGB: the IEC 61966-2-1 matrix (palette.js), D65 white = 1, 1, 1.
// 7. Out of gamut below: a channel below 0 is a colour more saturated than the screen can
//    show. The colour is moved toward the grey of the same luminance Y (that is, mixed with
//    white of equal luminance) just far enough that its lowest channel is 0. Luminance and
//    hue stay; only saturation is lost. Channels are not clipped one by one.
// 8. Out of gamut above: a colour brighter than the screen (a channel above 1) is divided
//    by its largest channel, which keeps hue and saturation and loses brightness.
// 9. The sRGB transfer curve (IEC 61966-2-1), then bytes 0 to 255.
//
// Steps 1 to 6 are linear in the reflected light, so makeConverter folds them into four
// weights per band (R, G, B and Y). A call of toRgb then costs 80 multiplications for steps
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
  // Steps 1 and 3: radiant power (up to the constant h c) per light byte, per band.
  const power = new Float64Array(N_BANDS);
  for (let b = 0; b < N_BANDS; b++) {
    const flux = bandFullUmol[b] > 0 ? bandFullUmol[b] : 0;
    power[b] = flux / 255 / bandNm[b];
  }
  // Step 5: Y of the full lamp on white, and the scale that makes it EXPOSURE.
  let fullY = 0;
  for (let b = 0; b < N_BANDS; b++) fullY += 255 * power[b] * CMF.y[b];
  const scale = fullY > 0 ? EXPOSURE / fullY : 0;
  // Steps 4 to 6 per band: what one unit of reflected light byte adds to linear R, G, B and
  // to Y.
  const wr = new Float64Array(N_BANDS);
  const wg = new Float64Array(N_BANDS);
  const wb = new Float64Array(N_BANDS);
  const wy = new Float64Array(N_BANDS);
  const m = XYZ_TO_SRGB;
  for (let b = 0; b < N_BANDS; b++) {
    const x = scale * power[b] * CMF.x[b];
    const y = scale * power[b] * CMF.y[b];
    const z = scale * power[b] * CMF.z[b];
    wr[b] = m[0][0] * x + m[0][1] * y + m[0][2] * z;
    wg[b] = m[1][0] * x + m[1][1] * y + m[1][2] * z;
    wb[b] = m[2][0] * x + m[2][1] * y + m[2][2] * z;
    wy[b] = y;
  }

  return {
    // Writes the screen colour of a surface of `reflectance` lit by `spectrum` (light bytes,
    // 0 to 255 per band) as R, G, B at `out[at]`, `out[at + 1]`, `out[at + 2]`; `out[at + 3]`
    // is left alone.
    toRgb(spectrum, reflectance, out, at) {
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
      // Step 7: toward the grey of luminance y until the lowest channel is 0.
      const low = r < g ? (r < bl ? r : bl) : g < bl ? g : bl;
      if (low < 0) {
        if (y > 0) {
          const t = y / (y - low);
          r = y + t * (r - y);
          g = y + t * (g - y);
          bl = y + t * (bl - y);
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
      // Step 9.
      out[at] = srgbByte(r);
      out[at + 1] = srgbByte(g);
      out[at + 2] = srgbByte(bl);
    },
  };
}
