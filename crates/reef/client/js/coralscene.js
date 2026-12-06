// The tank's picture with its corals (pure: no DOM): the scene's pixels, and over them the
// corals of the rock layer, the front layer's sand and rock, and the front layer's corals.
//
// A coral cell (3 mm) is 2 x 2 art pixels at (2x, 2y). Within a layer the order is: skeleton
// and tissue, then the tips, then polyps and stalks with their crowns, which reach over
// neighbouring cells (`drawPolyps` and `drawStalks` do nothing yet). Soft coral cells (flag
// bit 1) are left out of the tissue pass: the stalks draw them.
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
// - a dead cell: the colony has no patches, so it is lit as the place it stands in: in the
//   rock layer by the light picture's value of its cell, in the front layer like the front
//   bed (below). This is picture only.
// A patch the page has no state for yet is not drawn.
//
// The front layer's solid cells (4 x 4 art pixels, kinds from the second half of the kinds
// picture) are sand or rock reflectance with the scene's grain (and the rock's texture),
// under `scatter × rowLight[y]`, the rule the scene uses for the bed's front face; no films
// (the front layer's are not streamed). Picture only, as `rowLight` is.
//
// Cost: the lit colour of a cell's pixels changes only when its patch's state bytes (`sym`,
// light) change, so it is worked out then and kept (`cellRgb`, `tipRgb`); a frame copies the
// scene's pixels and writes the kept colours. The front layer's pixels are worked out again
// only when the light picture or the kinds change. `draw` allocates nothing once the shapes
// are known.

import { SPRITES } from "./sprites.js";
import { REFLECTANCE, GRAIN, ROCK_TEXTURE, HOST_OVER_SKELETON, SYMBIONT_COVER } from "./palette.js";
import { grainFactor, rockFactor, linearToBytes } from "./scene.js";

