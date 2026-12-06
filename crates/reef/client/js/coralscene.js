// Corals in the tank's picture (pure: no DOM). Fine cells of 3 mm become rounded, shaded
// bodies at the 1.5 mm art grain. A colony's body is rebuilt only when its shapes change;
// colour and face light are sampled smoothly from its patches. Living stony tissue also
// paints a thin crust on adjoining rock. Soft stalks follow their grown paths, lean with the
// colony's current and droop as their polyps withdraw. Crowns keep the simulated pulse.
//
// The page's draw(tank, corals, nowMs) remains accepted and drives the motes. The pure form is
// draw(scene, shapes, state, frame, timeS), where state is Corals.at(timeS × 1000). Both return
// the same reused RGBA pixel array. colonyAt uses the drawn bodies, front layer before rock.

import { SPRITES } from "./sprites.js";
import { Motes } from "./motes.js";
import {
  REFLECTANCE, GRAIN, ROCK_TEXTURE, HOST_OVER_SKELETON, SYMBIONT_COVER,
  FLUTTER_SHARE, BUD_BELOW, STALK_LEAN_SLIGHT, STALK_LEAN_STRONG,
} from "./palette.js";
import { grainFactor, rockFactor, linearToBytes } from "./scene.js";
import { bodyOf, shadeOf, sampleCells } from "./body.js";
import { DEPTH, project, scaleAt } from "./projection.js";
import { leanOf, phaseOf, flutter, polypFrame, beatFrame } from "./motion.js";
import { formPigments, hostReflectance, emitted } from "./fluorescence.js";

const NB = 16;
const LONGEST_STEP_MS = 1000;
const FLAG_PATCH = 1;
const FLAG_SOFT = 2;
const FLAG_DEAD = 8;
export const CORAL_PX = 2;
const ROCK = 1;
const SAND = 2;
const WHITE = new Float32Array(NB).fill(1);
const POLYP_FRAMES = 4;
const PULSE_FRAMES = 6;
const BUD_FRAMES = 3;
const STRIPS = ["upright", "slight", "strong"];
const STRIP_OF = { upright: 0, slight: 1, strong: 2 };
const STALK_PX = 6;
const CROWN_OVER = 3;
const FLUTTER_ABOVE = Math.cos(Math.PI * FLUTTER_SHARE);
const CLEAR = 255;
const CRUST_PX = 3;
const CRUST_SHARE = 0.6;
const DROOP = 0.3;
const CHANNELS = 35;
const LIGHT_AT = 16;
const HOST_AT = 32;
const KNOWN_AT = 33;
const LIVING_AT = 34;

export const ART_OF_SPECIES = { pocillopora_damicornis: "pocillopora", pulsing_xenia: "xenia" };

export function materialsOf(sprites, materialOf, reflectanceOf) {
  const out = {};
  for (const [name, sprite] of Object.entries(sprites)) out[name] = materialOf(sprite, reflectanceOf);
  return out;
}

// The simulated tissue blend in 16 bands. The host's pigment transmission lies over the
// skeleton, then the symbiont swatch covers it by the patch's symbiont density.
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

