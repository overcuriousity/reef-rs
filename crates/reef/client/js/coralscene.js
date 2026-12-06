// The tank's picture with its corals (pure: no DOM): the scene's pixels, and over them the
// corals of the rock layer, the front layer's sand and rock, and the front layer's corals.
//
// A coral cell (3 mm) is 2 x 2 art pixels at (2x, 2y). Within a layer the order is: skeleton
// and tissue, then the tips, then polyps and stalks with their crowns, which reach over
// neighbouring cells. Soft coral cells (flag bit 1) are left out of the tissue pass: the
// stalks draw them.
//
// Motion (motion.js; the values from Corals.at): a stony patch's polyp shows the frame of its
// eased `ext` from the strip of its colony's lean (mirrored for a current to the left), the
// next weaker strip while its flutter is up. A xenia stalk's pixel rows are shifted sideways,
// more towards the top; its crown beats by the beat time of its top row of patches, or shows
// buds while their polyps are in. Skeleton, tissue, tips and dead cells never move. Nothing
// moves that the simulation does not move: still water, no lean and no flutter; no pulse, no
// beat. The page's reduced-motion setting changes nothing here, as all the motion is the
// simulation's.
//
// Sprites are material, not finished pixels (sprites.js: materialOf): each pixel's
// reflectance is lit with the light on the patch's face, from the coral state picture,
// through the scene's own converter, so the corals take the lamp's colour and the time of day
// as the rock does. The tissue's colour follows the patch's symbionts (palette.js:
// HOST_OVER_SKELETON, SYMBIONT_COVER); a dead cell is its skeleton tile alone. Lit:
// - a patch: by its 16 face light bytes; a patch with no light is black;
// - a cell of a living stony colony without the patch flag (inside a branch): as tissue with
//   the mean `sym` and light of its colony's patches;
// - a tip: as tissue of its sprite, with the `sym` and light of the colony's nearest patch;
// - a polyp: as tissue of its frame over the skeleton tile at the cell's lower right pixel,
//   with its patch's `sym` and light;
// - a xenia stalk's pixel: as tissue over plain white (no skeleton), by the patch of its cell;
//   a crown: the same with the mean `sym` and light of the stalk's top row of patches;
// - a dead cell: the colony has no patches, so it is lit as the place it stands in: in the
//   rock layer by the light picture's value of its cell, in the front layer like the front
//   bed (below). This is picture only.
// A patch the page has no state for yet is not drawn.
//
// Fluorescence (fluorescence.js): the light a living patch's host pigments give back, worked
// out from the same light and the patch's `host` byte (127 = the species' `host_c_m2`) as
// the simulation works out what they absorb, is added to the reflected light before the
// converter, on the pixels the form's glow masks cover (a mask pixel counts where its alpha
// is above 0): the tissue tile's mask at the same tile pixel, the tip's mask at the same
// sprite pixel, the polyp strips' masks at the same frame pixel. A form without masks (the
// pink Pocillopora) glows over all its tissue, tips and polyps; a form without a pigment that
// glows (xenia) shows none. Cells inside a branch, tips and crowns glow by the same light and
// `host` they are lit with (a colony's mean, the nearest patch's, the top row's mean). The
// absorption is not taken out of the reflected light: the sprite's colour already is the
// tissue with its pigments. A dead cell has no tissue and does not glow.
// Without materials (the art not loaded) no coral is drawn; the front layer is.
//
// Motes (motes.js) are drawn after the rock layer's corals and before the front layer, each
// sprite pixel lit by the light picture's bytes of the mote's cell (black in the dark). They
// are stepped by the real time between draws (at most one second), carried by the flow
// picture of Corals, and their number follows the frame's `pom_c` and `drift_c` readings;
// `moving` is true while there are any. Corals.reset drops them.
//
// The front layer's solid cells (4 x 4 art pixels, kinds from the second half of the kinds
// picture) are sand or rock reflectance with the scene's grain (and the rock's texture),
// under `scatter × rowLight[y]`, the rule the scene uses for the bed's front face; no films
// (the front layer's are not streamed). Picture only, as `rowLight` is.
//
// Cost: the lit colour of a cell's pixels changes only when its patch's state bytes (`sym`,
// `host`, light) change, so it is worked out then and kept (`cellRgb`, `tipRgb`); a frame
// copies the scene's pixels and writes the kept colours. The moving pieces are cut once into frames of
// palette indices (each art has a few colours); per patch (and per crown) the lit colour of
// each palette colour is kept the same way (`patchRgb`, `crownRgb`), and a frame picks the
// frames and places their pixels. The front layer's pixels are worked out again
// only when the light picture or the kinds change. `draw` allocates nothing once the shapes
// are known.

import { SPRITES } from "./sprites.js";
import { Motes } from "./motes.js";
import {
  REFLECTANCE,
  GRAIN,
  ROCK_TEXTURE,
  HOST_OVER_SKELETON,
  SYMBIONT_COVER,
  FLUTTER_SHARE,
  BUD_BELOW,
  STALK_LEAN_SLIGHT,
  STALK_LEAN_STRONG,
} from "./palette.js";
import { grainFactor, rockFactor, linearToBytes } from "./scene.js";
import { leanOf, phaseOf, flutter, polypFrame, beatFrame, rowShift } from "./motion.js";
import { formPigments, emitted } from "./fluorescence.js";

const NB = 16;
// the longest real time a draw moves the motes by (a hidden tab comes back with a long gap)
const LONGEST_STEP_MS = 1000;
const FLAG_PATCH = 1;
const FLAG_SOFT = 2;
const FLAG_DEAD = 8;
// art pixels per coral cell, across and down
export const CORAL_PX = 2;
// the tissue and skeleton tiles' size, art pixels
const TILE = 16;
// a tip sprite's size, art pixels (the 45° sprite is two of them side by side)
const TIP = 8;
// how far (coral cells) a tip looks for its colony's nearest patch before it reads them all
const TIP_REACH = 8;
const ROCK = 1;
const SAND = 2;
const WHITE = new Float32Array(NB).fill(1);
// frames per strip: polyp, pulse, bud
const POLYP_FRAMES = 4;
const PULSE_FRAMES = 6;
const BUD_FRAMES = 3;
// the lean strips in order: upright, slight, strong (index 0, 1, 2)
const STRIPS = ["upright", "slight", "strong"];
const STRIP_OF = { upright: 0, slight: 1, strong: 2 };
// a soft coral stalk's width, art pixels (stalk_width_cells of 3 fine cells, the tile's width)
const STALK_PX = 6;
// the crown spreads over the stalk's width and this many art pixels either side
const CROWN_OVER = 3;
// flutter above this shows the next weaker lean: the share FLUTTER_SHARE of a swing
const FLUTTER_ABOVE = Math.cos(Math.PI * FLUTTER_SHARE);
// a palette index of a transparent pixel
const CLEAR = 255;

