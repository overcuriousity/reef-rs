// The lit picture of the tank in art pixels (pure: no DOM): a box seen through its front glass,
// with the sand bed and the rock in it (master spec, section 10, "The picture of stage 2").
//
// The picture is the front glass: `width` × `height` art pixels of 1.5 mm, as many as the tank
// has (one cell of 6 mm is 4 × 4 of them). Behind the glass everything is drawn smaller toward
// the eye's point (projection.js). Back to front:
// - The box: the back wall at depth 1, the side glass and the underside of the water surface
//   (the surface band) running back to it.
// - The sand bed's top, from the back wall forward to the rock's depth.
// - The rock, one body at DEPTH.rock: its outline and its shape are worked out from the rock
//   layer's cells (body.js) when the kinds change, not on every picture.
// - The bed's top from the rock's depth to the front glass, and at the front glass the cut: a
//   plain face of sand as high as the bed, with grain and nothing inside.
// Each art pixel holds the front-most of these; `face`, `depth`, `faceAt` and `depthAt` say
// which and how deep, for whoever draws in front of or behind it.
//
// Light. Everything is lit by the simulated light picture, never by a light of its own; the
// colours are the converter's (colour.js) as before:
// - `rowLight[y]`, per band: the unshadowed light of tank row y, the largest value any water
//   cell of the row has in the light picture; a row with no lit water takes the value of the
//   row above, with no further fall-off; above the first lit row it is 0.
// - The back wall shows the back pane (REFLECTANCE.backWall) under `scatter × rowLight` of the
//   tank row it stands at, with the water's own light in front of it (palette.js: WATER_VEIL,
//   which the haze mixes in too), the side glass SIDE_GLASS times that, the surface band
//   SURFACE_SHOWS of the top row's unshadowed light. A hole in the rock shows what is behind.
// - The cut is sand under CUT_SHOWS × rowLight of its own row (palette.js). The bed's top is
//   one surface lit from above by the bed's own light: in front of the rock the front layer's top sand cell of its column (the
//   unshadowed light of the row above it, through that cell's film), from the rock back the
//   rock layer's (per band the larger of that cell's own light and the front share, through
//   that cell's film; a column whose bed lies under rock takes its neighbours' light), the two
//   blended around the layers' border, smoothed along the tank (BED_SMOOTH_CELLS) and between
//   column centres, so neither a cell edge nor a layer border shows. The top rises toward the
//   back by BED_RISE_PX at the back wall (picture only).
// - The rock: at each art pixel the light and the film of the rock cells around are taken
//   smoothly between cell centres (body.js: sampleCells), the reflectance REFLECTANCE.rock is
//   tinted by the film squared (the light passes it twice), the converter gives the colour,
//   and the rock's shade (rockform.js: its form lit by a key light, occluded and self-shaded,
//   averaging 1 over ROCK_SHADE_WINDOW cells, drawn in ROCK_STEPS dithered levels; its holes
//   dark, holes.js) scales it.
//   The rock's brightness and colour stay the simulation's at the scale of that window.
// - The seam of rock and sand (`seam`): a contact shadow on the sand beside the rock and on the
//   rock just above the sand, and at the rock's foot sand in its low places (the sand's
//   reflectance under the rock's light), so that the rock sits in the bed and its outline does
//   not end in one hard line there (CONTACT_SHADOW, SAND_BLEND_PX).
// - Grain: rock and sand take a factor per art pixel, 1 + GRAIN × (hash − ½) × 2, seeded by
//   the tank's seed.
// - The lamp's level (`lampLevel`: the largest of `rowLight` over 255) and colour (`lampLin`:
//   the converter's colour of white under the brightest row's light, its largest channel 1)
//   are kept for the light shafts, which the view draws over the picture (shafts.js).
// - Haze: each art pixel at depth d is mixed toward the back pane's colour of its picture row
//   by HAZE × d, on the sRGB bytes (`hazed`, one rule for everything drawn in the tank).
// This is picture only: films do not grow by what is drawn here; the layers and the inspector
// read the light picture, never these pixels or `rowLight`. With no light everything is black.
// The coral scene (coralscene.js) lights the front layer's sand and rock by the same front
// share, from this `rowLight`.
//
// The light picture comes with its gain (protocol 6: `light_gain`): the bytes are the light
// times the gain, and the scene divides it out, so a dim picture keeps its finer steps.
// `update` allocates nothing of the picture's size and does not change the pictures it is
// given.

import { makeConverter, srgbByte } from "./colour.js";
import { REFLECTANCE, GRAIN, LIP_HIGHLIGHT, LIP_SHADE, ROCK_SHADE_WINDOW, ROCK_STEPS, ROCK_DITHER, CONTACT_SHADOW, CONTACT_PX, CONTACT_DEPTH, SAND_BLEND_PX, SAND_BLEND_SOFT, ROCK_TEXTURE, ROCK_PIT, ROCK_PIT_BELOW, HAZE, SIDE_GLASS, SURFACE_SHOWS, CUT_SHOWS, WATER_VEIL, WATER_ABSORPTION, BED_BACK_FROM, BED_BACK_FADE, BED_RISE_PX } from "./palette.js";
import { BACK_SCALE, EYE_Y, DEPTH, FRONT_TO, layerSize, unproject } from "./projection.js";
import { bodyOf, sampleCells } from "./body.js";
import { carve } from "./holes.js";
import { formOf } from "./rockform.js";
import { castShadow, faceGrain, rippleShade, sandGrain, steppedRipple } from "./sandform.js";
import { lifted, nightReflect, ungained } from "./night.js";

// An art pixel is 1.5 mm of the tank; hello's `cell_mm` gives the cell's size.
const ART_PX_MM = 1.5;
const WATER = 0;
const ROCK = 1;
const SAND = 2;

// What an art pixel shows (`Scene.face`): the back wall, the side glass, the surface band, the
// bed's top, the cut at the front glass, the rock.
export const FACE = Object.freeze({ back: 0, side: 1, surface: 2, bed: 3, cut: 4, rock: 5 });
const FACE_NAME = ["water", "water", "water", "bed", "bed", "rockface"];