// The server's soft::polyps rule from the path, with the species' own cap when it carries one.
// No other species' cap is assumed when the field is absent.
export function polypCount(stalk, species) {
  const steps = stalk.steps || stalk;
  const cap = species && (species.soft?.polyps_max ?? species.polyps_max);
  const n = 2 + Math.floor(steps.length / 2);
  return Math.max(0, Math.min(n, cap === undefined ? n : Math.floor(cap)));
}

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
  constructor(scene, hello, materials, options = {}) {
    this.scene = scene;
    this.hello = hello;
    this.width = scene.width;
    this.height = scene.height;
    this.pixels = new Uint8ClampedArray(scene.pixels.length);
    for (let i = 3; i < this.pixels.length; i += 4) this.pixels[i] = 255;
    this.grainAmount = options.grain ?? GRAIN;
    this.texture = options.rockTexture ?? ROCK_TEXTURE;
    this.shading = options.shading ?? 1;
    this.seed = Number(hello.cfg.seed);
    const n = this.width * this.height;
    this.frontIdx = new Int32Array(n);
    this.frontRgb = new Uint8Array(3 * n);
    this.frontN = 0;
    this.frontGrain = new Float32Array(n);
    this.hitColony = [new Int32Array(n), new Int32Array(n)];
    this.hitStalk = [new Int32Array(n), new Int32Array(n)];
    this.refl = new Float32Array(NB);
    this.host = new Float32Array(NB);
    this.light = new Float32Array(NB);
    this.sample = new Float32Array(CHANNELS);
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

  get moving() {
    return this.motes.count > 0;
  }

  setMaterials(materials) {
    this.materials = materials;
    this.moteColours.clear();
    this.forget();
  }

  forget() {
    this.seenShapes = null;
    this.seenFrame = null;
    this.seenState = undefined;
    this.seenSceneLight = null;
    this.seenSceneKinds = null;
    this.seenFrontKinds = undefined;
    this.seenValueLight = null;
    this.artKey = "";
    this.artOf = [];
    this.rows = [];
    this.shapes = null;
    this.bodies = [];
    this.stalkBodies = [];
  }

  // Both the page's old call and the pure five-argument interface draw into the same pixels.
  draw(scene, shapes, state, frame, timeS) {
    let tank = null;
    if (scene && scene.hello && shapes && typeof shapes.at === "function") {
      tank = scene;
      const corals = shapes;
      const nowMs = state;
      this.stepMotes(tank, corals, nowMs);
      state = corals.at(nowMs);
      shapes = corals.shapes;
      frame = tank.frame;
      timeS = nowMs / 1000;
      scene = this.scene;
      this.lightPicture = tank.light;
      this.rawState = corals.state;
    } else {
      this.scene = scene;
      this.lightPicture = null;
      this.rawState = state?.light || state;
      this.width = scene.width;
      this.height = scene.height;
    }
    this.render(shapes, state, frame, timeS, tank);
    return this.pixels;
  }

  render(shapes, state, frame, _timeS, tank) {
    const scene = this.scene;
    this.pixels.set(scene.pixels);
    this.hitColony[0].fill(0);
    this.hitColony[1].fill(0);
    this.hitStalk[0].fill(0);
    this.hitStalk[1].fill(0);
    const rows = frame?.colonies || [];
    this.resolveArt(rows);
    if (shapes !== this.seenShapes) {
      if (shapes) this.index(shapes);
      this.seenShapes = shapes;
      this.seenState = undefined;
    }
    this.state = state;
    const lightChanged = scene.seenLight !== this.seenSceneLight || scene.kinds !== this.seenSceneKinds ||
      (tank?.frontKinds ?? null) !== this.seenFrontKinds;
    if (lightChanged) {
      const front = tank?.frontKinds ?? null;
      if (front !== this.seenFrontKinds) this.frontGrainOf(front);
      this.seenSceneLight = scene.seenLight;
      this.seenSceneKinds = scene.kinds;
      this.seenFrontKinds = front;
      this.colourFront(front);
    }
    if (shapes && (this.rawState !== this.seenState || scene.seenLight !== this.seenValueLight || this.valuesDirty)) {
      this.colourBodies();
      this.seenState = this.rawState;
      this.seenValueLight = scene.seenLight;
      this.valuesDirty = false;
    }
    this.drawLayer(0);
    this.drawAdrift(rows, false);
    if (tank) this.drawMotes(tank);
    this.drawFront();
    this.drawLayer(1);
    this.drawAdrift(rows, true);
  }

  // The colony and stalk at a picture pixel. The front layer wins; a soft pixel names its stalk.
  colonyAt(px, py) {
    const x = Math.floor(px), y = Math.floor(py);
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return null;
    const at = y * this.width + x;
    for (const layer of [1, 0]) {
      const col = this.hitColony[layer][at] - 1;
      if (col < 0) continue;
      const stalk = this.hitStalk[layer][at] - 1;
      return { colony: col, stalk: stalk < 0 ? null : stalk };
    }
    return null;
  }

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
    motes.setWater(tank);
    motes.step(dt);
  }

  drawMotes(tank) {
    const mats = this.materials;
    if (!mats || !tank.light || this.motes.count === 0) return;
    if (tank.light !== this.moteLight) {
      this.moteLight = tank.light;
      this.moteColours.clear();
    }
    this.motes.draw(this.pixels, this.scene, (m, kind) => {
      const mat = mats[SPRITES.motes[kind][m.sprite]];
      if (!mat) return null;
      const cell = Math.floor(m.y) * this.hello.width + Math.floor(m.x);
      const key = cell * 8 + (kind === "cell" ? 4 : 0) + m.sprite;
      let rgb = this.moteColours.get(key);
      if (!rgb) {
        const lit = this.moteRgb(mat, tank.light, cell);
        const sum = [0, 0, 0];
        let n = 0;
        for (let i = 0; i < mat.width * mat.height; i++) {
          if (mat.alpha[i] < 128) continue;
          for (let k = 0; k < 3; k++) sum[k] += lit[3 * i + k];
          n++;
        }
        rgb = n > 0 ? sum.map((v) => Math.round(v / n)) : null;
        this.moteColours.set(key, rgb);
      }
      return rgb;
    });
  }

  moteRgb(mat, light, cell) {
    const spectrum = new Float32Array(NB);
    for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
    const out = new Uint8Array(3 * mat.width * mat.height);
    for (let i = 0; i < mat.width * mat.height; i++) {
      this.lit(spectrum, mat.refl.subarray(NB * i, NB * i + NB), 1, null);
      out.set(this.rgb, 3 * i);
    }
    return out;
  }

  resolveArt(rows) {
    const key = rows.map((r) => `${r.species}/${r.form}`).join(",");
    if (key === this.artKey && this.artOf.length === rows.length) return;
    this.artKey = key;
    this.rows = rows;
    this.artOf = rows.map((r) => artFor(this.hello, this.materials, r.species, r.form));
    this.valuesDirty = true;
  }

  index(shapes) {
    this.shapes = shapes;
    const c = shapes.cells;
    let nColonies = 0;
    for (let i = 0; i < c.n; i++) nColonies = Math.max(nColonies, c.colony[i] + 1);
    for (const st of shapes.stalks) nColonies = Math.max(nColonies, st.colony + 1);
    for (const tip of shapes.tips) nColonies = Math.max(nColonies, tip.colony + 1);
    this.colonyLayer = new Uint8Array(nColonies);
    const byColony = Array.from({ length: nColonies }, () => []);
    for (let i = 0; i < c.n; i++) {
      const col = c.colony[i];
      this.colonyLayer[col] = c.layer[i];
      byColony[col].push(i);
    }
    this.bodies = byColony.map((list, col) => {
      const stony = list.filter((i) => !(c.flags[i] & FLAG_SOFT));
      return stony.length ? this.makeBody(col, null, stony, this.colonyLayer[col]) : null;
    });
    const groups = shapes.stalks.map(() => []);
    for (let i = 0; i < c.n; i++) {
      if (!(c.flags[i] & FLAG_SOFT)) continue;
      let best = -1, bestD = Infinity;
      for (let k = 0; k < shapes.stalks.length; k++) {
        const st = shapes.stalks[k];
        if (st.colony !== c.colony[i]) continue;
        for (const [x, y] of st.steps) {
          const d = (c.x[i] - x) ** 2 + (c.y[i] - y) ** 2;
          if (d < bestD) { bestD = d; best = k; }
        }
      }
      if (best >= 0) groups[best].push(i);
    }
    this.stalkBodies = shapes.stalks.map((st, k) => groups[k].length ?
      this.makeBody(st.colony, k, groups[k], this.colonyLayer[st.colony]) : null);
    this.valuesDirty = true;
  }

  makeBody(colony, stalk, cellIndices, layer) {
    const c = this.shapes.cells;
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const i of cellIndices) {
      minX = Math.min(minX, c.x[i]); maxX = Math.max(maxX, c.x[i]);
      minY = Math.min(minY, c.y[i]); maxY = Math.max(maxY, c.y[i]);
    }
    minX = Math.max(0, minX - 1); minY = Math.max(0, minY - 1);
    maxX += 1; maxY += 1;
    const cw = maxX - minX + 1, ch = maxY - minY + 1;
    const mask = new Uint8Array(cw * ch);
    for (const i of cellIndices) mask[(c.y[i] - minY) * cw + c.x[i] - minX] = 1;
    const depth = layer === 1 ? DEPTH.front : DEPTH.rock;
    const pxPerCell = CORAL_PX * scaleAt(depth);
    const body = bodyOf(mask, cw, ch, pxPerCell, { below: 0, seed: this.seed + colony * 131 + (stalk ?? 0) });
    const [left, top] = project(this.width, minX * CORAL_PX, minY * CORAL_PX, depth).map(Math.round);
    const out = {
      colony, stalk, layer, depth, minX, minY, cw, ch, mask, body, pxPerCell,
      shade: shadeOf(body, { strength: this.shading }), left, top, cellIndices,
      values: new Float32Array(cw * ch * CHANNELS), living: 0,
    };
    if (stalk !== null) this.layoutStalk(out, this.shapes.stalks[stalk]);
    return out;
  }

  layoutStalk(out, st) {
    const c = this.shapes.cells;
    out.steps = st.steps;
    out.progress = new Float32Array(out.body.inside.length);
    for (let y = 0; y < out.body.h; y++) for (let x = 0; x < out.body.w; x++) {
      const o = y * out.body.w + x;
      if (!out.body.inside[o]) continue;
      const gx = out.minX + (x + 0.5) / out.pxPerCell;
      const gy = out.minY + (y + 0.5) / out.pxPerCell;
      let best = 0, bestD = Infinity;
      for (let k = 0; k < st.steps.length; k++) {
        const d = (gx - st.steps[k][0] - 0.5) ** 2 + (gy - st.steps[k][1] - 0.5) ** 2;
        if (d < bestD) { bestD = d; best = k; }
      }
      out.progress[o] = st.steps.length <= 1 ? 1 : best / (st.steps.length - 1);
    }
    out.patches = out.cellIndices.filter((i) => (c.flags[i] & FLAG_PATCH) !== 0).map((i) => this.shapes.patchOfCell[i]);
    const end = st.steps[st.steps.length - 1];
    out.topPatches = out.cellIndices.filter((i) => c.x[i] === end[0] && c.y[i] === end[1] && (c.flags[i] & FLAG_PATCH)).map((i) => this.shapes.patchOfCell[i]);
    if (out.topPatches.length === 0) out.topPatches = out.patches.slice(-1);
    out.phase = phaseOf(st.steps[0][0], st.steps[0][1]);
    out.pathLength = 0;
    for (let k = 1; k < st.steps.length; k++) out.pathLength += Math.hypot(st.steps[k][0] - st.steps[k - 1][0], st.steps[k][1] - st.steps[k - 1][1]);
  }

  hasPatch(p) {
    return p >= 0 && this.state && (!this.state.has || this.state.has[p]);
  }

  meanPatches(patches, col) {
    let n = 0, sym = 0, host = 0;
    const light = new Float32Array(NB);
    for (const p of patches) {
      if (!this.hasPatch(p)) continue;
      n++;
      sym += this.state.sym[p];
      host += this.state.host[p];
      for (let b = 0; b < NB; b++) light[b] += this.state.light[NB * p + b];
    }
    if (n === 0 && col >= 0) {
      const all = [];
      for (let p = 0; p < this.shapes.nPatches; p++) {
        const i = this.shapes.patchCells[p];
        if (this.shapes.cells.colony[i] === col) all.push(p);
      }
      if (all.length !== patches.length) return this.meanPatches(all, -1);
    }
    if (n === 0) return null;
    for (let b = 0; b < NB; b++) light[b] /= n;
    return { sym: sym / n, host: host / n, light };
  }

  colourBodies() {
    if (!this.shapes) return;
    for (const body of [...this.bodies, ...this.stalkBodies]) {
      if (!body) continue;
      body.values.fill(0);
      body.living = 0;
      const art = this.artOf[body.colony];
      if (!art) continue;
      const c = this.shapes.cells;
      const mean = this.meanPatches(Array.from({ length: this.shapes.nPatches }, (_, p) => p).filter((p) => {
        const i = this.shapes.patchCells[p];
        return c.colony[i] === body.colony;
      }), -1);
      for (const i of body.cellIndices) {
        const x = c.x[i] - body.minX, y = c.y[i] - body.minY;
        const at = (y * body.cw + x) * CHANNELS;
        const dead = (c.flags[i] & FLAG_DEAD) !== 0;
        let info;
        if (dead) {
          info = { sym: 0, host: 0, light: this.placeLight(c.layer[i], c.x[i], c.y[i]) };
        } else {
          const p = this.shapes.patchOfCell[i];
          info = (c.flags[i] & FLAG_PATCH) && this.hasPatch(p) ? {
            sym: this.state.sym[p], host: this.state.host[p],
            light: this.state.light.subarray(NB * p, NB * p + NB),
          } : mean;
        }
        if (!info) continue;
        const hostCm2 = dead ? 0 : (info.host / 127) * art.hostCm2;
        const skel = art.kind === "pocillopora" ? REFLECTANCE.sand : WHITE;
        if (dead) body.values.set(skel, at);
        else {
          hostReflectance(art.pigments, hostCm2, this.host);
          tissueReflectance(skel, 0, this.host, 0, art.swatch, info.sym, this.refl);
          body.values.set(this.refl, at);
          body.living++;
        }
        for (let b = 0; b < NB; b++) body.values[at + LIGHT_AT + b] = info.light[b];
        body.values[at + HOST_AT] = hostCm2;
        body.values[at + KNOWN_AT] = 1;
        body.values[at + LIVING_AT] = dead ? 0 : 1;
      }
    }
  }

  drawLayer(layer) {
    if (!this.shapes) return;
    for (const body of this.bodies) {
      if (!body || body.layer !== layer || !this.artOf[body.colony]) continue;
      if (layer === 0 && body.living > 0) this.drawCrust(body);
      this.drawBody(body, null);
    }
    for (const body of this.stalkBodies) {
      if (!body || body.layer !== layer || !this.artOf[body.colony]) continue;
      const motion = this.stalkMotion(body);
      this.drawBody(body, motion);
      this.drawCrown(body, motion);
    }
    this.drawPolyps(layer);
  }

  drawBody(body, motion) {
    for (let y = 0; y < body.body.h; y++) for (let x = 0; x < body.body.w; x++) {
      const o = y * body.body.w + x;
      if (!body.body.inside[o]) continue;
      sampleCells(body.values, CHANNELS, body.mask, body.cw, body.ch, body.pxPerCell, x, y, this.sample);
      if (this.sample[KNOWN_AT] < 0.5) continue;
      const progress = motion ? body.progress[o] : 0;
      const px = body.left + x + (motion ? Math.round(motion.lean * progress) : 0);
      const py = body.top + y + (motion ? Math.round(motion.droop * progress * progress) : 0);
      this.currentColony = body.colony;
      this.fillLightRefl();
      const glow = this.sample[LIVING_AT] >= 0.5 && (px * 3 + py * 5) % 7 === 0 ? this.sampleGlow() : null;
      this.writeSample(px, py, body.depth, body.shade[o], glow, body.colony, body.stalk);
    }
  }

  sampleGlow() {
    const art = this.artOf[this.currentColony];
    return art && art.glowing ? emitted(this.light, art.pigments, this.sample[HOST_AT], this.glow, this.hello.band_full_umol) : null;
  }

  writeSample(px, py, depth, shade, glow, colony, stalk) {
    this.writeLit(px, py, depth, shade, glow, colony, stalk);
  }

  drawCrust(body) {
    const scene = this.scene;
    for (let py = Math.max(0, body.top - CRUST_PX); py < Math.min(this.height, body.top + body.body.h + CRUST_PX); py++) {
      for (let px = Math.max(0, body.left - CRUST_PX); px < Math.min(this.width, body.left + body.body.w + CRUST_PX); px++) {
        if (scene.faceAt(px, py) !== "rockface") continue;
        let best = -1, bestD = Infinity, bx = 0, by = 0;
        for (let y = Math.max(0, py - body.top - CRUST_PX); y <= Math.min(body.body.h - 1, py - body.top + CRUST_PX); y++) {
          for (let x = Math.max(0, px - body.left - CRUST_PX); x <= Math.min(body.body.w - 1, px - body.left + CRUST_PX); x++) {
            if (!body.body.inside[y * body.body.w + x]) continue;
            const d = (body.left + x - px) ** 2 + (body.top + y - py) ** 2;
            if (d < bestD) { bestD = d; best = y * body.body.w + x; bx = x; by = y; }
          }
        }
        if (best < 0 || bestD > CRUST_PX * CRUST_PX) continue;
        sampleCells(body.values, CHANNELS, body.mask, body.cw, body.ch, body.pxPerCell, bx, by, this.sample);
        if (this.sample[KNOWN_AT] < 0.5 || this.sample[LIVING_AT] < 0.5) continue;
        this.currentColony = body.colony;
        this.fillLightRefl();
        this.lit(this.light, this.refl, 1, null);
        const colour = scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], py, body.depth);
        const at = 4 * (py * this.width + px);
        for (let k = 0; k < 3; k++) this.pixels[at + k] = Math.round((1 - CRUST_SHARE) * this.pixels[at + k] + CRUST_SHARE * colour[k]);
        this.hitColony[body.layer][py * this.width + px] = body.colony + 1;
        this.hitStalk[body.layer][py * this.width + px] = 0;
      }
    }
  }

  fillLightRefl() {
    for (let b = 0; b < NB; b++) {
      this.light[b] = this.sample[LIGHT_AT + b];
      this.refl[b] = this.sample[b];
    }
  }

  lit(light, refl, shade, glow) {
    this.scene.converter.shown(light, refl, this.lin, 0, glow);
    linearToBytes(this.lin, shade, this.rgb, 0);
  }

  writeLit(px, py, depth, shade, glow, colony, stalk) {
    if (px < 0 || py < 0 || px >= this.width || py >= this.height) return;
    this.currentColony = colony;
    this.fillLightRefl();
    this.lit(this.light, this.refl, shade, glow);
    const c = this.scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], py, depth);
    const at = 4 * (py * this.width + px);
    this.pixels[at] = Math.round(c[0]); this.pixels[at + 1] = Math.round(c[1]); this.pixels[at + 2] = Math.round(c[2]);
    const layer = depth === DEPTH.front ? 1 : 0;
    this.hitColony[layer][py * this.width + px] = colony + 1;
    this.hitStalk[layer][py * this.width + px] = stalk === null ? 0 : stalk + 1;
  }

  stripOf(col, phase) {
    const flow = this.state?.colonyFlow || [];
    const vx = 2 * col < flow.length ? flow[2 * col] : 0;
    const lean = leanOf(vx);
    let strip = STRIP_OF[lean.strip];
    if (strip > 0 && flutter(phase, this.state.flutterMs[col], vx) > FLUTTER_ABOVE) strip--;
    return { strip, sign: lean.mirrored ? -1 : 1, vx };
  }

  stalkMotion(body) {
    const { strip, sign } = this.stripOf(body.colony, body.phase);
    const length = Math.max(1, body.pathLength * CORAL_PX * scaleAt(body.depth));
    const lean = strip === 0 ? 0 : sign * (strip === 1 ? STALK_LEAN_SLIGHT : STALK_LEAN_STRONG) * length;
    let ext = 0, n = 0;
    for (const p of body.patches) if (this.hasPatch(p)) { ext += this.state.ext[p]; n++; }
    ext = n ? ext / n : 1;
    return { lean, droop: DROOP * length * (1 - ext), strip, sign, length };
  }

  drawCrown(body, motion) {
    const art = this.artOf[body.colony];
    const info = this.meanPatches(body.topPatches, body.colony);
    if (!info || body.topPatches.length === 0) return;
    const rgb = new Uint8Array(3 * art.crown.k);
    this.colourPalette(art.crown, art, info, rgb);
    let ext = 0, n = 0;
    for (const p of body.topPatches) if (this.hasPatch(p)) { ext += this.state.ext[p]; n++; }
    ext = n ? ext / n : 1;
    const beatPatch = body.topPatches.find((p) => this.hasPatch(p)) ?? -1;
    if (beatPatch < 0) return;
    const bud = ext < BUD_BELOW;
    const mirror = !bud && motion.strip > 0 && motion.sign < 0;
    const end = body.steps[body.steps.length - 1];
    const [ex, ey0] = project(this.width, CORAL_PX * end[0] + 1, CORAL_PX * end[1], body.depth);
    const exShift = Math.round(ex + motion.lean), ey = Math.round(ey0 + motion.droop);
    const count = polypCount({ steps: body.steps }, this.hello.species[this.rows[body.colony].species]);
    const span = STALK_PX + 2 * CROWN_OVER;
    for (let q = 0; q < count; q++) {
      const phase = phaseOf(32 * body.steps[0][0] + q, body.steps[0][1]);
      const fr = bud ? art.crown.frames[STRIPS.length * PULSE_FRAMES + polypFrame(ext, BUD_FRAMES)] :
        art.crown.frames[motion.strip * PULSE_FRAMES + beatFrame(this.state.beatMs[beatPatch], phase, PULSE_FRAMES)];
      const anchor = -CROWN_OVER + Math.floor(((q + 0.5) * span) / count);
      const attach = fr.w >> 1;
      const left = exShift + Math.round((anchor - (mirror ? fr.w - 1 - attach : attach)) * scaleAt(body.depth));
      const top = ey - Math.round((fr.h - 1) * scaleAt(body.depth));
      this.blit(fr, left, top, mirror, rgb, 0, scaleAt(body.depth), body.colony, body.stalk, body.depth);
    }
  }

  drawPolyps(layer) {
    const c = this.shapes.cells;
    for (let p = 0; p < this.shapes.nPatches; p++) {
      const i = this.shapes.patchCells[p];
      if (c.layer[i] !== layer || (c.flags[i] & FLAG_SOFT) || (c.flags[i] & FLAG_DEAD) || !this.hasPatch(p)) continue;
      const col = c.colony[i], art = this.artOf[col];
      if (!art || art.kind !== "pocillopora") continue;
      const { strip, sign } = this.stripOf(col, phaseOf(c.x[i], c.y[i]));
      const mirror = strip > 0 && sign < 0;
      const fr = art.polyps.frames[strip * POLYP_FRAMES + polypFrame(this.state.ext[p], POLYP_FRAMES)];
      const info = { sym: this.state.sym[p], host: this.state.host[p], light: this.state.light.subarray(NB * p, NB * p + NB) };
      const rgb = new Uint8Array(3 * art.polyps.k);
      this.colourPalette(art.polyps, art, info, rgb);
      const [x, y] = project(this.width, CORAL_PX * c.x[i] + 1, CORAL_PX * c.y[i] + 1, layer === 1 ? DEPTH.front : DEPTH.rock);
      const scale = scaleAt(layer === 1 ? DEPTH.front : DEPTH.rock);
      this.blit(fr, Math.round(x - (fr.w >> 1) * scale), Math.round(y - (fr.h >> 1) * scale), mirror,
        rgb, 0, scale, col, null, layer === 1 ? DEPTH.front : DEPTH.rock);
    }
  }

  colourPalette(pal, art, info, out) {
    const hostCm2 = (info.host / 127) * art.hostCm2;
    hostReflectance(art.pigments, hostCm2, this.host);
    const skel = art.kind === "pocillopora" ? REFLECTANCE.sand : WHITE;
    const glow = art.glowing ? emitted(info.light, art.pigments, hostCm2, this.glow, this.hello.band_full_umol) : null;
    for (let k = 0; k < pal.k; k++) {
      const refl = tissueReflectance(skel, 0, pal.refl, k * NB, art.swatch, info.sym, new Float32Array(NB));
      this.lit(info.light, refl, 1, glow);
      out.set(this.rgb, 3 * k);
    }
  }

  blit(fr, x0, y0, mirror, rgb, base, scale, colony, stalk, depth) {
    const w = Math.max(1, Math.round(fr.w * scale)), h = Math.max(1, Math.round(fr.h * scale));
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
      const sx = Math.min(fr.w - 1, Math.floor(i / scale)), sy = Math.min(fr.h - 1, Math.floor(j / scale));
      const idx = fr.idx[sy * fr.w + (mirror ? fr.w - 1 - sx : sx)];
      if (idx === CLEAR) continue;
      this.pixelsAtBlit(x0 + i, y0 + j, rgb, base + 3 * idx, depth, colony, stalk);
    }
  }

  pixelsAtBlit(x, y, rgb, from, depth, colony, stalk) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const c = this.scene.hazed(rgb[from], rgb[from + 1], rgb[from + 2], y, depth);
    const at = 4 * (y * this.width + x);
    this.pixels[at] = Math.round(c[0]); this.pixels[at + 1] = Math.round(c[1]); this.pixels[at + 2] = Math.round(c[2]);
    const layer = depth === DEPTH.front ? 1 : 0;
    this.hitColony[layer][y * this.width + x] = colony + 1;
    this.hitStalk[layer][y * this.width + x] = stalk === null ? 0 : stalk + 1;
  }

  drawAdrift(rows, front) {
    for (let col = 0; col < rows.length; col++) {
      const row = rows[col], drift = row.adrift;
      if (!drift || (drift.depth < 0.3) !== front) continue;
      const art = this.artOf[col];
      if (!art || art.kind !== "xenia") continue;
      const fr = art.crown.frames[STRIPS.length * PULSE_FRAMES];
      const scale = scaleAt(drift.depth);
      const [x, y] = project(this.width, drift.x * this.scene.cellPx, drift.y * this.scene.cellPx, drift.depth);
      const light = this.placeLight(drift.depth < 0.3 ? 1 : 0, Math.floor(2 * drift.x), Math.floor(2 * drift.y));
      const rgb = new Uint8Array(3 * art.crown.k);
      this.colourPalette(art.crown, art, { sym: 255, host: 127, light }, rgb);
      this.blit(fr, Math.round(x - (fr.w >> 1) * scale), Math.round(y - (fr.h >> 1) * scale), false,
        rgb, 0, scale, col, null, drift.depth);
    }
  }

  placeLight(layer, x, y) {
    const out = new Float32Array(NB);
    const cp = this.scene.cellPx;
    const cx = Math.max(0, Math.min(this.scene.cellsWide - 1, Math.floor((CORAL_PX * x) / cp)));
    const cy = Math.max(0, Math.min(this.scene.cellsHigh - 1, Math.floor((CORAL_PX * y) / cp)));
    const picture = this.lightPicture || this.scene.seenLight;
    if (layer === 0 && picture) {
      const gain = this.lightPicture ? 1 : this.scene.seenGain || 1;
      const at = (cy * this.scene.cellsWide + cx) * NB;
      for (let b = 0; b < NB; b++) out[b] = picture[at + b] / gain;
    } else {
      for (let b = 0; b < NB; b++) out[b] = this.scene.scatter * this.scene.rowLight[cy * NB + b];
    }
    return out;
  }

  drawFront() {
    const px = this.pixels;
    for (let k = 0; k < this.frontN; k++) {
      const at = this.frontIdx[k] * 4;
      px[at] = this.frontRgb[3 * k]; px[at + 1] = this.frontRgb[3 * k + 1]; px[at + 2] = this.frontRgb[3 * k + 2];
    }
  }

  frontGrainOf(kinds) {
    if (!kinds) return;
    const cp = this.scene.cellPx, cw = this.scene.cellsWide;
    for (let py = 0; py < this.height; py++) for (let px = 0; px < this.width; px++) {
      const kind = kinds[Math.floor(py / cp) * cw + Math.floor(px / cp)];
      if (kind !== ROCK && kind !== SAND) continue;
      this.frontGrain[py * this.width + px] = grainFactor(this.seed, px, py, this.grainAmount) *
        (kind === ROCK ? rockFactor(this.seed, px, py, this.texture) : 1);
    }
  }

  colourFront(kinds) {
    this.frontN = 0;
    if (!kinds) return;
    const scene = this.scene, cp = scene.cellPx, cw = scene.cellsWide;
    const light = new Float32Array(NB);
    for (let y = 0; y < scene.cellsHigh; y++) {
      for (let b = 0; b < NB; b++) light[b] = scene.scatter * scene.rowLight[y * NB + b];
      for (let x = 0; x < cw; x++) {
        const kind = kinds[y * cw + x];
        if (kind !== ROCK && kind !== SAND) continue;
        scene.converter.shown(light, kind === ROCK ? REFLECTANCE.rock : REFLECTANCE.sand, this.lin, 0);
        for (let j = 0; j < cp; j++) for (let i = 0; i < cp; i++) {
          const p = (cp * y + j) * this.width + cp * x + i;
          this.frontIdx[this.frontN] = p;
          linearToBytes(this.lin, this.frontGrain[p], this.frontRgb, 3 * this.frontN);
          this.frontN++;
        }
      }
    }
  }
}

