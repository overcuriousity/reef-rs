// The lit picture of the tank in art pixels (pure: no DOM). One cell is 4 × 4 art pixels.
//
// Rock is drawn with the light picture's own value for its cell: the simulation lights rock
// surfaces itself. Two things seen through the front glass are not behind this slice's rock
// and are lit for the picture only, from the unshadowed light of their row:
// - `rowLight[y]`, per band: the largest value any water cell of row y has in the light
//   picture (a directly lit cell carries the unshadowed beam). A row with no lit water (all
//   bands 0: a row inside the bed, a fully shadowed row) takes the value of the row above, with
//   no further fall-off; above the first lit row it is 0.
// - The back pane is behind everything and is lit by its own share of the lamp, not through
//   the rock of this slice: every water cell of row y shows the back pane under
//   `scatter × rowLight[y]`, whatever its own light. A cave shows the same dim back as open
//   water at that depth, not a black hole.
// - The sand bed seen through the glass is a front face, like the rock's front faces, in
//   front of whatever stands on it: a sand cell's light is, per band, the larger of its own
//   light in the picture and the front share `scatter × rowLight[y]` (the per-band maximum,
//   as the simulation takes it for rock faces). So sand the picture leaves dark (the
//   simulation lights no sand without water beside or above it) is lit evenly along the bed,
//   under rocks and caves alike, and lit sand at the bed's surface is never dimmed.
// This is picture only. The simulation gives deep sand no light and the water in a cave only
// what reaches it; films do not grow by what is drawn here. The lens and the inspector must
// read the light picture, never these pixels or `rowLight`. At night `rowLight` is 0 and
// everything is black. The coral scene (coralscene.js) lights the front layer's sand and rock
// by the same front share, from this `rowLight`.
//
// A pixel: water shows the back pane (REFLECTANCE.backWall) under its row's light times
// `scatter`: the pane is a face lit from the side, like a rock's front face, and gets the
// simulation's share for such a face, not the water's full downward light. Rock and sand show
// their reflectance times the film's transmission squared (the light passes the film twice),
// times a grain factor per art pixel, 1 + GRAIN * (hash(seed, px, py) - 0.5) * 2, with hash a
// fixed integer hash of the tank's seed and the pixel. Rock has a texture besides
// (`rockFactor`, a display choice: palette.js): a factor per art pixel that varies smoothly
// over several pixels and drops in pits, fixed per tank by its seed like the grain. Both are
// worked out once per scene and scale the reflectance only: no light, no colour of their own.
// The cell kinds come as a picture of their own and can change (dead skeleton becomes rock):
// `setKinds` takes new ones, and the rock texture follows them. Until then every cell is water.
//
// The colour of a cell is worked out once (colour.js, steps 1 to 8); the grain then scales
// the cell's linear colour per art pixel, and a table gives the sRGB byte. A colour brighter
// than the screen has already been divided down to full scale by colour.js (step 8); the
// grain then darkens it where it is below 1 and leaves it at full scale where it is above
// (divided down again), so on such a cell the grain shows only half its range. With the
// palette's exposure this happens only to surfaces brighter than lit sand. A cell with no
// light at all is written black without the conversion. `update` allocates nothing and does
// not change the pictures it is given.

import { makeConverter, srgbByte } from "./colour.js";
import { REFLECTANCE, GRAIN, ROCK_TEXTURE, ROCK_PIT, ROCK_PIT_BELOW } from "./palette.js";

// An art pixel is 1.5 mm of the tank; hello's `cell_mm` gives the cell's size.
const ART_PX_MM = 1.5;
const WATER = 0;
const ROCK = 1;
const SAND = 2;

// Linear values 0..1 in this many steps for the sRGB transfer curve. At 16384 steps a step is
// at most 0.2 of a byte (near black, where the curve is steepest).
const CURVE_STEPS = 16384;
const CURVE = (() => {
  const t = new Uint8Array(CURVE_STEPS);
  for (let i = 0; i < CURVE_STEPS; i++) t[i] = srgbByte(i / (CURVE_STEPS - 1));
  return t;
})();