// The bed's top in front of the rock (the front layer, to FRONT_TO of the depth) is lit by the
// front layer's top sand cells, the rock's from there on by the rock layer's: each the bed's own
// simulated light. Along the tank the light is smoothed by a Gaussian of BED_SMOOTH_CELLS
// cells (its standard deviation); between BED_FRONT_TO and BED_ROCK_FROM of the depth, around
// the layers' border, one passes smoothly into the other (a smoothstep). Smoothing spreads
// the light and keeps its mean, so the bed's brightness stays the simulation's. With no front
// layer known, the bed in front of the rock takes the rock layer's sand smoothed by
// BED_WIDE_CELLS cells, where the rock's shadows on the slice no longer fall.
// (Until 2026-12-08 the whole bed's top showed the rock layer's sand, so the sand in front of
// the rock looked shaded by it; the owner: the front sand is shaded by nothing.)
const BED_FRONT_TO = 0.2;
const BED_ROCK_FROM = 0.4;
const BED_SMOOTH_CELLS = 1.5;
const BED_WIDE_CELLS = 5;
// Steps of depth from the front glass to the back wall in which the bed's top is laid out.
const BED_STEPS = 256;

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

// The old rock texture's factor on the reflectance at an art pixel: 1 ± `amount`
// (ROCK_TEXTURE) from the two noises, and in the pits (the coarse noise below ROCK_PIT_BELOW)
// lower by the share ROCK_PIT. The scene's rock no longer uses it (its surface is the body's);
// the coral scene's front layer still does.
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

// The bed's height in each column, cells: the run of sand from the bottom up. A column whose
// bottom cell is not sand (rock sunk to the floor) takes the height of its nearest columns that
// have one, blended linearly between them; with none at all the bed is 0 high.
export function bedHeights(kinds, cw, ch) {
  const out = new Float32Array(cw);
  const known = new Int8Array(cw);
  for (let x = 0; x < cw; x++) {
    let n = 0;
    while (n < ch && kinds[(ch - 1 - n) * cw + x] === SAND) n++;
    if (n > 0) {
      out[x] = n;
      known[x] = 1;
    }
  }
  let last = -1;
  for (let x = 0; x <= cw; x++) {
    if (x < cw && !known[x]) continue;
    // columns last+1 .. x-1 have no bed of their own
    for (let i = last + 1; i < x; i++) {
      if (last < 0 && x >= cw) out[i] = 0;
      else if (last < 0) out[i] = out[x];
      else if (x >= cw) out[i] = out[last];
      else out[i] = out[last] + ((out[x] - out[last]) * (i - last)) / (x - last);
    }
    last = x;
  }
  return out;
}

