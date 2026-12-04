// The lit picture of the tank in art pixels (pure: no DOM). One cell is 2 × 2 art pixels.
//
// A cell's incoming light is the light picture's own value for that cell, for water, rock and
// sand alike: the simulation lights rock surfaces and sand films itself, so the view computes
// no light of its own. One exception, for the picture only (the simulation's films do not
// grow by it): a sand cell the light picture leaves dark (all 16 bytes 0; the simulation does
// not light sand with no water beside or above it) is filled in, so the bed seen through the
// glass is not a black band:
// - Each column has a source for its dark sand: going up from the cell through dark sand, the
//   first cell that is lit (of any kind) or not sand. If that cell is lit it is the source,
//   at a distance d (cells) above; if it is dark rock or water, the column has no source.
// - The dark sand cell takes the mean, over the columns within BED_FILL_HALF_WIDTH either side
//   (those inside the tank), of each column's source light times exp(-d / scatter_reach), d
//   that column's distance from its source. A column with no source counts as dark in the
//   mean, so a bed under a dark cave is dimmer than its lit neighbours but not black, and
//   where no column nearby has a source the sand stays dark.
// Sand that is lit in the light picture, rock and water are never filled in.
//
// A pixel: water shows the back pane (REFLECTANCE.backWall) under the cell's light times
// `scatter`: the pane is a face lit from the side, like a rock's front face, and gets the
// simulation's share for such a face, not the water's full downward light. Rock and sand show
// their reflectance times the film's transmission squared (the light passes the film twice),
// times a grain factor per art pixel, 1 + GRAIN * (hash(seed, px, py) - 0.5) * 2, with hash a
// fixed integer hash of the tank's seed and the pixel. Rock has a texture besides
// (`rockFactor`, a display choice: palette.js): a factor per art pixel that varies smoothly
// over several pixels and drops in pits, fixed per tank by its seed like the grain. Both are
// worked out once per scene and scale the reflectance only: no light, no colour of their own.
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
import { REFLECTANCE, GRAIN, BED_FILL_HALF_WIDTH, ROCK_TEXTURE, ROCK_PIT, ROCK_PIT_BELOW } from "./palette.js";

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
    this.width = 2 * hello.width;
    this.height = 2 * hello.height;
    this.bands = hello.band_centres_nm.length;
    this.kinds = Uint8Array.from(hello.kinds);
    this.reach = hello.scatter_reach;
    this.converter = makeConverter(hello.band_centres_nm, hello.band_full_umol, options.adaptation);
    this.backPane = Float64Array.from(REFLECTANCE.backWall, (r) => r * hello.scatter);
    this.pixels = new Uint8ClampedArray(this.width * this.height * 4);
    for (let i = 3; i < this.pixels.length; i += 4) this.pixels[i] = 255;
    // per cell, its slot in the films picture (-1 for water)
    this.slotOfCell = new Int32Array(this.kinds.length);
    let next = 0;
    for (let i = 0; i < this.kinds.length; i++) this.slotOfCell[i] = this.kinds[i] !== WATER ? next++ : -1;
    // per art pixel, the grain factor, for rock times its texture
    const seed = Number(hello.cfg.seed);
    const grain = options.grain ?? GRAIN;
    const texture = options.rockTexture ?? ROCK_TEXTURE;
    this.grain = new Float32Array(this.width * this.height);
    for (let py = 0; py < this.height; py++) {
      for (let px = 0; px < this.width; px++) {
        const rock = this.kinds[(py >> 1) * this.cellsWide + (px >> 1)] === ROCK;
        this.grain[py * this.width + px] =
          (1 + grain * (hash01(seed, px, py) - 0.5) * 2) * (rock ? rockFactor(seed, px, py, texture) : 1);
      }
    }
    // reused by update
    this.spectrum = new Float64Array(this.bands);
    this.reflectance = new Float64Array(this.bands);
    this.linear = new Float64Array(4);
    // per column, while a row is drawn: the source cell of its dark sand (-1 none) and its row,
    // and whether the column's cell in this row is lit
    this.srcCell = new Int32Array(this.cellsWide);
    this.srcRow = new Int32Array(this.cellsWide);
    this.lit = new Uint8Array(this.cellsWide);
    // exp(-d / scatter_reach) for d = 0 .. height
    this.fade = new Float64Array(this.cellsHigh + 1);
    for (let d = 0; d <= this.cellsHigh; d++) this.fade[d] = this.reach > 0 ? Math.exp(-d / this.reach) : 0;
    this.seenLight = null;
    this.seenFilms = null;
  }

  // Redraws `pixels` from a light picture (16 bytes per cell) and a films picture (16 bytes
  // per slot), both inflated. Does nothing when given the same two arrays as last time.
  update(light, films) {
    if (light === this.seenLight && films === this.seenFilms) return;
    this.seenLight = light;
    this.seenFilms = films;
    const nb = this.bands;
    const cw = this.cellsWide;
    const spectrum = this.spectrum;
    const refl = this.reflectance;
    const lin = this.linear;
    const srcCell = this.srcCell;
    const srcRow = this.srcRow;
    const lit = this.lit;
    const fade = this.fade;
    srcCell.fill(-1);
    for (let y = 0; y < this.cellsHigh; y++) {
      // the sources of this row's dark sand, column by column
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        let on = 0;
        for (let b = 0; b < nb; b++) {
          if (light[c * nb + b] !== 0) {
            on = 1;
            break;
          }
        }
        lit[x] = on;
        if (on) {
          srcCell[x] = c;
          srcRow[x] = y;
        } else if (this.kinds[c] !== SAND) {
          srcCell[x] = -1;
        }
      }
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        const kind = this.kinds[c];
        // whether this cell gets any light at all
        let any = lit[x] === 1;
        if (kind === SAND && !lit[x]) {
          // The picture-only fill: the mean over the window; columns without a source add
          // nothing. What it gives is not simulated light: the lens and the inspector (later
          // tasks) must read the light picture, never these pixels.
          spectrum.fill(0);
          const from = x - BED_FILL_HALF_WIDTH > 0 ? x - BED_FILL_HALF_WIDTH : 0;
          const to = x + BED_FILL_HALF_WIDTH < cw - 1 ? x + BED_FILL_HALF_WIDTH : cw - 1;
          for (let j = from; j <= to; j++) {
            if (srcCell[j] < 0) continue;
            any = true;
            const f = fade[y - srcRow[j]];
            const at = srcCell[j] * nb;
            for (let b = 0; b < nb; b++) spectrum[b] += light[at + b] * f;
          }
          const n = to - from + 1;
          for (let b = 0; b < nb; b++) spectrum[b] /= n;
        } else {
          for (let b = 0; b < nb; b++) spectrum[b] = light[c * nb + b];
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

  // Writes the 2 × 2 art pixels of cell (x, y) from linear R, G, B (0 to 1), with grain or not.
  paint(x, y, lin, grained) {
    const w = this.width;
    const top = CURVE_STEPS - 1;
    for (let j = 0; j < 2; j++) {
      const py = 2 * y + j;
      for (let i = 0; i < 2; i++) {
        const p = py * w + 2 * x + i;
        const g = grained ? this.grain[p] : 1;
        let r = lin[0] * g;
        let gr = lin[1] * g;
        let bl = lin[2] * g;
        const high = r > gr ? (r > bl ? r : bl) : gr > bl ? gr : bl;
        if (high > 1) {
          r /= high;
          gr /= high;
          bl /= high;
        }
        const at = p * 4;
        this.pixels[at] = CURVE[(r * top + 0.5) | 0];
        this.pixels[at + 1] = CURVE[(gr * top + 0.5) | 0];
        this.pixels[at + 2] = CURVE[(bl * top + 0.5) | 0];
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