// The art of a species by its name in hello (sprites.js: SPRITES).
export const ART_OF_SPECIES = { pocillopora_damicornis: "pocillopora", pulsing_xenia: "xenia" };

// The materials of every sprite loaded (`sprites`: file name to Sprite, from loadSprites), by
// file name (sprites.js: materialOf with `reflectanceOf` from colour.js: makeReflectance).
export function materialsOf(sprites, materialOf, reflectanceOf) {
  const out = {};
  for (const [name, sprite] of Object.entries(sprites)) out[name] = materialOf(sprite, reflectanceOf);
  return out;
}

// The tissue blend at one pixel into `out` (16 bands): with s = sym / 255,
// lerp(skeleton, host, HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) s), times
// lerp(1, swatch, SYMBIONT_COVER s) band by band. `skel` and `host` are read from index
// `skelAt` and `hostAt` on (a material's `refl`, or WHITE at 0 for a coral without skeleton).
export function tissueReflectance(skel, skelAt, host, hostAt, swatch, sym, out) {
  const s = sym / 255;
  const k = HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) * s;
  const c = SYMBIONT_COVER * s;
  for (let b = 0; b < NB; b++) {
    const sk = skel[skelAt + b];
    out[b] = (sk + (host[hostAt + b] - sk) * k) * (1 + c * (swatch[b] - 1));
  }
  return out;
}

// The coral scene of a tank as the art allows: `current` (null: none yet) or a new one, made
// without materials while the art is missing (`materials()` gives null) so the front layer is
// drawn all the same, and given the materials once `materials()` has them. `gotArt` is true
// when this call gave them (the picture is to be drawn again).
export function coralSceneOf(current, scene, hello, materials) {
  if (!current) return { coralScene: new CoralScene(scene, hello, materials()), gotArt: false };
  if (!current.materials) {
    const m = materials();
    if (m) {
      current.setMaterials(m);
      return { coralScene: current, gotArt: true };
    }
  }
  return { coralScene: current, gotArt: false };
}

export class CoralScene {
  // `scene`: the tank's Scene (its converter, rowLight and pixels are used, never changed).
  // `materials`: file name to material (materialsOf). `options.grain` and
  // `options.rockTexture` as for the Scene (for the front layer's sand and rock).
  constructor(scene, hello, materials, options = {}) {
    this.scene = scene;
    this.hello = hello;
    this.width = scene.width;
    this.height = scene.height;
    this.pixels = new Uint8ClampedArray(scene.pixels.length);
    for (let i = 3; i < this.pixels.length; i += 4) this.pixels[i] = 255;
    this.grainAmount = options.grain ?? GRAIN;
    this.texture = options.rockTexture ?? ROCK_TEXTURE;
    this.seed = Number(hello.cfg.seed);
    // the front layer's solid pixels: their index and their colour, `frontN` of them
    const n = this.width * this.height;
    this.frontIdx = new Int32Array(n);
    this.frontRgb = new Uint8Array(3 * n);
    this.frontN = 0;
    this.frontGrain = new Float32Array(n);
    // reused
    this.refl = new Float32Array(NB);
    this.spectrum = new Float32Array(NB);
    this.glow = new Float64Array(NB);
    this.lin = new Float64Array(4);
    this.rgb = new Uint8Array(3);
    this.materials = materials;
    this.motes = new Motes();
    this.moteMs = null;
    this.moteEpoch = 0;
    this.moteLight = null;
    this.moteColours = new Map();
    this.forget();
  }

  // True while motes are in the water: the picture is to be drawn on every animation frame.
  get moving() {
    return this.motes.count > 0;
  }

  // New materials (sprites loaded again): everything is coloured anew with the next draw.
  setMaterials(materials) {
    this.materials = materials;
    this.moteColours.clear();
    this.forget();
  }

  forget() {
    this.seenShapes = null;
    this.seenState = undefined;
    this.seenFrame = null;
    this.seenSceneLight = null;
    this.seenSceneKinds = null;
    this.seenFrontKinds = undefined;
    this.artKey = "";
    // per colony index: its resolved art (`artOf`), or null
    this.artOf = [];
  }

  // Composes one picture into `pixels` from the scene's, the tank (hello's species, the
  // frame's colony rows, the light picture, the front layer's kinds) and the corals (shapes,
  // state, eased values at `nowMs`).
  draw(tank, corals, nowMs) {
    this.pixels.set(this.scene.pixels);
    const shapes = corals.shapes;
    const at = shapes ? corals.at(nowMs) : null;
    this.refresh(tank, corals, at);
    if (shapes) this.leanColonies(at);
    this.stepMotes(tank, corals, nowMs);
    for (let layer = 0; layer < 2; layer++) {
      if (layer === 1) {
        this.drawMotes(tank);
        this.drawFront();
      }
      if (!shapes) continue;
      this.drawCells(layer);
      this.drawTips(layer);
      this.drawPolyps(layer, at);
      this.drawStalks(layer, at);
    }
  }

  // Moves the motes by the real time since the last draw (a long gap, as of a hidden tab, at
  // most LONGEST_STEP_MS) and sets their number from the frame's readings.
  stepMotes(tank, corals, nowMs) {
    const motes = this.motes;
    if (corals.epoch !== this.moteEpoch) {
      this.moteEpoch = corals.epoch;
      motes.clear();
      this.moteMs = null;
    }
    const dt = this.moteMs === null ? 0 : Math.min(Math.max(nowMs - this.moteMs, 0), LONGEST_STEP_MS);
    this.moteMs = nowMs;
    const readings = tank.frame && tank.frame.readings;
    motes.setReadings(readings ? readings.pom_c : null, readings ? readings.drift_c : null);
    const scene = this.scene;
    const full = this.hello.flow_full_m_s > 0 ? this.hello.flow_full_m_s : 1;
    motes.step(dt, corals.flow, scene.kinds, scene.cellsWide, scene.cellsHigh, scene.cellPx, full);
  }

  // The motes, each pixel of their sprite lit by the light picture's bytes of the mote's cell
  // (black in the dark), over what is drawn so far.
  drawMotes(tank) {
    const mats = this.materials;
    if (!mats || !tank.light || this.motes.count === 0) return;
    if (tank.light !== this.moteLight) {
      this.moteLight = tank.light;
      this.moteColours.clear();
    }
    const scene = this.scene;
    const names = SPRITES.motes;
    for (const [kind, list] of [["snow", this.motes.snow], ["cell", this.motes.cell]]) {
      for (const m of list) {
        const mat = mats[names[kind][m.sprite]];
        if (!mat) continue;
        const x0 = Math.floor(m.x);
        const y0 = Math.floor(m.y);
        const cell = Math.floor(y0 / scene.cellPx) * scene.cellsWide + Math.floor(x0 / scene.cellPx);
        const key = cell * 8 + (kind === "cell" ? 4 : 0) + m.sprite;
        let rgb = this.moteColours.get(key);
        if (!rgb) {
          rgb = this.moteRgb(mat, tank.light, cell);
          this.moteColours.set(key, rgb);
        }
        for (let j = 0; j < mat.height; j++) {
          const y = y0 + j;
          if (y >= this.height) break;
          for (let i = 0; i < mat.width; i++) {
            const x = x0 + i;
            if (x >= this.width || mat.alpha[j * mat.width + i] < 128) continue;
            const at = (y * this.width + x) * 4;
            const k = 3 * (j * mat.width + i);
            this.pixels[at] = rgb[k];
            this.pixels[at + 1] = rgb[k + 1];
            this.pixels[at + 2] = rgb[k + 2];
          }
        }
      }
    }
  }