// A fixed integer hash of the seed and an art pixel, 0 <= h < 1.
function hash01(seed, x, y) {
  const lo = seed % 4294967296 | 0;
  const hi = Math.floor(seed / 4294967296) | 0;
  let h = Math.imul(lo ^ 0x5bd1e995, 0x9e3779b1) ^ Math.imul(hi + 0x27d4eb2f, 0x165667b1);
  h ^= Math.imul(x + 0x632be59b, 0x85ebca77);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
  h ^= Math.imul(y + 0x1b873593, 0xc2b2ae3d);
  h ^= h >>> 16;
  h = Math.imul(h, 0x7feb352d);
  h ^= h >>> 15;
  h = Math.imul(h, 0x846ca68b);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

// The grain's factor on the reflectance at an art pixel: 1 + amount * (hash - 0.5) * 2.
export function grainFactor(seed, px, py, amount = GRAIN) {
  return 1 + amount * (hash01(seed, px, py) - 0.5) * 2;
}

// Writes linear R, G, B (`lin[0..2]`, 0 to 1) times the factor `g` as sRGB bytes at
// `out[at]` to `out[at + 2]`: a colour above full scale after the factor is divided by its
// largest channel (it keeps its hue), then the transfer curve by table.
export function linearToBytes(lin, g, out, at) {
  const top = CURVE_STEPS - 1;
  let r = lin[0] * g;
  let gr = lin[1] * g;
  let bl = lin[2] * g;
  const high = r > gr ? (r > bl ? r : bl) : gr > bl ? gr : bl;
  if (high > 1) {
    r /= high;
    gr /= high;
    bl /= high;
  }
  out[at] = CURVE[(r * top + 0.5) | 0];
  out[at + 1] = CURVE[(gr * top + 0.5) | 0];
  out[at + 2] = CURVE[(bl * top + 0.5) | 0];
}

// The widths of the rock texture's two noises, art pixels.
const FINE_ART_PX = 6;
const COARSE_ART_PX = 20;

// Value noise, 0 to 1: a hash value at every `size`-th art pixel, blended smoothly between.
// `salt` keeps the noises of different sizes apart.
function valueNoise(seed, x, y, size, salt) {
  const gx = Math.floor(x / size);
  const gy = Math.floor(y / size);
  const fx = x / size - gx;
  const fy = y / size - gy;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);
  const a = hash01(seed, gx + salt, gy);
  const b = hash01(seed, gx + 1 + salt, gy);
  const c = hash01(seed, gx + salt, gy + 1);
  const d = hash01(seed, gx + 1 + salt, gy + 1);
  return (a + (b - a) * sx) * (1 - sy) + (c + (d - c) * sx) * sy;
}

// The rock texture's factor on the reflectance at an art pixel: 1 ± `amount` (ROCK_TEXTURE)
// from the two noises, and in the pits (the coarse noise below ROCK_PIT_BELOW) lower by the
// share ROCK_PIT.
export function rockFactor(seed, px, py, amount = ROCK_TEXTURE) {
  const fine = valueNoise(seed, px, py, FINE_ART_PX, 1000003);
  const coarse = valueNoise(seed, px, py, COARSE_ART_PX, 2000003);
  const f = 1 + amount * (fine + coarse - 1);
  return coarse < ROCK_PIT_BELOW && amount > 0 ? f * (1 - ROCK_PIT) : f;
}

// Whether an art pixel lies in a pit of the rock's texture.
export function rockPit(seed, px, py) {
  return valueNoise(seed, px, py, COARSE_ART_PX, 2000003) < ROCK_PIT_BELOW;
}

export class Scene {
  // `options.adaptation`: the degree of the eye's adaptation to the lamp (colour.js); the
  // palette's ADAPTATION when not given. `options.grain`: the grain, GRAIN when not given (0
  // in tests that compare light levels). `options.rockTexture`: the rock texture's amount,
  // ROCK_TEXTURE when not given (0: none, no pits either).
  constructor(hello, options = {}) {
    this.cellsWide = hello.width;
    this.cellsHigh = hello.height;
    // art pixels per cell, across and down: an art pixel is 1.5 mm
    this.cellPx = hello.cell_mm / ART_PX_MM;
    if (!Number.isInteger(this.cellPx) || this.cellPx < 1) {
      throw new Error(`cell_mm ${hello.cell_mm} is no whole number of art pixels`);
    }
    this.width = this.cellPx * hello.width;
    this.height = this.cellPx * hello.height;
    this.bands = hello.band_centres_nm.length;
    this.scatter = hello.scatter;
    this.converter = makeConverter(hello.band_centres_nm, hello.band_full_umol, options.adaptation);
    this.backPane = Float64Array.from(REFLECTANCE.backWall, (r) => r * hello.scatter);
    this.pixels = new Uint8ClampedArray(this.width * this.height * 4);
    for (let i = 3; i < this.pixels.length; i += 4) this.pixels[i] = 255;
    this.seed = Number(hello.cfg.seed);
    this.grainAmount = options.grain ?? GRAIN;
    this.texture = options.rockTexture ?? ROCK_TEXTURE;
    this.grain = new Float32Array(this.width * this.height);
    this.setKinds(new Uint8Array(this.cellsWide * this.cellsHigh));
    // reused by update
    this.spectrum = new Float64Array(this.bands);
    this.reflectance = new Float64Array(this.bands);
    this.linear = new Float64Array(4);
    // per row and band, the unshadowed light of the row (see the header)
    this.rowLight = new Float32Array(this.cellsHigh * this.bands);
    this.seenLight = null;
    this.seenFilms = null;
  }