function artFor(hello, materials, s, f) {
  const species = hello.species && hello.species[s];
  const form = species && species.forms && species.forms[f];
  const kind = species && ART_OF_SPECIES[species.name];
  const names = kind && form && SPRITES[kind][form.name];
  if (!names || !materials) return null;
  const swatch = materials[names.swatch];
  if (!swatch) return null;
  const pigments = formPigments(form.pigments, hello.band_centres_nm);
  const art = {
    kind, swatch: meanReflectance(swatch), pigments, hostCm2: species.host_c_m2,
    glowing: (form.pigments || []).some((p) => p.quantum_yield > 0),
  };
  const all = (list) => list.every((m) => m);
  if (kind === "pocillopora") {
    const strips = STRIPS.map((lean) => materials[names.polyp[lean]]);
    if (!all(strips)) return null;
    art.polyps = cut(strips.map((m) => [m, POLYP_FRAMES]));
    if (!art.polyps.frames) return null;
  } else {
    const pulse = STRIPS.map((lean) => materials[names.pulse[lean]]);
    const bud = materials[names.bud];
    if (!all(pulse) || !bud) return null;
    art.crown = cut([...pulse.map((m) => [m, PULSE_FRAMES]), [bud, BUD_FRAMES]]);
    if (!art.crown.frames) return null;
  }
  return art;
}