  // The screen bytes of each pixel of a mote sprite `mat` under the light of `cell`.
  moteRgb(mat, light, cell) {
    const spectrum = this.spectrum;
    for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
    const out = new Uint8Array(3 * mat.width * mat.height);
    for (let i = 0; i < mat.width * mat.height; i++) {
      this.lit(spectrum, mat.refl.subarray(NB * i, NB * i + NB), out, 3 * i);
    }
    return out;
  }

  // The skeleton and tissue of the layer's cells, from their kept colours.
  drawCells(layer) {
    const list = this.cellsOf[layer];
    const rgb = this.cellRgb;
    const px = this.pixels;
    const row = this.width * 4;
    for (let k = 0; k < list.length; k++) {
      const i = list[k];
      if (!this.cellShown[i]) continue;
      const at = this.cellAt[i];
      const c = i * 12;
      px[at] = rgb[c];
      px[at + 1] = rgb[c + 1];
      px[at + 2] = rgb[c + 2];
      px[at + 4] = rgb[c + 3];
      px[at + 5] = rgb[c + 4];
      px[at + 6] = rgb[c + 5];
      px[at + row] = rgb[c + 6];
      px[at + row + 1] = rgb[c + 7];
      px[at + row + 2] = rgb[c + 8];
      px[at + row + 4] = rgb[c + 9];
      px[at + row + 5] = rgb[c + 10];
      px[at + row + 6] = rgb[c + 11];
    }
  }

  // The tips of the layer's colonies, from their kept colours.
  drawTips(layer) {
    const tips = this.shapes.tips;
    const w = this.width;
    for (let t = 0; t < tips.length; t++) {
      if (!this.tipShown[t] || this.colonyLayer[tips[t].colony] !== layer) continue;
      const x0 = CORAL_PX * tips[t].x + CORAL_PX / 2 - TIP / 2;
      const y0 = CORAL_PX * tips[t].y + CORAL_PX / 2 - TIP / 2;
      for (let j = 0; j < TIP; j++) {
        for (let i = 0; i < TIP; i++) {
          const s = t * TIP * TIP + j * TIP + i;
          if (!this.tipMask[s]) continue;
          const at = ((y0 + j) * w + x0 + i) * 4;
          this.pixels[at] = this.tipRgb[3 * s];
          this.pixels[at + 1] = this.tipRgb[3 * s + 1];
          this.pixels[at + 2] = this.tipRgb[3 * s + 2];
        }
      }
    }
  }

  // Per colony, the lean strip its current calls for (`colStrip`, 0 upright, 1 slight, 2
  // strong) and whether it is mirrored (`colMirror`, a current to the left).
  leanColonies(at) {
    const flow = at.colonyFlow;
    for (let col = 0; col < this.colStrip.length; col++) {
      const vx = 2 * col < flow.length ? flow[2 * col] : 0;
      const lean = leanOf(vx);
      this.colStrip[col] = STRIP_OF[lean.strip];
      this.colMirror[col] = lean.mirrored ? 1 : 0;
    }
  }

  // The lean strip of colony `col` for a part of phase `phase` at this draw: the colony's,
  // or the next weaker one while the part's flutter is up (FLUTTER_SHARE of the time).
  stripOf(col, phase, at) {
    const strip = this.colStrip[col];
    if (strip > 0 && flutter(phase, at.flutterMs[col], at.colonyFlow[2 * col]) > FLUTTER_ABOVE) return strip - 1;
    return strip;
  }

  // The polyps of the layer's stony patches: one per patch, its frame by the patch's eased
  // `ext`, its strip by the colony's lean and the patch's flutter; the 3 x 3 frame's centre
  // pixel on the cell's lower right pixel, so it reaches one pixel over the right and lower
  // neighbours. From the patch's kept palette colours.
  drawPolyps(layer, at) {
    const list = this.polypList[layer];
    const rgb = this.patchRgb;
    const cells = this.shapes.cells;
    for (let k = 0; k < list.length; k++) {
      const p = list[k];
      if (!this.patchShown[p]) continue;
      const col = this.patchColony[p];
      const strip = this.stripOf(col, this.patchPhase[p], at);
      const mirror = strip > 0 && this.colMirror[col] === 1;
      const fr = this.artOf[col].polyps.frames[strip * POLYP_FRAMES + polypFrame(at.ext[p], POLYP_FRAMES)];
      const i = this.shapes.patchCells[p];
      const ax = CORAL_PX * cells.x[i] + CORAL_PX / 2 - (fr.w >> 1);
      const ay = CORAL_PX * cells.y[i] + CORAL_PX / 2 - (fr.h >> 1);
      this.blit(fr, ax, ay, mirror, rgb, this.patchPal[p]);
    }
  }