  // Takes the rock layer's cell kinds (one byte per cell, row-major: 0 water, 1 rock, 2 sand;
  // copied): the cells' slots in the films picture and the grain with the rock's texture are
  // worked out anew, and the next `update` redraws whatever pictures it is given.
  setKinds(kinds) {
    if (kinds.length !== this.cellsWide * this.cellsHigh) {
      throw new Error(`${kinds.length} kinds for a tank of ${this.cellsWide} x ${this.cellsHigh} cells`);
    }
    this.kinds = Uint8Array.from(kinds);
    // per cell, its slot in the films picture (-1 for water)
    this.slotOfCell = new Int32Array(this.kinds.length);
    let next = 0;
    for (let i = 0; i < this.kinds.length; i++) this.slotOfCell[i] = this.kinds[i] !== WATER ? next++ : -1;
    // per art pixel, the grain factor, for rock times its texture
    const seed = this.seed;
    const grain = this.grainAmount;
    for (let py = 0; py < this.height; py++) {
      for (let px = 0; px < this.width; px++) {
        const rock = this.kinds[Math.floor(py / this.cellPx) * this.cellsWide + Math.floor(px / this.cellPx)] === ROCK;
        this.grain[py * this.width + px] =
          grainFactor(seed, px, py, grain) * (rock ? rockFactor(seed, px, py, this.texture) : 1);
      }
    }
    this.seenLight = null;
    this.seenFilms = null;
  }

  // Redraws `pixels` from a light picture (16 bytes per cell) and a films picture (16 bytes
  // per slot), both inflated. Does nothing when given the same two arrays as last time, unless
  // new kinds came between.
  update(light, films) {
    if (light === this.seenLight && films === this.seenFilms) return;
    this.seenLight = light;
    this.seenFilms = films;
    const nb = this.bands;
    const cw = this.cellsWide;
    const spectrum = this.spectrum;
    const refl = this.reflectance;
    const lin = this.linear;
    const rowLight = this.rowLight;
    const scatter = this.scatter;
    for (let y = 0; y < this.cellsHigh; y++) {
      const row = y * nb;
      let lit = false;
      for (let b = 0; b < nb; b++) rowLight[row + b] = 0;
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        if (this.kinds[c] !== WATER) continue;
        for (let b = 0; b < nb; b++) {
          const v = light[c * nb + b];
          if (v > rowLight[row + b]) {
            rowLight[row + b] = v;
            lit = true;
          }
        }
      }
      if (!lit && y > 0) for (let b = 0; b < nb; b++) rowLight[row + b] = rowLight[row - nb + b];
    }
    for (let y = 0; y < this.cellsHigh; y++) {
      const row = y * nb;
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        const kind = this.kinds[c];
        // whether this cell gets any light at all
        let any = false;
        for (let b = 0; b < nb; b++) {
          const own = light[c * nb + b];
          // Water: the back pane under the row's light (its reflectance holds the scatter
          // share). Sand: a front face. Neither is simulated light.
          const v = kind === WATER ? rowLight[row + b] : kind === SAND ? Math.max(own, scatter * rowLight[row + b]) : own;
          spectrum[b] = v;
          if (v !== 0) any = true;
        }
        if (!any) {
          lin[0] = lin[1] = lin[2] = 0;
          this.paint(x, y, lin, false);
        } else if (kind === WATER) {
          this.converter.shown(spectrum, this.backPane, lin, 0);
          this.paint(x, y, lin, false);
        } else {
          const own = kind === ROCK ? REFLECTANCE.rock : REFLECTANCE.sand;
          const at = this.slotOfCell[c] * nb;
          for (let b = 0; b < nb; b++) {
            const t = films[at + b] / 255;
            refl[b] = own[b] * t * t;
          }
          this.converter.shown(spectrum, refl, lin, 0);
          this.paint(x, y, lin, true);
        }
      }
    }
  }

  // Writes the art pixels of cell (x, y) from linear R, G, B (0 to 1), with grain or not.
  paint(x, y, lin, grained) {
    const w = this.width;
    const cp = this.cellPx;
    for (let j = 0; j < cp; j++) {
      const py = cp * y + j;
      for (let i = 0; i < cp; i++) {
        const p = py * w + cp * x + i;
        linearToBytes(lin, grained ? this.grain[p] : 1, this.pixels, p * 4);
      }
    }
  }
}