const NB = 16;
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
    this.lin = new Float64Array(4);
    this.rgb = new Uint8Array(3);
    this.materials = materials;
    this.forget();
  }

  // New materials (sprites loaded again): everything is coloured anew with the next draw.
  setMaterials(materials) {
    this.materials = materials;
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
    for (let layer = 0; layer < 2; layer++) {
      if (layer === 1) this.drawFront();
      if (!shapes) continue;
      this.drawCells(layer);
      this.drawTips(layer);
      this.drawPolyps(layer, at, nowMs);
      this.drawStalks(layer, at, nowMs);
    }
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

  // Polyps of the layer's stony patches (Task 10).
  drawPolyps(_layer, _at, _nowMs) {}

  // Soft coral stalks with their crowns (Task 10).
  drawStalks(_layer, _at, _nowMs) {}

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
      this.lastSym.fill(0);
      this.lastLight.fill(0);
      this.lastHas.fill(0);
      this.colonyMeans(at, state);
    } else if (state !== this.seenState) {
      // the patches whose bytes changed, and the colonies they belong to
      const dirty = this.colonyDirty;
      dirty.fill(0);
      for (let p = 0; p < n; p++) {
        const has = state && at.has[p] ? 1 : 0;
        let same = has === this.lastHas[p] && (!has || at.sym[p] === this.lastSym[p]);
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
        dirty[cells.colony[i]] = 1;
      }
      this.colonyMeans(at, state);
      for (let i = 0; i < cells.n; i++) {
        if (dirty[cells.colony[i]] && !(cells.flags[i] & FLAG_PATCH)) this.cellOk[i] = 0;
      }
      for (let t = 0; t < shapes.tips.length; t++) if (dirty[shapes.tips[t].colony]) this.tipOk[t] = 0;
    }
    if (state !== this.seenState) {
      for (let p = 0; p < n; p++) {
        const has = state && at.has[p] ? 1 : 0;
        this.lastHas[p] = has;
        this.lastSym[p] = has ? at.sym[p] : 0;
        for (let b = 0; b < NB; b++) this.lastLight[NB * p + b] = has ? at.light[NB * p + b] : 0;
      }
      this.seenState = state;
    }
    if (lightChanged) for (let i = 0; i < cells.n; i++) if (cells.flags[i] & FLAG_DEAD) this.cellOk[i] = 0;
    this.state = state;
    this.at = at;
    for (let i = 0; i < cells.n; i++) if (!this.cellOk[i]) this.colourCell(i);
    for (let t = 0; t < shapes.tips.length; t++) if (!this.tipOk[t]) this.colourTip(t);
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
    this.colonyLight = new Float32Array(NB * nColonies);
    this.colonyCount = new Int32Array(nColonies);
    const np = shapes.nPatches;
    this.lastHas = new Uint8Array(np);
    this.lastSym = new Uint8Array(np);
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

  // Per colony, the mean `sym` and light of its patches that have a state.
  colonyMeans(at, state) {
    const shapes = this.shapes;
    const c = shapes.cells;
    this.colonySym.fill(0);
    this.colonyLight.fill(0);
    this.colonyCount.fill(0);
    if (!state) return;
    for (let p = 0; p < shapes.nPatches; p++) {
      if (!at.has[p]) continue;
      const col = c.colony[shapes.patchCells[p]];
      this.colonyCount[col]++;
      this.colonySym[col] += at.sym[p];
      for (let b = 0; b < NB; b++) this.colonyLight[NB * col + b] += at.light[NB * p + b];
    }
    for (let col = 0; col < this.colonyCount.length; col++) {
      const k = this.colonyCount[col];
      if (k === 0) continue;
      this.colonySym[col] /= k;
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
    const dead = (flags & FLAG_DEAD) !== 0;
    if (dead) {
      this.placeLight(c.layer[i], c.x[i], c.y[i], light);
    } else if (flags & FLAG_PATCH) {
      const p = this.shapes.patchOfCell[i];
      if (!this.state || !this.at.has[p]) return;
      sym = this.at.sym[p];
      for (let b = 0; b < NB; b++) light[b] = this.at.light[NB * p + b];
    } else {
      const col = c.colony[i];
      if (this.colonyCount[col] === 0) return;
      sym = this.colonySym[col];
      for (let b = 0; b < NB; b++) light[b] = this.colonyLight[NB * col + b];
    }
    this.cellShown[i] = 1;
    const x0 = CORAL_PX * c.x[i];
    const y0 = CORAL_PX * c.y[i];
    for (let j = 0; j < CORAL_PX; j++) {
      for (let k = 0; k < CORAL_PX; k++) {
        const t = (((y0 + j) % TILE) * TILE + ((x0 + k) % TILE)) * NB;
        const refl = dead ? art.skeleton.refl.subarray(t, t + NB) : tissueReflectance(art.skeleton.refl, t, art.tissue.refl, t, art.swatch, sym, this.refl);
        this.lit(light, refl, this.cellRgb, 12 * i + 3 * (j * CORAL_PX + k));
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
    const sprite = tip.dir === 1 || tip.dir === 2 ? art.tip45 : art.tip;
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
        this.lit(light, refl, this.tipRgb, 3 * s);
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

  // The screen bytes of `refl` under `light` at out[at..at+2]; black without light.
  lit(light, refl, out, at) {
    let any = false;
    for (let b = 0; b < NB; b++) if (light[b] !== 0) any = true;
    if (!any) {
      out[at] = out[at + 1] = out[at + 2] = 0;
      return;
    }
    this.scene.converter.shown(light, refl, this.lin, 0);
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
function artFor(hello, materials, s, f) {
  const species = hello.species && hello.species[s];
  const form = species && species.forms && species.forms[f];
  const kind = species && ART_OF_SPECIES[species.name];
  const names = kind && form && SPRITES[kind][form.name];
  if (!names || !materials) return null;
  const swatch = materials[names.swatch];
  if (!swatch) return null;
  const art = { kind, names, swatch: meanReflectance(swatch), skeleton: null, tissue: null, tip: null, tip45: null };
  if (kind === "pocillopora") {
    for (const piece of ["skeleton", "tissue", "tip", "tip45"]) {
      art[piece] = materials[names[piece]] || null;
      if (!art[piece]) return null;
    }
  } else {
    art.white = WHITE;
  }
  return art;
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