  // The layer's soft coral stalks with their crowns. A stalk's pixel rows are shifted
  // sideways by `rowShift` of its lean (STALK_LEAN_SLIGHT or _STRONG per pixel of height, by
  // the colony's lean and the stalk's flutter), each pixel coloured by the patch of its cell;
  // the crown's polyps stand on its top row (shifted with it), drawn back to front in a fixed
  // order per stalk, from the pulse strip of the lean at their beat's frame (by the beat time
  // of one fixed patch of the top row: a mean over the patches that have a state would jump
  // when that set changes), or from the bud strip while the top row's polyps are out less
  // than BUD_BELOW (their mean).
  drawStalks(layer, at) {
    const list = this.stalkList[layer];
    const px = this.pixels;
    const rgb = this.patchRgb;
    const w = this.width;
    for (let k = 0; k < list.length; k++) {
      const st = list[k];
      const col = st.colony;
      const strip = this.stripOf(col, st.phase, at);
      const sign = this.colMirror[col] === 1 ? -1 : 1;
      const rows = st.rows;
      const lean = strip === 0 ? 0 : sign * (strip === 1 ? STALK_LEAN_SLIGHT : STALK_LEAN_STRONG) * rows;
      for (let r = 0; r < rows; r++) {
        const y = st.footY - r;
        if (y < 0 || y >= this.height) continue;
        const sh = rowShift(r, rows, lean);
        for (let c = 0; c < STALK_PX; c++) {
          const s = r * STALK_PX + c;
          const idx = st.idx[s];
          const p = st.patch[s];
          if (idx === CLEAR || p < 0 || !this.patchShown[p]) continue;
          const x = st.x0 + c + sh;
          if (x < 0 || x >= w) continue;
          const o = (y * w + x) * 4;
          const from = this.patchPal[p] + 3 * idx;
          px[o] = rgb[from];
          px[o + 1] = rgb[from + 1];
          px[o + 2] = rgb[from + 2];
        }
      }
      if (st.anchor.length === 0 || !st.crownShown || st.beatPatch < 0 || !at.has[st.beatPatch]) continue;
      let ext = 0;
      let n = 0;
      for (const p of st.top) {
        if (p < 0 || !at.has[p]) continue;
        ext += at.ext[p];
        n++;
      }
      ext /= n;
      const beat = at.beatMs[st.beatPatch];
      const bud = ext < BUD_BELOW;
      const mirror = !bud && strip > 0 && sign < 0;
      const topShift = rowShift(rows - 1, rows, lean);
      const frames = st.art.crown.frames;
      for (const q of st.order) {
        const fr = bud
          ? frames[STRIPS.length * PULSE_FRAMES + polypFrame(ext, BUD_FRAMES)]
          : frames[strip * PULSE_FRAMES + beatFrame(beat, st.phases[q], PULSE_FRAMES)];
        const attach = fr.w >> 1;
        const left = st.x0 + st.anchor[q] + topShift - (mirror ? fr.w - 1 - attach : attach);
        this.blit(fr, left, st.topY - (fr.h - 1), mirror, st.crownRgb, 0);
      }
    }
  }

  // Frame `fr` (its palette indices) with its top left pixel at art pixel (x0, y0), mirrored
  // or not, coloured from `rgb` at `base` (3 bytes per palette index); clear pixels and
  // pixels outside the picture left alone.
  blit(fr, x0, y0, mirror, rgb, base) {
    const px = this.pixels;
    const w = this.width;
    for (let j = 0; j < fr.h; j++) {
      const y = y0 + j;
      if (y < 0 || y >= this.height) continue;
      for (let i = 0; i < fr.w; i++) {
        const x = x0 + i;
        if (x < 0 || x >= w) continue;
        const idx = fr.idx[j * fr.w + (mirror ? fr.w - 1 - i : i)];
        if (idx === CLEAR) continue;
        const o = (y * w + x) * 4;
        const from = base + 3 * idx;
        px[o] = rgb[from];
        px[o + 1] = rgb[from + 1];
        px[o + 2] = rgb[from + 2];
      }
    }
  }

  // The front layer's solid cells, from their kept colours.
  drawFront() {
    const px = this.pixels;
    for (let k = 0; k < this.frontN; k++) {
      const at = this.frontIdx[k] * 4;
      px[at] = this.frontRgb[3 * k];
      px[at + 1] = this.frontRgb[3 * k + 1];
      px[at + 2] = this.frontRgb[3 * k + 2];
    }
  }

  // Works out again what changed since the last draw: the shapes, the colonies' art, the
  // light picture and kinds (the front layer and the dead cells), the state's bytes.
  refresh(tank, corals, at) {
    const scene = this.scene;
    const lightChanged = scene.seenLight !== this.seenSceneLight || scene.kinds !== this.seenSceneKinds ||
      tank.frontKinds !== this.seenFrontKinds;
    if (lightChanged) {
      if (tank.frontKinds !== this.seenFrontKinds) this.frontGrainOf(tank.frontKinds);
      this.seenSceneLight = scene.seenLight;
      this.seenSceneKinds = scene.kinds;
      this.seenFrontKinds = tank.frontKinds;
      this.colourFront(tank.frontKinds);
    }
    const shapes = corals.shapes;
    if (!shapes) {
      this.seenShapes = null;
      return;
    }
    this.lightPicture = tank.light;
    let all = false;
    if (shapes !== this.seenShapes) {
      this.index(shapes);
      this.seenShapes = shapes;
      this.seenState = undefined;
      all = true;
    }
    if (tank.frame !== this.seenFrame) {
      this.seenFrame = tank.frame;
      if (this.resolveArt(tank.frame ? tank.frame.colonies || [] : [])) all = true;
    }
    const state = corals.state;
    const n = shapes.nPatches;
    const cells = shapes.cells;
    if (all) {
      this.cellOk.fill(0);
      this.tipOk.fill(0);
      this.layoutMoving();
      this.colonyMeans(at, state);
    } else if (state !== this.seenState) {
      // the patches whose bytes changed, and the colonies they belong to
      const dirty = this.colonyDirty;
      dirty.fill(0);
      for (let p = 0; p < n; p++) {
        const has = state && at.has[p] ? 1 : 0;
        let same = has === this.lastHas[p] && (!has || (at.sym[p] === this.lastSym[p] && at.host[p] === this.lastHost[p]));
        if (same && has) {
          for (let b = 0; b < NB; b++) {
            if (at.light[NB * p + b] !== this.lastLight[NB * p + b]) {
              same = false;
              break;
            }
          }
        }
        if (same) continue;
        const i = shapes.patchCells[p];
        this.cellOk[i] = 0;
        this.patchOk[p] = 0;
        dirty[cells.colony[i]] = 1;
      }
      this.colonyMeans(at, state);
      for (let i = 0; i < cells.n; i++) {
        if (dirty[cells.colony[i]] && !(cells.flags[i] & FLAG_PATCH)) this.cellOk[i] = 0;
      }
      for (let t = 0; t < shapes.tips.length; t++) if (dirty[shapes.tips[t].colony]) this.tipOk[t] = 0;
      for (const st of this.stalkInfo) if (st && dirty[st.colony]) st.crownOk = 0;
    }
    // the bytes the next state is compared with (also after `all`, which recoloured all)
    if (all || state !== this.seenState) {
      for (let p = 0; p < n; p++) {
        const has = state && at.has[p] ? 1 : 0;
        this.lastHas[p] = has;
        this.lastSym[p] = has ? at.sym[p] : 0;
        this.lastHost[p] = has ? at.host[p] : 0;
        for (let b = 0; b < NB; b++) this.lastLight[NB * p + b] = has ? at.light[NB * p + b] : 0;
      }
      this.seenState = state;
    }
    if (lightChanged) for (let i = 0; i < cells.n; i++) if (cells.flags[i] & FLAG_DEAD) this.cellOk[i] = 0;
    this.state = state;
    this.at = at;
    for (let i = 0; i < cells.n; i++) if (!this.cellOk[i]) this.colourCell(i);
    for (let t = 0; t < shapes.tips.length; t++) if (!this.tipOk[t]) this.colourTip(t);
    for (let p = 0; p < n; p++) if (!this.patchOk[p]) this.colourPatch(p);
    for (const st of this.stalkInfo) if (st && !st.crownOk) this.colourCrown(st);
  }