// Horizontal sprite strips become frames of palette indices and their 16-band reflectances.
function cut(strips) {
  const seen = new Map(), refl = [], frames = [];
  for (const [m, n] of strips) {
    const w = m.width / n;
    for (let f = 0; f < n; f++) {
      const idx = new Uint8Array(w * m.height).fill(CLEAR);
      for (let y = 0; y < m.height; y++) for (let x = 0; x < w; x++) {
        const at = y * m.width + f * w + x;
        if (m.alpha[at] === 0) continue;
        const bands = m.refl.subarray(at * NB, at * NB + NB);
        const key = bands.join(",");
        let k = seen.get(key);
        if (k === undefined) { k = refl.length; seen.set(key, k); refl.push(bands); }
        idx[y * w + x] = k;
      }
      frames.push({ w, h: m.height, idx });
    }
  }
  if (refl.length >= CLEAR) return { k: 0, refl: new Float32Array(0), frames: null };
  const out = new Float32Array(NB * refl.length);
  refl.forEach((r, k) => out.set(r, k * NB));
  return { k: refl.length, refl: out, frames };
}

function meanReflectance(m) {
  const out = new Float32Array(NB);
  let n = 0;
  for (let i = 0; i < m.width * m.height; i++) {
    if (m.alpha[i] === 0) continue;
    n++;
    for (let b = 0; b < NB; b++) out[b] += m.refl[i * NB + b];
  }
  if (n > 0) for (let b = 0; b < NB; b++) out[b] /= n;
  return out;
}
