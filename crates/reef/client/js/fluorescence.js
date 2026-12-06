// Fluorescence of the corals' host pigments (pure: no DOM, no imports).
//
// The same numbers as the simulation (crates/reef-core/src/coral/mod.rs: `pigment_bands`,
// `screen`; crates/reef-core/src/light.rs: `gaussian_bands`): a pigment absorbs by a bell over
// the 16 bands, the largest band at its `peak_m2_per_mol_c`; light through tissue of host
// carbon `hostCm2` (mol C per m²) loses 1 - exp(-depth) per band, the depth being the sum of
// all the pigments' absorption times `hostCm2`, and the absorbed light is shared among the
// pigments by their share of the depth in that band. A pigment gives back its absorbed photons
// (summed over the bands) times its `quantum_yield`, spread over the bands by its emission
// bell (shares summing to 1). Nothing glows without absorbed light.

const N_BANDS = 16;
// the bands' width, nm (the simulation's and the wire's)
const BAND_NM = 20;

// A bell-shaped spectrum as its (not normalised) share in each band: the bell sampled at 1 nm
// steps within the band, at the middle of each nm (band b from bandNm[b] - 10 to
// bandNm[b] + 10 nm; with hello's centres that is the simulation's 380 + 20 b to 400 + 20 b).
export function gaussianBands(centreNm, sigmaNm, bandNm) {
  const out = new Float64Array(N_BANDS);
  for (let b = 0; b < N_BANDS; b++) {
    const first = bandNm[b] - BAND_NM / 2;
    let sum = 0;
    for (let i = 0; i < BAND_NM; i++) {
      const nm = first + i + 0.5;
      sum += Math.exp(-0.5 * ((nm - centreNm) / sigmaNm) ** 2);
    }
    out[b] = sum;
  }
  return out;
}

// A pigment's absorption per band (m² per mol host C, the largest band at
// `peak_m2_per_mol_c`) and its emission shares (summing to 1; all 0 at a yield of 0). Rounded
// to single precision as the simulation keeps them.
export function pigmentBands(pigment, bandNm) {
  const bell = gaussianBands(pigment.absorb_nm, pigment.absorb_width_nm, bandNm);
  const top = Math.max(0, ...bell);
  const absorb = new Float64Array(N_BANDS);
  for (let b = 0; b < N_BANDS; b++) absorb[b] = top > 0 ? Math.fround((bell[b] / top) * pigment.peak_m2_per_mol_c) : 0;
  const emit = new Float64Array(N_BANDS);
  if (pigment.quantum_yield > 0) {
    const e = gaussianBands(pigment.emit_nm, pigment.emit_width_nm, bandNm);
    let total = 0;
    for (let b = 0; b < N_BANDS; b++) total += e[b];
    if (total > 0) for (let b = 0; b < N_BANDS; b++) emit[b] = Math.fround(e[b] / total);
  }
  return { absorb, emit };
}

// A form's pigments (hello's) ready for `emitted`: each with its bands and its yield.
export function formPigments(pigments, bandNm) {
  return (pigments || []).map((p) => ({ ...pigmentBands(p, bandNm), quantum_yield: p.quantum_yield }));
}

// White light's transmission through the host's tissue is its reflectance over the pale
// skeleton. `pigments` comes from `formPigments`; `hostCm2` is the tissue's carbon per m².
// The same absorption law as the simulation and `emitted` gives the host colour without a
// painted tissue tile. Writes 16 bands into `out` and returns it.
export function hostReflectance(pigments, hostCm2, out) {
  for (let b = 0; b < N_BANDS; b++) {
    let depth = 0;
    for (const p of pigments) depth += p.absorb[b] * hostCm2;
    out[b] = Math.exp(-depth);
  }
  return out;
}

// The light the pigments give back, per band, into `out` (also returned). `light16` is the
// light on the tissue as light bytes and `bandFull` what a byte of 255 is per band (hello's
// `band_full_umol`), so the photons are counted as photons: band b's byte s is
// s / 255 × bandFull[b]. `pigments` from `formPigments`; `hostCm2` the host's carbon per m²
// of tissue. `out` is in light-byte units of each band, to be added to the reflected light.
// A band whose full value is 0 can show nothing, so it gets 0 there: the emission is then
// less than in photons, never more, so no more is given back than was absorbed.
export function emitted(light16, pigments, hostCm2, out, bandFull) {
  out.fill(0);
  const n = pigments.length;
  if (n === 0 || !(hostCm2 > 0)) return out;
  if (taken.length < n) taken = new Float64Array(n);
  taken.fill(0);
  // per pigment, its absorbed photons summed over the bands
  for (let b = 0; b < N_BANDS; b++) {
    const flux = (light16[b] / 255) * (bandFull[b] > 0 ? bandFull[b] : 0);
    if (!(flux > 0)) continue;
    let depth = 0;
    for (let p = 0; p < n; p++) depth += pigments[p].absorb[b] * hostCm2;
    if (!(depth > 0)) continue;
    const absorbed = flux * (1 - Math.exp(-depth));
    for (let p = 0; p < n; p++) taken[p] += (absorbed * pigments[p].absorb[b] * hostCm2) / depth;
  }
  for (let p = 0; p < n; p++) {
    const give = taken[p] * pigments[p].quantum_yield;
    if (!(give > 0)) continue;
    const emit = pigments[p].emit;
    for (let b = 0; b < N_BANDS; b++) out[b] += give * emit[b];
  }
  // photons to light bytes of each band
  for (let b = 0; b < N_BANDS; b++) out[b] = bandFull[b] > 0 ? (out[b] * 255) / bandFull[b] : 0;
  return out;
}

// reused by `emitted`: per pigment, its absorbed photons
let taken = new Float64Array(4);