  // What is worked out once per shapes picture and colonies' art for the parts that move:
  // which patches have polyps (per layer) or belong to a stalk, each such patch's place in
  // `patchRgb` (its lit palette: 3 bytes per colour of its art's moving pieces) and its phase,
  // and per stalk its pixels' patches and palette indices, its top row's patches and its crown.
  layoutMoving() {
    const shapes = this.shapes;
    const c = shapes.cells;
    const np = shapes.nPatches;
    const nColonies = this.colonyLayer.length;
    this.colStrip = new Uint8Array(nColonies);
    this.colMirror = new Uint8Array(nColonies);
    this.patchColony = new Int32Array(np);
    this.patchPhase = new Float32Array(np);
    this.patchPal = new Int32Array(np).fill(-1);
    this.patchOk = new Uint8Array(np).fill(1);
    this.patchShown = new Uint8Array(np);
    const polyps = [[], []];
    const byPlace = new Map();
    let size = 0;
    for (let p = 0; p < np; p++) {
      const i = shapes.patchCells[p];
      const col = c.colony[i];
      this.patchColony[p] = col;
      const art = this.artOf[col];
      const soft = (c.flags[i] & FLAG_SOFT) !== 0;
      const pal = !art ? null : art.kind === "pocillopora" && !soft ? art.polyps : art.kind === "xenia" && soft ? art.stalk : null;
      if (!pal || c.layer[i] > 1) continue;
      this.patchPal[p] = size;
      this.patchOk[p] = 0;
      size += 3 * pal.k;
      this.patchPhase[p] = phaseOf(c.x[i], c.y[i]);
      if (soft) byPlace.set((col * 65536 + c.y[i]) * 65536 + c.x[i], p);
      else polyps[c.layer[i]].push(p);
    }
    this.patchRgb = new Uint8Array(size);
    this.polypList = polyps.map((l) => Int32Array.from(l));
    this.stalkList = [[], []];
    this.stalkInfo = shapes.stalks.map((st) => {
      const art = this.artOf[st.colony];
      const layer = this.colonyLayer[st.colony];
      if (!art || art.kind !== "xenia" || layer > 1 || st.height === 0) return null;
      const info = stalkLayout(st, art, (x, y) => byPlace.get((st.colony * 65536 + y) * 65536 + x) ?? -1);
      this.stalkList[layer].push(info);
      return info;
    });
  }

  // Works out the lit palette of patch p's moving pieces (the polyp strips, or a stalk's
  // tile, base and top) under its light and `sym`.
  colourPatch(p) {
    this.patchOk[p] = 1;
    this.patchShown[p] = 0;
    if (this.patchPal[p] < 0 || !this.state || !this.at.has[p]) return;
    const i = this.shapes.patchCells[p];
    const c = this.shapes.cells;
    const art = this.artOf[c.colony[i]];
    const light = this.spectrum;
    for (let b = 0; b < NB; b++) light[b] = this.at.light[NB * p + b];
    let pal = art.stalk;
    let skel = WHITE;
    let skelAt = 0;
    if (art.kind === "pocillopora") {
      // under the polyp, the skeleton tile at the cell's lower right pixel
      pal = art.polyps;
      skel = art.skeleton.refl;
      const x = CORAL_PX * c.x[i] + CORAL_PX / 2;
      const y = CORAL_PX * c.y[i] + CORAL_PX / 2;
      skelAt = ((y % TILE) * TILE + (x % TILE)) * NB;
    }
    this.patchShown[p] = 1;
    const glow = this.glowOf(art, light, this.at.host[p]);
    this.colourPalette(pal, skel, skelAt, art.swatch, this.at.sym[p], light, this.patchRgb, this.patchPal[p], glow);
  }

  // Works out the lit palette of stalk `st`'s crown: under the mean light, `sym` and `host` of
  // its top row's patches that have a state.
  colourCrown(st) {
    st.crownOk = 1;
    st.crownShown = 0;
    if (!this.state) return;
    const light = this.spectrum;
    light.fill(0);
    let sym = 0;
    let host = 0;
    let n = 0;
    for (const p of st.top) {
      if (p < 0 || !this.at.has[p]) continue;
      n++;
      sym += this.at.sym[p];
      host += this.at.host[p];
      for (let b = 0; b < NB; b++) light[b] += this.at.light[NB * p + b];
    }
    if (n === 0) return;
    for (let b = 0; b < NB; b++) light[b] /= n;
    st.crownShown = 1;
    const glow = this.glowOf(st.art, light, host / n);
    this.colourPalette(st.art.crown, WHITE, 0, st.art.swatch, sym / n, light, st.crownRgb, 0, glow);
  }

  // The screen bytes of every colour of palette `pal` as tissue over `skel` (at `skelAt`)
  // with `sym`, under `light`, into `out` from `base` on; with the emitted light `glow` (or
  // null) on the colours its mask covers (`pal.glow`, or all of them without a mask).
  colourPalette(pal, skel, skelAt, swatch, sym, light, out, base, glow) {
    for (let k = 0; k < pal.k; k++) {
      const refl = tissueReflectance(skel, skelAt, pal.refl, k * NB, swatch, sym, this.refl);
      this.lit(light, refl, out, base + 3 * k, glow && (!pal.glow || pal.glow[k]) ? glow : null);
    }
  }

  // The light the pigments of `art`'s form give back under `light` (light bytes) with the
  // host byte `host`, into `this.glow`; null when the form has no pigment that glows.
  glowOf(art, light, host) {
    if (!art.pigments) return null;
    const hostCm2 = (host / 127) * art.hostCm2;
    return emitted(light, art.pigments, hostCm2, this.glow, this.hello.band_full_umol);
  }

