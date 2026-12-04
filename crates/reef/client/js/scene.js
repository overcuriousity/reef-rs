// The lit picture of the tank in art pixels (pure: no DOM). One cell is 2 × 2 art pixels.
//
// A cell's incoming light is the light picture's own value for that cell, for water, rock and
// sand alike: the simulation lights rock surfaces and sand films itself, so the view computes
// no light of its own. One exception, for the picture only (the simulation's films do not
// grow by it): a sand cell the light picture leaves dark (all 16 bytes 0; the simulation does
// not light sand with no water beside or above it) is drawn with the light of the nearest lit
// cell above it in its column, of any kind (water, rock or sand), times
// exp(-d / scatter_reach), d in cells, so the bed seen through the glass is not a black band.
// The cells in between need not be lit, nor sand. A dark sand cell with no lit cell above it
// stays dark; rock and water are never filled in.
//
// A pixel: water shows the back pane (REFLECTANCE.backWall) under the cell's light times
// `scatter`: the pane is a face lit from the side, like a rock's front face, and gets the
// simulation's share for such a face, not the water's full downward light. Rock and sand show
// their reflectance times the film's transmission squared (the light passes the film twice),
// times a grain factor per art pixel, 1 + GRAIN * (hash(seed, px, py) - 0.5) * 2, with hash a
// fixed integer hash of the tank's seed and the pixel.
//
// The colour of a cell is worked out once (colour.js, steps 1 to 8); the grain then scales
// the cell's linear colour per art pixel, and a table gives the sRGB byte. (For a colour
// brighter than the screen, which colour.js has already scaled down, the grain is applied
// to the scaled colour; such colours need more light than the full lamp on white.)
// `update` allocates nothing.

import { makeConverter, srgbByte } from "./colour.js";
import { REFLECTANCE, GRAIN } from "./palette.js";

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

export class Scene {
  // `options.adaptation`: the degree of the eye's adaptation to the lamp (colour.js); the
  // palette's ADAPTATION when not given.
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
    // per art pixel, the grain factor
    const seed = Number(hello.cfg.seed);
    this.grain = new Float32Array(this.width * this.height);
    for (let py = 0; py < this.height; py++) {
      for (let px = 0; px < this.width; px++) {
        this.grain[py * this.width + px] = 1 + GRAIN * (hash01(seed, px, py) - 0.5) * 2;
      }
    }
    // reused by update
    this.spectrum = new Float64Array(this.bands);
    this.reflectance = new Float64Array(this.bands);
    this.linear = new Float64Array(4);
    this.litCell = new Int32Array(this.cellsWide);
    this.litRow = new Int32Array(this.cellsWide);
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
    const litCell = this.litCell;
    const litRow = this.litRow;
    litCell.fill(-1);
    for (let y = 0; y < this.cellsHigh; y++) {
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        const kind = this.kinds[c];
        // where this cell's light comes from, and how much of it
        let from = c;
        let share = 1;
        let lit = false;
        for (let b = 0; b < nb; b++) {
          if (light[c * nb + b] !== 0) {
            lit = true;
            break;
          }
        }
        if (lit) {
          litCell[x] = c;
          litRow[x] = y;
        } else if (kind === SAND && litCell[x] >= 0 && this.reach > 0) {
          from = litCell[x];
          share = Math.exp(-(y - litRow[x]) / this.reach);
        }
        for (let b = 0; b < nb; b++) spectrum[b] = light[from * nb + b] * share;
        if (kind === WATER) {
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