// Whether two byte arrays hold the same bytes.
function sameBytes(a, b) {
  if (a === b) return true;
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

// Whether `x` is a picture of kinds (anything with a length) rather than options.
const isKinds = (x) => x != null && typeof x === "object" && typeof x.length === "number";

export class Scene {
  // `kinds`: the rock layer's cell kinds (see setKinds); left out (or null), every cell is
  // water until `setKinds`. The options may come in its place (`new Scene(hello, options)`).
  // `options.adaptation`: the degree of the eye's adaptation to the lamp (colour.js); the
  // palette's ADAPTATION when not given. `options.exposure`: the palette's EXPOSURE when not
  // given (tests whose light is the full reference lamp pin the exposure they were made for). `options.grain`: the grain, GRAIN when not given (0
  // in tests that compare light levels). `options.haze`: HAZE
  // when not given. `options.shading`: how much of the body's shade the rock shows, 0 (flat)
  // to 1 (all, the default). `options.seam`: false leaves out the seam of rock and sand (for
  // tests that compare light levels). `options.rockTexture` is accepted and not used.
  // `options.cast`, `options.ripples`, `options.lip`, `options.face`: false leaves out the rock's
  // cast shadow, the bed's ripples, the lip and the face's grain and darkening (sandform.js; for
  // tests that compare light levels).
  constructor(hello, kinds = null, options = {}) {
    if (!isKinds(kinds) && kinds !== null) {
      options = kinds ?? {};
      kinds = null;
    }
    this.holes = hello.holes ?? [];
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
    this.converter = makeConverter(hello.band_centres_nm, hello.band_full_umol, options.adaptation, options.exposure);
    // the back pane under the front share, and the water's own light in front of it
    const pathM = 2 * ((hello.cfg && Number(hello.cfg.depth_m)) || 0.65);
    this.backPane = Float64Array.from(REFLECTANCE.backWall, (r, b) => r * hello.scatter + WATER_VEIL * Math.exp(-(WATER_ABSORPTION[b] ?? 0) * pathM));
    this.sideGlass = Float64Array.from(this.backPane, (r) => r * SIDE_GLASS);
    this.surface = new Float64Array(this.bands).fill(SURFACE_SHOWS);
    // the night lift (night.js): its weight now, and each fixed surface's colour for its floor
    this.weight = 0;
    this.seenWeight = 0;
    this.nightRefl = null;
    this.white = new Float64Array(this.bands).fill(1);
    this.pixels = new Uint8ClampedArray(this.width * this.height * 4);
    for (let i = 3; i < this.pixels.length; i += 4) this.pixels[i] = 255;
    this.seed = Number(hello.cfg.seed);
    this.grainAmount = options.grain ?? GRAIN;
    this.haze = options.haze ?? HAZE;
    this.shading = options.shading ?? 1;
    this.seamOn = options.seam ?? true;
    this.castOnBed = options.cast ?? true;
    this.ripples = options.ripples ?? true;
    this.lipOn = options.lip ?? true;
    this.faceOn = options.face ?? true;
    // the tank's depth, front glass to back glass, in art pixels
    this.depthPx = ((hello.cfg && Number(hello.cfg.depth_m)) || 0.65) * 1000 / ART_PX_MM;
    const n = this.width * this.height;
    const cells = this.cellsWide * this.cellsHigh;
    // per art pixel: what it shows (FACE), how deep (0 front glass, 1 back wall), the tank's
    // y (art pixels) whose row lights it, the tank's x (bed: for its column), the rock body's
    // pixel (rock only, else -1), and its factor on the colour (grain, on rock and sand times
    // the contact shadow; the rock's shade is applied in paint, as the sand on it has none)
    this.face = new Uint8Array(n);
    this.depth = new Float64Array(n);
    this.litY = new Float32Array(n);
    this.litX = new Float32Array(n);
    this.rockAt = new Int32Array(n);
    this.factor = new Float32Array(n);
    // per art pixel of rock, the share of sand that lies on it at the rock's foot (0 to 1)
    this.sandOn = new Float32Array(n);
    // per art pixel, the rock layer's cell drawn there (y * cellsWide + x), -1 for none: what
    // the layer overlay, the hover and the inspector show (see cellMap)
    this.cellIndexAt = new Int32Array(n);
    // per art pixel of the bed drawn in front of the rock (its top nearer than FRONT_TO, and the
    // cut), the front layer's cell drawn there, -1 elsewhere: what the layer overlay shows there
    this.frontIndexAt = new Int32Array(n);
    this.grain = new Float32Array(n);
    for (let py = 0; py < this.height; py++) {
      for (let px = 0; px < this.width; px++) this.grain[py * this.width + px] = grainFactor(this.seed, px, py, this.grainAmount);
    }
    // reused by update
    this.cellLight = new Float32Array(cells * this.bands);
    this.cellFilm = new Float32Array(cells * this.bands);
    this.spectrum = new Float64Array(this.bands);
    this.reflectance = new Float64Array(this.bands);
    this.sampled = new Float64Array(this.bands);
    this.linear = new Float64Array(4);
    this.lin2 = new Float64Array(4);
    // per row and band, the unshadowed light of the row (see the header)
    this.rowLight = new Float32Array(this.cellsHigh * this.bands);
    // per tank row, linear R, G, B: the back pane, the side glass, sand under the front share
    this.rowPane = new Float64Array(this.cellsHigh * 3);
    this.rowSide = new Float64Array(this.cellsHigh * 3);
    this.rowSand = new Float64Array(this.cellsHigh * 3);
    // per column, linear R, G, B of the rock layer's top sand cell, lit and filmed
    this.columnSand = new Float64Array(this.cellsWide * 3);
    // per column, linear R, G, B of the front layer's top sand cell, lit and filmed
    this.columnFront = new Float64Array(this.cellsWide * 3);
    this.frontKnown = new Uint8Array(this.cellsWide);
    // per column, linear R, G, B of the bed's top at the front glass and from the rock layer
    // back, smoothed along the tank
    this.bedFront = new Float64Array(this.cellsWide * 3);
    this.bedBack = new Float64Array(this.cellsWide * 3);
    this.bedKnown = new Uint8Array(this.cellsWide);
    this.bedKernel = gaussianKernel(BED_SMOOTH_CELLS);
    this.bedWideKernel = gaussianKernel(BED_WIDE_CELLS);
    // per picture row, the back pane's colour as bytes (the haze's target)
    this.paneBytes = new Float64Array(this.height * 3);
    this.bytes = new Uint8ClampedArray(4);
    this.surfaceLin = new Float64Array(4);
    this.lampLin = new Float64Array(4);
    this.lampLevel = 0;
    this.seenLight = null;
    this.seenFilms = null;
    this.seenGain = 1;
    this.setKinds(kinds ?? new Uint8Array(cells));
  }

  // Takes the rock layer's cell kinds (one byte per cell, row-major: 0 water, 1 rock, 2 sand;
  // copied) and, where given, the front layer's (the bed's height is taken from them; else from
  // the rock layer's sand). The rock's body, the bed and the box are laid out anew, and the
  // next `update` redraws whatever pictures it is given.
  setKinds(kinds, frontKinds = null) {
    const cw = this.cellsWide;
    const ch = this.cellsHigh;
    if (kinds.length !== cw * ch) {
      throw new Error(`${kinds.length} kinds for a tank of ${cw} x ${ch} cells`);
    }
    if (frontKinds && frontKinds.length !== cw * ch) {
      throw new Error(`${frontKinds.length} front kinds for a tank of ${cw} x ${ch} cells`);
    }
    this.kinds = Uint8Array.from(kinds);
    // per cell, its slot in the films picture (-1 for water)
    this.slotOfCell = new Int32Array(this.kinds.length);
    let next = 0;
    for (let i = 0; i < this.kinds.length; i++) this.slotOfCell[i] = this.kinds[i] !== WATER ? next++ : -1;
    // the front layer's: its slots follow the rock layer's in the films picture
    this.frontKinds = frontKinds ? Uint8Array.from(frontKinds) : null;
    this.frontSlotOfCell = new Int32Array(this.kinds.length).fill(-1);
    // per column, the front layer's top sand cell's row (-1: none, or no front layer known)
    this.frontTop = new Int32Array(cw).fill(-1);
    if (this.frontKinds) {
      for (let i = 0; i < this.frontKinds.length; i++) if (this.frontKinds[i] !== WATER) this.frontSlotOfCell[i] = next++;
      for (let x = 0; x < cw; x++) {
        for (let y = ch - 1; y >= 0 && this.frontKinds[y * cw + x] === SAND; y--) this.frontTop[x] = y;
      }
    }
    this.rockMask = Uint8Array.from(this.kinds, (k) => (k === ROCK ? 1 : 0));
    // per column, the rock layer's top sand cell's row (-1: none)
    this.topSand = new Int32Array(cw).fill(-1);
    for (let x = 0; x < cw; x++) {
      for (let y = ch - 1; y >= 0 && this.kinds[y * cw + x] === SAND; y--) this.topSand[x] = y;
    }
    this.bedCells = bedHeights(frontKinds ?? this.kinds, cw, ch);
    const seed = Math.abs(Math.floor(this.seed)) % 2147483647;
    this.rockPxPerCell = this.cellPx * (1 - (1 - BACK_SCALE) * DEPTH.rock);
    // the body and its form depend on the rock alone: a change of the sand or the front layer
    // (the bed's heights) keeps them, so it costs only the layout
    if (!this.rockBody || !sameBytes(this.rockMask, this.formedMask)) {
      this.rockBody = bodyOf(this.rockMask, cw, ch, this.rockPxPerCell, { seed, below: 1 });
      const form = formOf(this.rockBody, {
        seed, pxPerCell: this.rockPxPerCell, window: ROCK_SHADE_WINDOW, steps: ROCK_DITHER ? ROCK_STEPS : 0, strength: this.shading,
      });
      this.rockShade = form.shade;
      this.rockHeight = form.height;
      this.rockKey = form.key;
      // per pixel of the rock, the hole it lies in (holes.js)
      this.holeAt = carve(this.rockShade, this.rockBody, this.holes, this.rockPxPerCell);
      this.formedMask = this.rockMask;
      this.forms = (this.forms || 0) + 1;
    }
    this.rockLayer = layerSize(this.width, this.height, DEPTH.rock);
    this.layOut();
    this.seenLight = null;
    this.seenFilms = null;
  }

  // The bed's top at the tank's x (art pixels from the left end) and the depth share `d` (0 at
  // the front glass), the tank's y in art pixels: the columns' heights blended linearly between
  // their centres, risen by BED_RISE_PX × d toward the back (picture only).
  bedY(x, d = 0) {
    const cw = this.cellsWide;
    const f = x / this.cellPx - 0.5;
    let i = Math.floor(f);
    let t = f - i;
    if (i < 0) {
      i = 0;
      t = 0;
    } else if (i >= cw - 1) {
      i = cw - 1;
      t = 0;
    }
    const h = t === 0 ? this.bedCells[i] : this.bedCells[i] * (1 - t) + this.bedCells[i + 1] * t;
    return this.height - h * this.cellPx - BED_RISE_PX * d;
  }

  // The picture's y of the bed's top at the front glass in picture column `px` (art pixels,
  // fractional): the simulation's bed height, blended between column centres.
  bedTopAt(px) {
    return this.bedY(px + 0.5);
  }

  // What the front-most thing drawn at the art pixel (px, py) is: "bed" (its top or the cut),
  // "rockface" or "water" (the box seen through the water); null outside the picture.
  faceAt(px, py) {
    const x = Math.floor(px);
    const y = Math.floor(py);
    if (!(x >= 0 && x < this.width && y >= 0 && y < this.height)) return null;
    return FACE_NAME[this.face[y * this.width + x]];
  }

  // The depth (0 front glass to 1 back wall) of what is drawn at the art pixel (px, py); null
  // outside the picture.
  depthAt(px, py) {
    const x = Math.floor(px);
    const y = Math.floor(py);
    if (!(x >= 0 && x < this.width && y >= 0 && y < this.height)) return null;
    return this.depth[y * this.width + x];
  }

  // Lays out, per art pixel, what is seen: front to back, the cut and the bed's top in front
  // of the rock, the rock, the bed's top behind it, then the box.
  layOut() {
    const w = this.width;
    const h = this.height;
    const cx = w / 2;
    const face = this.face;
    const depth = this.depth;
    const litY = this.litY;
    const litX = this.litX;
    const factor = this.factor;
    const covered = new Uint8Array(w * h);
    this.rockAt.fill(-1);
    const put = (p, f, d, y, x, g) => {
      covered[p] = 1;
      face[p] = f;
      depth[p] = d;
      litY[p] = y;
      litX[p] = x;
      factor[p] = g;
    };
    // The bed's top from depth step `from` (exclusive) to `to` (inclusive) in column px: rows
    // from the top at that depth down to the highest row covered so far, where nothing nearer
    // covers them. Returns the new highest covered row.
    const sweep = (px, from, to, top) => {
      for (let j = from + 1; j <= to; j++) {
        const d = j / BED_STEPS;
        const k = 1 - (1 - BACK_SCALE) * d;
        const x = cx + (px + 0.5 - cx) / k;
        if (!(x >= 0 && x < w)) continue;
        const y = this.bedY(x, d);
        const r = Math.min(h, Math.max(0, Math.ceil(EYE_Y + (y - EYE_Y) * k - 0.5)));
        for (let row = r; row < top; row++) {
          const p = row * w + px;
          if (!covered[p]) put(p, FACE.bed, d, y, x, this.bedFactor(px, row, x, d));
        }
        if (r < top) top = r;
      }
      return top;
    };
    const rockStep = Math.round(DEPTH.rock * BED_STEPS);
    const tops = new Int32Array(w);
    for (let px = 0; px < w; px++) {
      // the cut at the front glass
      const start = Math.min(h, Math.max(0, Math.ceil(this.bedY(px + 0.5) - 0.5)));
      for (let row = start; row < h; row++) {
        const p = row * w + px;
        put(p, FACE.cut, 0, row + 0.5, px + 0.5,
          this.faceOn ? faceGrain(this.seed, px, row, row - start, h - start, this.grainAmount / GRAIN) : this.grain[p]);
      }
      tops[px] = sweep(px, 0, rockStep - 1, start);
    }
    // the rock
    const body = this.rockBody;
    const L = this.rockLayer;
    for (let by = 0; by < body.h; by++) {
      const py = L.top + by;
      if (py < 0 || py >= h) continue;
      for (let bx = 0; bx < body.w; bx++) {
        const px = L.left + bx;
        const o = by * body.w + bx;
        if (px < 0 || px >= w || !body.inside[o]) continue;
        const p = py * w + px;
        if (covered[p]) continue;
        put(p, FACE.rock, DEPTH.rock, 0, 0, this.grain[p]);
        this.rockAt[p] = o;
      }
    }
    // the bed's top behind the rock
    for (let px = 0; px < w; px++) sweep(px, rockStep - 1, BED_STEPS, tops[px]);
    // The box: for each pixel left, the nearest of the side glass, the surface and the floor
    // the eye's ray leaves the tank through, else the back wall.
    for (let py = 0; py < h; py++) {
      const yc = py + 0.5;
      for (let px = 0; px < w; px++) {
        const p = py * w + px;
        if (covered[p]) continue;
        const xc = px + 0.5;
        let k = BACK_SCALE;
        let f = FACE.back;
        const side = Math.abs(xc - cx) / cx;
        if (side > k) {
          k = side;
          f = FACE.side;
        }
        const up = EYE_Y > 0 && yc < EYE_Y ? (EYE_Y - yc) / EYE_Y : 0;
        if (up > k) {
          k = up;
          f = FACE.surface;
        }
        const down = h > EYE_Y && yc > EYE_Y ? (yc - EYE_Y) / (h - EYE_Y) : 0;
        if (down > k) {
          k = down;
          f = FACE.bed;
        }
        k = Math.min(1, k);
        const d = (1 - k) / (1 - BACK_SCALE);
        const x = cx + (xc - cx) / k;
        const y = f === FACE.surface ? 0 : f === FACE.bed ? h : EYE_Y + (yc - EYE_Y) / k;
        put(p, f, d, y, x, f === FACE.bed ? this.bedFactor(px, py, x, d) : 1);
      }
    }
    // the lip where the bed's top meets the glass: the cut's first row catches the light, the
    // top's last row before it lies in a thin shade; the two only together (where the row above
    // the cut is not the bed's top, there is no lip), so the pair never adds light
    for (let px = 0; px < w && this.lipOn; px++) {
      const start = Math.min(h, Math.max(0, Math.ceil(this.bedY(px + 0.5) - 0.5)));
      if (start >= h || start === 0 || face[(start - 1) * w + px] !== FACE.bed) continue;
      factor[start * w + px] *= LIP_HIGHLIGHT;
      factor[(start - 1) * w + px] *= LIP_SHADE;
    }
    this.seam();
    if (this.castOnBed) {
      const cast = castShadow(this);
      for (let p = 0; p < w * h; p++) this.factor[p] *= cast[p];
    }
    this.cellMap();
  }

  // The factor on the bed's top at the picture's art pixel (px, py), which shows the tank's x
  // (art pixels) at depth `d`: the grains (as strong as `options.grain` against GRAIN), times
  // the ripples (sandform.js).
  bedFactor(px, py, x, d) {
    const g = 1 + (sandGrain(this.seed, px, py, d) - 1) * (this.grainAmount / GRAIN);
    return this.ripples ? g * steppedRipple(rippleShade(this.seed, x, d * this.depthPx), px, py) : g;
  }

  // The front layer's cell each art pixel of the bed in front of the rock draws
  // (`frontIndexAt`): for the bed's top nearer than FRONT_TO, its column's top sand cell; for
  // the cut, the sand cell as many cells below that as the pixel lies below the bed's top.
  // The rock layer's cell each art pixel draws (`cellIndexAt`): for the bed's top, its column's
  // top sand cell; for the cut at the front glass, the sand cell of its column as many cells
  // below the top as the pixel lies below the bed's top there; for the rock, the cell it is
  // drawn from at the rock's depth, or where the rounded outline strays from the cells, the
  // nearest rock cell; for everything else, the cell drawn there at the rock's depth.
  cellMap() {
    const w = this.width, h = this.height, cw = this.cellsWide, ch = this.cellsHigh, cp = this.cellPx;
    const map = this.cellIndexAt;
    const front = this.frontIndexAt;
    front.fill(-1);
    const column = (x) => Math.min(cw - 1, Math.max(0, Math.floor(x / cp)));
    for (let py = 0; py < h; py++) {
      for (let px = 0; px < w; px++) {
        const p = py * w + px;
        const f = this.face[p];
        if (f === FACE.bed || f === FACE.cut) {
          const cx = column(this.litX[p]);
          const ftop = this.frontTop[cx];
          if (ftop >= 0 && (f === FACE.cut || this.depth[p] < FRONT_TO)) {
            const below = f === FACE.cut ? Math.max(0, Math.floor((py + 0.5 - this.bedTopAt(px)) / cp)) : 0;
            front[p] = Math.min(ch - 1, ftop + below) * cw + cx;
          }
          const top = this.topSand[cx];
          if (top < 0) {
            map[p] = -1;
            continue;
          }
          const below = f === FACE.cut ? Math.max(0, Math.floor((py + 0.5 - this.bedTopAt(px)) / cp)) : 0;
          map[p] = Math.min(ch - 1, top + below) * cw + cx;
          continue;
        }
        const [x, y] = unproject(w, px + 0.5, py + 0.5, DEPTH.rock);
        const cx = Math.floor(x / cp), cy = Math.floor(y / cp);
        const inGrid = (i, j) => i >= 0 && j >= 0 && i < cw && j < ch;
        // a rock pixel shows a rock cell, any other pixel a cell that is not rock: where the
        // rounded outline and the cells disagree, the nearest such cell around, by the distance
        // to its centre
        const isRock = f === FACE.rock;
        if (inGrid(cx, cy) && (this.kinds[cy * cw + cx] === ROCK) !== isRock) {
          let best = -1, bestD = Infinity;
          for (let j = cy - 1; j <= cy + 1; j++) for (let i = cx - 1; i <= cx + 1; i++) {
            if (!inGrid(i, j) || (this.kinds[j * cw + i] === ROCK) !== isRock) continue;
            const d = (x / cp - i - 0.5) ** 2 + (y / cp - j - 0.5) ** 2;
            if (d < bestD) { bestD = d; best = j * cw + i; }
          }
          map[p] = best;
          continue;
        }
        if (isRock && !inGrid(cx, cy)) {
          map[p] = -1;
          continue;
        }
        map[p] = inGrid(cx, cy) ? cy * cw + cx : -1;
      }
    }
    // (who keeps something made from the map compares this)
    this.cellMaps = (this.cellMaps || 0) + 1;
  }

  // The rock layer's cell drawn at the art pixel (px, py): `{ x, y }`, or null where none is
  // (outside the picture, or nothing of the rock layer there).
  cellAt(px, py) {
    const x = Math.floor(px), y = Math.floor(py);
    if (!(x >= 0 && x < this.width && y >= 0 && y < this.height)) return null;
    const i = this.cellIndexAt[y * this.width + x];
    return i < 0 ? null : { x: i % this.cellsWide, y: Math.floor(i / this.cellsWide) };
  }

  // Where the rock meets the sand, after what games do at such a seam:
  // - the contact shadow: the sand loses the share CONTACT_SHADOW of its light right beside the
  //   rock, less with the distance on the picture to the nearest rock pixel, as
  //   (1 − distance / CONTACT_PX)², and with its depth from the rock's (none CONTACT_DEPTH away:
  //   the bed at the front glass below the rock on the picture is not near it); the rock loses
  //   as much right above the sand, less with the height above it in its column;
  // - the sand in the rock's low places: in each column, rock up to SAND_BLEND_PX above sand
  //   near its depth carries sand where its relief (the body's seeded noise, from its lowest to
  //   its highest 0 to 1) lies below the sand's level there, 1 at the foot falling to 0, with an
  //   edge SAND_BLEND_SOFT soft (`sandOn`).
  seam() {
    const w = this.width;
    const h = this.height;
    const face = this.face;
    const depth = this.depth;
    const body = this.rockBody;
    const near = (p) => face[p] === FACE.bed && Math.abs(depth[p] - DEPTH.rock) < CONTACT_DEPTH;
    const loss = (dist) => (dist < CONTACT_PX ? CONTACT_SHADOW * (1 - dist / CONTACT_PX) ** 2 : 0);
    this.sandOn.fill(0);
    if (!this.seamOn) return;
    // the distance on the picture to the nearest rock pixel (chamfer, 1 and √2), up to CONTACT_PX
    const far = CONTACT_PX + 1;
    const dist = new Float32Array(w * h).fill(far);
    for (let p = 0; p < w * h; p++) if (face[p] === FACE.rock) dist[p] = 0;
    const relax = (p, q, step) => {
      if (dist[q] + step < dist[p]) dist[p] = dist[q] + step;
    };
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const p = y * w + x;
      if (x > 0) relax(p, p - 1, 1);
      if (y > 0) {
        relax(p, p - w, 1);
        if (x > 0) relax(p, p - w - 1, Math.SQRT2);
        if (x + 1 < w) relax(p, p - w + 1, Math.SQRT2);
      }
    }
    for (let y = h - 1; y >= 0; y--) for (let x = w - 1; x >= 0; x--) {
      const p = y * w + x;
      if (x + 1 < w) relax(p, p + 1, 1);
      if (y + 1 < h) {
        relax(p, p + w, 1);
        if (x + 1 < w) relax(p, p + w + 1, Math.SQRT2);
        if (x > 0) relax(p, p + w - 1, Math.SQRT2);
      }
    }
    for (let p = 0; p < w * h; p++) {
      if (face[p] !== FACE.bed || dist[p] >= far) continue;
      const nearness = 1 - Math.abs(depth[p] - DEPTH.rock) / CONTACT_DEPTH;
      if (nearness > 0) this.factor[p] *= 1 - loss(dist[p]) * nearness;
    }
    // the relief's range over the body
    let lo = Infinity;
    let hi = -Infinity;
    for (let o = 0; o < body.inside.length; o++) {
      if (!body.inside[o]) continue;
      if (body.relief[o] < lo) lo = body.relief[o];
      if (body.relief[o] > hi) hi = body.relief[o];
    }
    const span = hi > lo ? hi - lo : 1;
    for (let x = 0; x < w; x++) {
      // up each column: how far above the last sand near the rock's depth
      let above = Infinity;
      for (let y = h - 1; y >= 0; y--) {
        const p = y * w + x;
        if (near(p)) {
          above = 0;
          continue;
        }
        if (face[p] !== FACE.rock) {
          above = Infinity;
          continue;
        }
        above += 1;
        this.factor[p] *= 1 - loss(above - 0.5);
        if (above <= SAND_BLEND_PX) {
          const level = 1 - (above - 0.5) / SAND_BLEND_PX;
          const relief = (body.relief[this.rockAt[p]] - lo) / span;
          const t = (level - relief) / SAND_BLEND_SOFT + 0.5;
          this.sandOn[p] = t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t);
        }
      }
    }
  }

  // The colour (R, G, B, sRGB bytes 0 to 255) mixed toward the back pane's colour of picture
  // row `py` by HAZE × `d` (d: depth, 0 front glass to 1 back wall): how a thing at that depth
  // is seen through the water. As of the last `update`. Returns [r, g, b] (not rounded): in
  // `out` where one is given (a caller that asks for every pixel of every frame keeps one), a
  // new array otherwise.
  hazed(r, g, b, py, d, out = null) {
    const row = Math.min(this.height - 1, Math.max(0, Math.floor(py)));
    const s = this.haze * d;
    const at = 3 * row;
    const pane = this.paneBytes;
    const to = out || [0, 0, 0];
    to[0] = toward(r, pane[at], s);
    to[1] = toward(g, pane[at + 1], s);
    to[2] = toward(b, pane[at + 2], s);
    return to;
  }

  // Redraws `pixels` from a light picture (16 bytes per cell, the light times `lightGain`) and
  // a films picture (16 bytes per slot), both inflated. Does nothing when given the same two
  // arrays and gain as last time, unless new kinds came between.
  // `weight` is the night lift's (night.js `nightWeight`): 0 by day, when nothing is lifted.
  update(light, films, lightGain = 1, weight = 0) {
    const gain = lightGain > 0 ? lightGain : 1;
    const w = weight > 0 ? Math.min(1, weight) : 0;
    if (light === this.seenLight && films === this.seenFilms && gain === this.seenGain && w === this.seenWeight) return;
    // (how often the picture was drawn anew: who keeps colours made from it compares this)
    this.updates = (this.updates || 0) + 1;
    this.weight = w;
    this.seenWeight = w;
    if (w > 0 && !this.nightRefl) {
      const c = this.converter;
      this.nightRefl = {
        back: nightReflect(c, this.backPane), side: nightReflect(c, this.sideGlass), surface: nightReflect(c, this.surface),
        sand: nightReflect(c, REFLECTANCE.sand), rock: nightReflect(c, REFLECTANCE.rock),
      };
    }
    this.seenLight = light;
    this.seenFilms = films;
    this.seenGain = gain;
    const nb = this.bands;
    const cw = this.cellsWide;
    const ch = this.cellsHigh;
    const cells = cw * ch;
    const scatter = this.scatter;
    const conv = this.converter;
    const spectrum = this.spectrum;
    const refl = this.reflectance;
    const lin = this.linear;
    const rowLight = this.rowLight;
    const cellLight = this.cellLight;
    const cellFilm = this.cellFilm;
    // the light without its gain, and per cell the film's transmission squared
    ungained(light, gain, cellLight);
    for (let c = 0; c < cells; c++) {
      const at = this.slotOfCell[c] * nb;
      for (let b = 0; b < nb; b++) {
        const t = at >= 0 && at + b < films.length ? films[at + b] / 255 : 1;
        cellFilm[c * nb + b] = t * t;
      }
    }
    // the rows' unshadowed light, and the lamp's level
    let level = 0;
    let brightest = 0;
    let brightestSum = 0;
    for (let y = 0; y < ch; y++) {
      const row = y * nb;
      let lit = false;
      for (let b = 0; b < nb; b++) rowLight[row + b] = 0;
      for (let x = 0; x < cw; x++) {
        const c = y * cw + x;
        if (this.kinds[c] !== WATER) continue;
        for (let b = 0; b < nb; b++) {
          const v = cellLight[c * nb + b];
          if (v > rowLight[row + b]) {
            rowLight[row + b] = v;
            lit = true;
          }
        }
      }
      if (!lit && y > 0) for (let b = 0; b < nb; b++) rowLight[row + b] = rowLight[row - nb + b];
      let s = 0;
      for (let b = 0; b < nb; b++) {
        s += rowLight[row + b];
        if (rowLight[row + b] / 255 > level) level = rowLight[row + b] / 255;
      }
      if (s > brightestSum) {
        brightestSum = s;
        brightest = y;
      }
    }
    this.lampLevel = Math.min(1, level);
    // per row: the back pane, the side glass and the sand at the front glass (CUT_SHOWS)
    for (let y = 0; y < ch; y++) {
      const L = rowLight.subarray(y * nb, y * nb + nb);
      conv.shown(L, this.backPane, lin, 0);
      this.rowPane.set(lin.subarray(0, 3), 3 * y);
      conv.shown(L, this.sideGlass, lin, 0);
      this.rowSide.set(lin.subarray(0, 3), 3 * y);
      for (let b = 0; b < nb; b++) spectrum[b] = CUT_SHOWS * L[b];
      conv.shown(spectrum, REFLECTANCE.sand, lin, 0);
      this.rowSand.set(lin.subarray(0, 3), 3 * y);
    }
    // the surface band, under the top row's light
    conv.shown(rowLight.subarray(0, nb), this.surface, this.surfaceLin, 0);
    // the lamp's colour for the shafts, its largest channel 1
    conv.shown(rowLight.subarray(brightest * nb, brightest * nb + nb), this.white, this.lampLin, 0);
    const lampTop = Math.max(this.lampLin[0], this.lampLin[1], this.lampLin[2]);
    for (let c = 0; c < 3; c++) this.lampLin[c] = lampTop > 0 ? this.lampLin[c] / lampTop : 0;
    // per column: the rock layer's top sand cell, lit and filmed
    for (let x = 0; x < cw; x++) {
      const y = this.topSand[x];
      this.bedKnown[x] = y >= 0 ? 1 : 0;
      // (a column with no sand of its own is taken from its neighbours; with none anywhere,
      // the bed shows the front share)
      if (y < 0) this.rowMix(this.rowSand, this.bedY((x + 0.5) * this.cellPx), lin);
      else {
        const c = y * cw + x;
        for (let b = 0; b < nb; b++) {
          const own = cellLight[c * nb + b];
          const front = scatter * rowLight[y * nb + b];
          spectrum[b] = own > front ? own : front;
          refl[b] = REFLECTANCE.sand[b] * cellFilm[c * nb + b];
        }
        conv.shown(spectrum, refl, lin, 0);
      }
      this.columnSand.set(lin.subarray(0, 3), 3 * x);
    }
    // per column: the front layer's top sand cell, lit and filmed. Nothing stands in the front
    // layer's light (its corals aside), so the cell gets the unshadowed light of the row above
    // it, as the simulation's front sand gets the light of the water directly above it.
    let anyFront = false;
    for (let x = 0; x < cw; x++) {
      const y = this.frontTop[x];
      this.frontKnown[x] = y >= 0 ? 1 : 0;
      if (y < 0) continue;
      anyFront = true;
      const above = Math.max(0, y - 1) * nb;
      const at = this.frontSlotOfCell[y * cw + x] * nb;
      for (let b = 0; b < nb; b++) {
        spectrum[b] = rowLight[above + b];
        const t = at >= 0 && at + b < films.length ? films[at + b] / 255 : 1;
        refl[b] = REFLECTANCE.sand[b] * t * t;
      }
      conv.shown(spectrum, refl, lin, 0);
      this.columnFront.set(lin.subarray(0, 3), 3 * x);
    }
    if (anyFront) smoothColumns(this.columnFront, this.frontKnown, this.bedKernel, this.bedFront);
    else smoothColumns(this.columnSand, this.bedKnown, this.bedWideKernel, this.bedFront);
    smoothColumns(this.columnSand, this.bedKnown, this.bedKernel, this.bedBack);
    // per picture row, the back pane's colour as bytes, for the haze
    const bytes = this.bytes;
    for (let py = 0; py < this.height; py++) {
      this.rowMix(this.rowPane, EYE_Y + (py + 0.5 - EYE_Y) / BACK_SCALE, lin);
      // (lifted like the pane itself, or the haze would pull the lifted rock toward black)
      if (w > 0) lifted(lin, this.nightRefl.back, 1, w, lin);
      linearToBytes(lin, 1, bytes, 0);
      this.paneBytes[3 * py] = bytes[0];
      this.paneBytes[3 * py + 1] = bytes[1];
      this.paneBytes[3 * py + 2] = bytes[2];
    }
    this.paint();
  }

  // Linear R, G, B at the tank's y (art pixels) from a per-row array, blended between row
  // centres, into `out[0..2]`.
  rowMix(rows, y, out) {
    const ch = this.cellsHigh;
    const f = y / this.cellPx - 0.5;
    let i = Math.floor(f);
    let t = f - i;
    if (i < 0) {
      i = 0;
      t = 0;
    } else if (i >= ch - 1) {
      i = ch - 1;
      t = 0;
    }
    const a = 3 * i;
    if (t === 0) {
      out[0] = rows[a];
      out[1] = rows[a + 1];
      out[2] = rows[a + 2];
    } else {
      out[0] = rows[a] + (rows[a + 3] - rows[a]) * t;
      out[1] = rows[a + 1] + (rows[a + 4] - rows[a + 1]) * t;
      out[2] = rows[a + 2] + (rows[a + 5] - rows[a + 2]) * t;
    }
  }

  // Linear R, G, B of a per-column array (3 per column) at the tank's x, blended between
  // column centres, into `out[0..2]`.
  columnMix(s, x, out) {
    const cw = this.cellsWide;
    const f = x / this.cellPx - 0.5;
    let i = Math.floor(f);
    let t = f - i;
    if (i < 0) {
      i = 0;
      t = 0;
    } else if (i >= cw - 1) {
      i = cw - 1;
      t = 0;
    }
    const a = 3 * i;
    const b = t === 0 ? a : a + 3;
    out[0] = s[a] + (s[b] - s[a]) * t;
    out[1] = s[a + 1] + (s[b + 1] - s[a + 1]) * t;
    out[2] = s[a + 2] + (s[b + 2] - s[a + 2]) * t;
  }

  // Every art pixel from the laid-out picture and the colours of this update.
  paint() {
    const w = this.width;
    const h = this.height;
    const nb = this.bands;
    const lin = this.linear;
    const other = this.lin2;
    const out = this.pixels;
    const spectrum = this.sampled;
    const film = this.spectrum;
    const refl = this.reflectance;
    const rock = REFLECTANCE.rock;
    const sand = REFLECTANCE.sand;
    const body = this.rockBody;
    const haze = this.haze;
    const pane = this.paneBytes;
    const night = this.weight;
    const nr = this.nightRefl;
    for (let py = 0; py < h; py++) {
      for (let px = 0; px < w; px++) {
        const p = py * w + px;
        const f = this.face[p];
        const d = this.depth[p];
        if (f === FACE.back) this.rowMix(this.rowPane, this.litY[p], lin);
        else if (f === FACE.side) this.rowMix(this.rowSide, this.litY[p], lin);
        else if (f === FACE.surface) {
          lin[0] = this.surfaceLin[0];
          lin[1] = this.surfaceLin[1];
          lin[2] = this.surfaceLin[2];
        } else if (f === FACE.cut) this.rowMix(this.rowSand, this.litY[p], lin);
        else if (f === FACE.bed) {
          const s = backShare(d);
          this.columnMix(this.bedFront, this.litX[p], lin);
          if (s > 0) {
            this.columnMix(this.bedBack, this.litX[p], other);
            for (let c = 0; c < 3; c++) lin[c] += (other[c] - lin[c]) * s;
          }
        } else {
          const o = this.rockAt[p];
          const bx = o % body.w;
          const by = (o - bx) / body.w;
          sampleCells(this.cellLight, nb, this.rockMask, this.cellsWide, this.cellsHigh, this.rockPxPerCell, bx, by, spectrum);
          sampleCells(this.cellFilm, nb, this.rockMask, this.cellsWide, this.cellsHigh, this.rockPxPerCell, bx, by, film);
          for (let b = 0; b < nb; b++) refl[b] = rock[b] * film[b];
          this.converter.shown(spectrum, refl, lin, 0);
          // lifted at night before its shade, as everything else is before its factor
          if (night > 0) lifted(lin, nr.rock, 1, night, lin);
          const shade = this.rockShade[o];
          const t = this.sandOn[p];
          if (t > 0) {
            // the sand in its low places, under the rock's light, filmed alike, not shaded
            for (let b = 0; b < nb; b++) refl[b] = sand[b] * film[b];
            this.converter.shown(spectrum, refl, other, 0);
            if (night > 0) lifted(other, nr.sand, 1, night, other);
            for (let c = 0; c < 3; c++) lin[c] = lin[c] * shade * (1 - t) + other[c] * t;
          } else for (let c = 0; c < 3; c++) lin[c] *= shade;
        }
        const g = f === FACE.back || f === FACE.side || f === FACE.surface ? 1 : this.factor[p];
        if (night > 0 && f !== FACE.rock) {
          // the night lift; its shade is 1 because `g` multiplies the whole sum below
          const r = f === FACE.back ? nr.back : f === FACE.side ? nr.side : f === FACE.surface ? nr.surface : f === FACE.rock ? nr.rock : nr.sand;
          lifted(lin, r, 1, night, lin);
        }
        linearToBytes(lin, g, out, 4 * p);
        if (d > 0 && haze > 0) {
          const s = haze * d;
          const a = 3 * py;
          out[4 * p] = toward(out[4 * p], pane[a], s);
          out[4 * p + 1] = toward(out[4 * p + 1], pane[a + 1], s);
          out[4 * p + 2] = toward(out[4 * p + 2], pane[a + 2], s);
        }
      }
    }
  }
}