  // What is worked out once per shapes picture.
  index(shapes) {
    this.shapes = shapes;
    const c = shapes.cells;
    const n = c.n;
    const w = this.width;
    this.cellAt = new Int32Array(n);
    this.cellRgb = new Uint8Array(12 * n);
    this.cellOk = new Uint8Array(n);
    this.cellShown = new Uint8Array(n);
    let nColonies = 0;
    const perLayer = [[], []];
    for (let i = 0; i < n; i++) {
      this.cellAt[i] = (CORAL_PX * c.y[i] * w + CORAL_PX * c.x[i]) * 4;
      nColonies = Math.max(nColonies, c.colony[i] + 1);
      if (!(c.flags[i] & FLAG_SOFT) && c.layer[i] < 2) perLayer[c.layer[i]].push(i);
    }
    for (const t of shapes.tips) nColonies = Math.max(nColonies, t.colony + 1);
    this.cellsOf = perLayer.map((l) => Int32Array.from(l));
    // per colony: its layer (of its first cell) and the means of its patches
    this.colonyLayer = new Uint8Array(nColonies);
    const seen = new Uint8Array(nColonies);
    for (let i = 0; i < n; i++) {
      if (!seen[c.colony[i]]) this.colonyLayer[c.colony[i]] = c.layer[i];
      seen[c.colony[i]] = 1;
    }
    this.colonyDirty = new Uint8Array(nColonies);
    this.colonySym = new Float32Array(nColonies);
    this.colonyHost = new Float32Array(nColonies);
    this.colonyLight = new Float32Array(NB * nColonies);
    this.colonyCount = new Int32Array(nColonies);
    const np = shapes.nPatches;
    this.lastHas = new Uint8Array(np);
    this.lastSym = new Uint8Array(np);
    this.lastHost = new Uint8Array(np);
    this.lastLight = new Uint8Array(NB * np);
    // per tip: the nearest patch of its colony (-1 none) and its kept colours
    const nt = shapes.tips.length;
    this.tipPatch = new Int32Array(nt);
    this.tipRgb = new Uint8Array(3 * TIP * TIP * nt);
    this.tipMask = new Uint8Array(TIP * TIP * nt);
    this.tipOk = new Uint8Array(nt);
    this.tipShown = new Uint8Array(nt);
    if (nt > 0) {
      const byPlace = new Map();
      const byColony = new Map();
      for (let p = 0; p < np; p++) {
        const i = shapes.patchCells[p];
        byPlace.set((c.colony[i] * 65536 + c.y[i]) * 65536 + c.x[i], p);
        if (!byColony.has(c.colony[i])) byColony.set(c.colony[i], []);
        byColony.get(c.colony[i]).push(p);
      }
      shapes.tips.forEach((t, k) => {
        this.tipPatch[k] = nearestPatch(t, shapes, byPlace, byColony.get(t.colony) || []);
      });
    }
  }

  // The colonies' art from the frame's rows (hello's species and form names, SPRITES and
  // the materials); true when it differs from what it was.
  resolveArt(rows) {
    const key = rows.map((r) => `${r.species}/${r.form}`).join(",");
    if (key === this.artKey && this.artOf.length === rows.length) return false;
    this.artKey = key;
    this.artOf = rows.map((r) => artFor(this.hello, this.materials, r.species, r.form));
    return true;
  }

  // Per colony, the mean `sym`, `host` and light of its patches that have a state.
  colonyMeans(at, state) {
    const shapes = this.shapes;
    const c = shapes.cells;
    this.colonySym.fill(0);
    this.colonyHost.fill(0);
    this.colonyLight.fill(0);
    this.colonyCount.fill(0);
    if (!state) return;
    for (let p = 0; p < shapes.nPatches; p++) {
      if (!at.has[p]) continue;
      const col = c.colony[shapes.patchCells[p]];
      this.colonyCount[col]++;
      this.colonySym[col] += at.sym[p];
      this.colonyHost[col] += at.host[p];
      for (let b = 0; b < NB; b++) this.colonyLight[NB * col + b] += at.light[NB * p + b];
    }
    for (let col = 0; col < this.colonyCount.length; col++) {
      const k = this.colonyCount[col];
      if (k === 0) continue;
      this.colonySym[col] /= k;
      this.colonyHost[col] /= k;
      for (let b = 0; b < NB; b++) this.colonyLight[NB * col + b] /= k;
    }
  }

  // Works out the four pixels' colours of cell i.
  colourCell(i) {
    this.cellOk[i] = 1;
    this.cellShown[i] = 0;
    const c = this.shapes.cells;
    const flags = c.flags[i];
    if (flags & FLAG_SOFT) return;
    const art = this.artOf[c.colony[i]];
    if (!art || !art.skeleton) return;
    const light = this.spectrum;
    let sym = 0;
    let host = 0;
    const dead = (flags & FLAG_DEAD) !== 0;
    if (dead) {
      this.placeLight(c.layer[i], c.x[i], c.y[i], light);
    } else if (flags & FLAG_PATCH) {
      const p = this.shapes.patchOfCell[i];
      if (!this.state || !this.at.has[p]) return;
      sym = this.at.sym[p];
      host = this.at.host[p];
      for (let b = 0; b < NB; b++) light[b] = this.at.light[NB * p + b];
    } else {
      const col = c.colony[i];
      if (this.colonyCount[col] === 0) return;
      sym = this.colonySym[col];
      host = this.colonyHost[col];
      for (let b = 0; b < NB; b++) light[b] = this.colonyLight[NB * col + b];
    }
    const glow = dead ? null : this.glowOf(art, light, host);
    const mask = art.tissueGlow;
    this.cellShown[i] = 1;
    const x0 = CORAL_PX * c.x[i];
    const y0 = CORAL_PX * c.y[i];
    for (let j = 0; j < CORAL_PX; j++) {
      for (let k = 0; k < CORAL_PX; k++) {
        const tp = ((y0 + j) % TILE) * TILE + ((x0 + k) % TILE);
        const t = tp * NB;
        const refl = dead ? art.skeleton.refl.subarray(t, t + NB) : tissueReflectance(art.skeleton.refl, t, art.tissue.refl, t, art.swatch, sym, this.refl);
        const g = glow && (!mask || mask.alpha[tp] > 0) ? glow : null;
        this.lit(light, refl, this.cellRgb, 12 * i + 3 * (j * CORAL_PX + k), g);
      }
    }
  }

  // Works out the colours and mask of tip t's sprite.
  colourTip(t) {
    this.tipOk[t] = 1;
    this.tipShown[t] = 0;
    const tip = this.shapes.tips[t];
    const art = this.artOf[tip.colony];
    const p = this.tipPatch[t];
    if (!art || !art.tip || !art.tip45 || p < 0 || !this.state || !this.at.has[p]) return;
    this.tipShown[t] = 1;
    const light = this.spectrum;
    for (let b = 0; b < NB; b++) light[b] = this.at.light[NB * p + b];
    const sym = this.at.sym[p];
    const glow = this.glowOf(art, light, this.at.host[p]);
    const diagonal = tip.dir === 1 || tip.dir === 2;
    const sprite = diagonal ? art.tip45 : art.tip;
    const mask = diagonal ? art.tip45Glow : art.tipGlow;
    const left = tip.dir === 2 ? TIP : 0;
    const x0 = CORAL_PX * tip.x + CORAL_PX / 2 - TIP / 2;
    const y0 = CORAL_PX * tip.y + CORAL_PX / 2 - TIP / 2;
    for (let j = 0; j < TIP; j++) {
      for (let i = 0; i < TIP; i++) {
        const s = t * TIP * TIP + j * TIP + i;
        const px = x0 + i;
        const py = y0 + j;
        const a = j * sprite.width + left + i;
        const inside = px >= 0 && py >= 0 && px < this.width && py < this.height && j < sprite.height;
        this.tipMask[s] = inside && sprite.alpha[a] > 0 ? 1 : 0;
        if (!this.tipMask[s]) continue;
        const k = ((py % TILE) * TILE + (px % TILE)) * NB;
        const refl = tissueReflectance(art.skeleton.refl, k, sprite.refl, a * NB, art.swatch, sym, this.refl);
        this.lit(light, refl, this.tipRgb, 3 * s, glow && (!mask || mask.alpha[a] > 0) ? glow : null);
      }
    }
  }