// The lamp above the tank, one colour per channel.
//
// A channel's light at the water surface, in the units of a light byte (255 = the full lamp's
// flux in that band, hello's `band_full_umol`), written per band into `out`: `level` (0 to 1,
// a frame's `lamp`) times the channel's own flux in the band (`max_umol × spectrum[b]`, as
// `/api/equipment` gives them) over the full lamp's. All channels at level 1 add up to 255 in
// every band. A band the full lamp has no light in gets 0.
export function channelLight(channel, level, bandFullUmol, out) {
  for (let b = 0; b < out.length; b++) {
    const full = bandFullUmol[b];
    out[b] = full > 0 ? (255 * level * channel.max_umol * channel.spectrum[b]) / full : 0;
  }
}

// Reflectance 1 in each of the 16 bands: a perfect white.
const WHITE = new Float64Array(16).fill(1);

// The screen colour of each lamp channel at its current level: R, G, B per channel, in the
// order of `channels`. Each is what `converter` (the scene's own, so the same adaptation and
// exposure as the tank) gives a perfect white (reflectance 1 in every band) under that
// channel's light alone: the lamp is shown as bright as its light on white, no brighter, and
// is black when the channel is off. Null when `levels` do not fit `channels`.
export function lampColours(converter, channels, levels, bandFullUmol) {
  if (!levels || levels.length !== channels.length) return null;
  const out = new Uint8ClampedArray(3 * channels.length);
  const spectrum = new Float64Array(bandFullUmol.length);
  const rgb = new Uint8ClampedArray(4);
  for (let c = 0; c < channels.length; c++) {
    channelLight(channels[c], levels[c], bandFullUmol, spectrum);
    converter.toRgb(spectrum, WHITE, rgb, 0);
    out.set(rgb.subarray(0, 3), 3 * c);
  }
  return out;
}

// The lamp's channels out of the answer to `GET /api/equipment`, or null when the answer is
// not what the lamp's colours can be worked out from: `count` channels (as many as hello's
// `lamp_channels`), each with a `spectrum` of one finite number per band and a finite
// `max_umol`.
export function lampChannelsOf(equipment, count) {
  const channels = equipment && equipment.lamp && equipment.lamp.channels;
  if (!Array.isArray(channels) || channels.length !== count) return null;
  for (const c of channels) {
    if (!c || !Number.isFinite(c.max_umol)) return null;
    if (!Array.isArray(c.spectrum) || c.spectrum.length !== WHITE.length) return null;
    if (!c.spectrum.every((v) => typeof v === "number" && Number.isFinite(v))) return null;
  }
  return channels;
}

// Seconds to wait before the lamp's channels are asked for again after the first failure
// (LAMP_RETRY_S), doubling with each further one up to LAMP_RETRY_LONGEST_S. Source: display
// choice; the server allows a client a few questions a second and says "try again in a
// second", the page asks far less often than it might.
export const LAMP_RETRY_S = 5;
export const LAMP_RETRY_LONGEST_S = 60;

// The wait after the `failures`-th failure in a row (1 for the first): 5, 10, 20, 40, 60, 60 ...
export function lampRetryS(failures) {
  const n = failures >= 1 ? Math.floor(failures) : 1;
  return n > 10 ? LAMP_RETRY_LONGEST_S : Math.min(LAMP_RETRY_S * 2 ** (n - 1), LAMP_RETRY_LONGEST_S);
}