// The haze's one rule: a byte `v` mixed toward the back pane's byte `pane` by the share `s`.
function toward(v, pane, s) {
  return v + (pane - v) * s;
}

// How much of the bed's light at depth `d` comes from the rock layer's sand cells (0 to 1): 0 at
// the front glass up to BED_FRONT_TO, 1 from BED_ROCK_FROM back, a smoothstep between.
function backShare(d) {
  const smooth = (t) => (t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t));
  return smooth((d - BED_FRONT_TO) / (BED_ROCK_FROM - BED_FRONT_TO)) * (1 - BED_BACK_FADE * smooth((d - BED_BACK_FROM) / (1 - BED_BACK_FROM)));
}

// A normalised Gaussian of standard deviation `sigma` (in columns), out to 3 sigma.
function gaussianKernel(sigma) {
  const r = Math.max(1, Math.ceil(3 * sigma));
  const k = new Float64Array(2 * r + 1);
  let sum = 0;
  for (let i = -r; i <= r; i++) {
    k[i + r] = Math.exp(-(i * i) / (2 * sigma * sigma));
    sum += k[i + r];
  }
  for (let i = 0; i < k.length; i++) k[i] /= sum;
  return k;
}

// Smooths a per-column array of linear R, G, B along the tank into `out`. Where `known` is
// given, only its marked columns count (the weights renormalised); a column with no marked
// column within the kernel takes the nearest marked one's value. With none marked the input is
// copied. The ends are held.
function smoothColumns(values, known, kernel, out) {
  const n = values.length / 3;
  const r = (kernel.length - 1) / 2;
  let any = !known;
  if (known) for (let x = 0; x < n && !any; x++) if (known[x]) any = true;
  if (!any) {
    out.set(values);
    return;
  }
  for (let x = 0; x < n; x++) {
    let w = 0;
    let s0 = 0;
    let s1 = 0;
    let s2 = 0;
    for (let i = -r; i <= r; i++) {
      const j = Math.min(n - 1, Math.max(0, x + i));
      if (known && !known[j]) continue;
      const k = kernel[i + r];
      w += k;
      s0 += k * values[3 * j];
      s1 += k * values[3 * j + 1];
      s2 += k * values[3 * j + 2];
    }
    if (w === 0) {
      let best = -1;
      for (let d = 1; d < n && best < 0; d++) {
        if (x - d >= 0 && known[x - d]) best = x - d;
        else if (x + d < n && known[x + d]) best = x + d;
      }
      out[3 * x] = values[3 * best];
      out[3 * x + 1] = values[3 * best + 1];
      out[3 * x + 2] = values[3 * best + 2];
    } else {
      out[3 * x] = s0 / w;
      out[3 * x + 1] = s1 / w;
      out[3 * x + 2] = s2 / w;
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