  // The light on a dead cell (coral cell x, y of `layer`) into `out`: the light picture's
  // value of its cell in the rock layer, the front face's light of its row in the front layer.
  placeLight(layer, x, y, out) {
    const cp = this.scene.cellPx;
    const cx = Math.floor((CORAL_PX * x) / cp);
    const cy = Math.floor((CORAL_PX * y) / cp);
    if (layer === 0 && this.lightPicture) {
      const at = (cy * this.scene.cellsWide + cx) * NB;
      for (let b = 0; b < NB; b++) out[b] = this.lightPicture[at + b];
    } else {
      const s = this.scene.scatter;
      for (let b = 0; b < NB; b++) out[b] = s * this.scene.rowLight[cy * NB + b];
    }
  }

  // The screen bytes of `refl` under `light` at out[at..at+2], with the emitted light `glow`
  // (light bytes per band, or null) added to the reflected; black without light.
  lit(light, refl, out, at, glow = null) {
    let any = false;
    for (let b = 0; b < NB; b++) if (light[b] !== 0) any = true;
    if (!any) {
      out[at] = out[at + 1] = out[at + 2] = 0;
      return;
    }
    this.scene.converter.shown(light, refl, this.lin, 0, glow);
    linearToBytes(this.lin, 1, out, at);
  }

  // The grain factor of each art pixel of the front layer's solid cells.
  frontGrainOf(kinds) {
    if (!kinds) return;
    const cp = this.scene.cellPx;
    const cw = this.scene.cellsWide;
    for (let py = 0; py < this.height; py++) {
      for (let px = 0; px < this.width; px++) {
        const kind = kinds[Math.floor(py / cp) * cw + Math.floor(px / cp)];
        if (kind !== ROCK && kind !== SAND) continue;
        this.frontGrain[py * this.width + px] = grainFactor(this.seed, px, py, this.grainAmount) *
          (kind === ROCK ? rockFactor(this.seed, px, py, this.texture) : 1);
      }
    }
  }

  // The colours of the front layer's solid pixels, from the scene's rowLight.
  colourFront(kinds) {
    this.frontN = 0;
    if (!kinds) return;
    const scene = this.scene;
    const cp = scene.cellPx;
    const cw = scene.cellsWide;
    const light = this.spectrum;
    const lin = this.lin;
    for (let y = 0; y < scene.cellsHigh; y++) {
      for (let b = 0; b < NB; b++) light[b] = scene.scatter * scene.rowLight[y * NB + b];
      let any = false;
      for (let b = 0; b < NB; b++) if (light[b] !== 0) any = true;
      for (let x = 0; x < cw; x++) {
        const kind = kinds[y * cw + x];
        if (kind !== ROCK && kind !== SAND) continue;
        if (any) scene.converter.shown(light, kind === ROCK ? REFLECTANCE.rock : REFLECTANCE.sand, lin, 0);
        else lin[0] = lin[1] = lin[2] = 0;
        for (let j = 0; j < cp; j++) {
          for (let i = 0; i < cp; i++) {
            const p = (cp * y + j) * this.width + cp * x + i;
            this.frontIdx[this.frontN] = p;
            linearToBytes(lin, this.frontGrain[p], this.frontRgb, 3 * this.frontN);
            this.frontN++;
          }
        }
      }
    }
  }
}

// The art of a colony of species `s`, form `f` (indices into hello's species): the materials
// of its pieces and its swatch's mean reflectance, or null when hello, SPRITES or the
// materials do not have them all. `skeleton` is null for a soft coral (plain white shows).
// `pigments` (fluorescence.js: formPigments) is null when no pigment of the form glows;
// `hostCm2` is the species' host carbon per m² of tissue at a host byte of 127. When a pigment
// glows, the glow masks SPRITES names for the form (`tissueGlow`, `tipGlow`, `tip45Glow`, and
// the polyp strips', cut with the strips into `polyps.glow`) must be there; null where it
// names none, and when nothing glows.
function artFor(hello, materials, s, f) {
  const species = hello.species && hello.species[s];
  const form = species && species.forms && species.forms[f];
  const kind = species && ART_OF_SPECIES[species.name];
  const names = kind && form && SPRITES[kind][form.name];
  if (!names || !materials) return null;
  const swatch = materials[names.swatch];
  if (!swatch) return null;
  const glowing = (form.pigments || []).some((p) => p.quantum_yield > 0);
  const art = {
    kind,
    names,
    swatch: meanReflectance(swatch),
    skeleton: null,
    tissue: null,
    tip: null,
    tip45: null,
    pigments: glowing ? formPigments(form.pigments, hello.band_centres_nm) : null,
    hostCm2: species.host_c_m2,
    tissueGlow: null,
    tipGlow: null,
    tip45Glow: null,
  };
  const all = (list) => list.every((m) => m);
  if (kind === "pocillopora") {
    for (const piece of ["skeleton", "tissue", "tip", "tip45"]) {
      art[piece] = materials[names[piece]] || null;
      if (!art[piece]) return null;
    }
    for (const piece of ["tissueGlow", "tipGlow", "tip45Glow"]) {
      if (!glowing || !names[piece]) continue;
      art[piece] = materials[names[piece]] || null;
      if (!art[piece]) return null;
    }
    const strips = STRIPS.map((lean) => materials[names.polyp[lean]]);
    const masks = glowing && names.polypGlow ? STRIPS.map((lean) => materials[names.polypGlow[lean]]) : null;
    if (!all(strips) || (masks && !all(masks))) return null;
    art.polyps = cut(strips.map((m, k) => [m, POLYP_FRAMES, masks ? masks[k] : null]));
  } else {
    art.white = WHITE;
    const stalk = [materials[names.stalk], materials[names.stalkBase], materials[names.stalkTop]];
    const pulse = STRIPS.map((lean) => materials[names.pulse[lean]]);
    const bud = materials[names.bud];
    if (!all(stalk) || !all(pulse) || !bud) return null;
    art.stalk = cut(stalk.map((m) => [m, 1]));
    art.crown = cut([...pulse.map((m) => [m, PULSE_FRAMES]), [bud, BUD_FRAMES]]);
  }
  for (const [piece, made] of [["polyps", art.polyps], ["stalk", art.stalk], ["crown", art.crown]]) {
    if (made && !made.frames) {
      tooManyColours(`${species.name} ${form.name} ${piece}`);
      return null;
    }
  }
  return art;
}

// The art pieces already named in a warning.
const warnedArt = new Set();

// Art with more colours than a palette index holds is not drawn: said once per piece on the
// console, so that new art fails loudly.
function tooManyColours(piece) {
  if (warnedArt.has(piece)) return;
  warnedArt.add(piece);
  console.warn(`the coral art of ${piece} has more than ${CLEAR - 1} colours; colonies of it are not drawn`);
}

// Strips (`[material, frames, mask]`, side by side) cut into frames of palette indices: `refl`
// holds the `k` distinct reflectances of their opaque pixels (16 each), `frames` per frame in
// order { w, h, idx } with idx the palette index of each pixel (row by row; CLEAR where
// transparent). `frames` is null when there are more colours than an index holds. With glow
// masks (a material of the strip's size, or null: none) a palette colour is also told apart
// by whether the mask covers its pixel (alpha above 0), and `glow` holds 1 per colour it
// covers; without a mask on any strip `glow` is null (the colours glow alike).
function cut(strips) {
  const seen = new Map();
  const refl = [];
  const glow = [];
  const frames = [];
  const masked = strips.some((s) => s[2]);
  for (const [m, n, mask] of strips) {
    const w = m.width / n;
    for (let f = 0; f < n; f++) {
      const idx = new Uint8Array(w * m.height).fill(CLEAR);
      for (let j = 0; j < m.height; j++) {
        for (let i = 0; i < w; i++) {
          const at = j * m.width + f * w + i;
          if (m.alpha[at] === 0) continue;
          const bands = m.refl.subarray(at * NB, at * NB + NB);
          const g = mask && mask.alpha[at] > 0 ? 1 : 0;
          const key = `${bands.join(",")}/${g}`;
          let k = seen.get(key);
          if (k === undefined) {
            k = refl.length;
            seen.set(key, k);
            refl.push(bands);
            glow.push(g);
          }
          idx[j * w + i] = k;
        }
      }
      frames.push({ w, h: m.height, idx });
    }
  }
  const out = new Float32Array(NB * refl.length);
  refl.forEach((r, k) => out.set(r, k * NB));
  return {
    k: refl.length,
    refl: out,
    glow: masked ? Uint8Array.from(glow) : null,
    frames: refl.length < CLEAR ? frames : null,
  };
}

// A stalk's layout: `x0` its left art pixel, `footY` its lowest pixel row, `topY` its
// highest, `rows` its height in pixel rows; per pixel (row r from the foot up, then column)
// the palette index of the stalk's pieces (`idx`: tile repeated from the foot up, base piece
// on the lowest 4 rows, top piece on the highest 4, which wins on a short stalk) and the
// patch of its cell (`patch`, -1 none; `patchAt(x, y)` finds it); the patches of its top
// row (`top`) and the one whose beat the crown follows (`beatPatch`, the first there, -1
// none); its flutter phase; per crown polyp its anchor (art pixels from `x0`, spread
// evenly over the stalk's width and CROWN_OVER either side) and beat phase, and the order
// they are drawn in (back to front, fixed per stalk).
function stalkLayout(st, art, patchAt) {
  const rows = CORAL_PX * st.height;
  const [tile, base, topPiece] = art.stalk.frames;
  const idx = new Uint8Array(rows * STALK_PX).fill(CLEAR);
  const patch = new Int32Array(rows * STALK_PX).fill(-1);
  for (let r = 0; r < rows; r++) {
    const cellY = st.baseY - Math.floor(r / CORAL_PX);
    let piece = tile;
    let j = tile.h - 1 - (r % tile.h);
    if (r >= rows - topPiece.h) {
      piece = topPiece;
      j = rows - 1 - r;
    } else if (r < base.h) {
      piece = base;
      j = base.h - 1 - r;
    }
    for (let c = 0; c < STALK_PX; c++) {
      if (c < piece.w) idx[r * STALK_PX + c] = piece.idx[j * piece.w + c];
      patch[r * STALK_PX + c] = patchAt(st.x + Math.floor(c / CORAL_PX), cellY);
    }
  }
  const topRow = st.baseY + 1 - st.height;
  const top = [];
  for (let c = 0; c < STALK_PX / CORAL_PX; c++) top.push(patchAt(st.x + c, topRow));
  const n = st.polyps;
  const span = STALK_PX + 2 * CROWN_OVER;
  const anchor = new Int16Array(n);
  const phases = new Float32Array(n);
  const depth = new Float32Array(n);
  for (let k = 0; k < n; k++) {
    anchor[k] = -CROWN_OVER + Math.floor(((k + 0.5) * span) / n);
    phases[k] = phaseOf(32 * st.x + k, st.baseY);
    depth[k] = phaseOf(32 * st.x + k, st.baseY + 65536);
  }
  const order = Array.from({ length: n }, (_, k) => k).sort((a, b) => depth[a] - depth[b]);
  return {
    colony: st.colony,
    art,
    x0: CORAL_PX * st.x,
    footY: CORAL_PX * st.baseY + CORAL_PX - 1,
    topY: CORAL_PX * topRow,
    rows,
    idx,
    patch,
    top,
    beatPatch: top.find((p) => p >= 0) ?? -1,
    phase: phaseOf(st.x, st.baseY),
    anchor,
    phases,
    order,
    crownRgb: new Uint8Array(3 * art.crown.k),
    crownOk: 0,
    crownShown: 0,
  };
}

// The mean reflectance of a material's opaque pixels.
function meanReflectance(m) {
  const out = new Float32Array(NB);
  let k = 0;
  for (let i = 0; i < m.width * m.height; i++) {
    if (m.alpha[i] === 0) continue;
    k++;
    for (let b = 0; b < NB; b++) out[b] += m.refl[i * NB + b];
  }
  if (k > 0) for (let b = 0; b < NB; b++) out[b] /= k;
  return out;
}

// The patch of the tip's colony nearest to the tip: searched in growing squares around it up
// to TIP_REACH cells, and among all of the colony's patches when none was found that near;
// -1 when it has none.
function nearestPatch(tip, shapes, byPlace, patches) {
  const c = shapes.cells;
  let best = -1;
  let bestD = Infinity;
  const consider = (p) => {
    const i = shapes.patchCells[p];
    const dx = c.x[i] - tip.x;
    const dy = c.y[i] - tip.y;
    const d = dx * dx + dy * dy;
    if (d < bestD) {
      bestD = d;
      best = p;
    }
  };
  for (let r = 0; r <= TIP_REACH; r++) {
    for (let dy = -r; dy <= r; dy++) {
      for (let dx = -r; dx <= r; dx++) {
        if (Math.max(Math.abs(dx), Math.abs(dy)) !== r) continue;
        const x = tip.x + dx;
        const y = tip.y + dy;
        if (x < 0 || y < 0) continue;
        const p = byPlace.get((tip.colony * 65536 + y) * 65536 + x);
        if (p !== undefined) consider(p);
      }
    }
    // every cell not yet looked at is more than r cells away
    if (best >= 0 && bestD <= r * r) return best;
  }
  patches.forEach(consider);
  return best;
}
