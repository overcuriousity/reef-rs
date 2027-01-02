// Corals in the tank's picture (pure: no DOM). The measure for how a coral looks is a picture of
// the real species, replicated as detailed pixel art at the 1.5 mm art grain; the colours are
// the simulated ones, and structure is added only as small local changes of brightness around
// them.
//
// - A stony colony (Pocillopora) is drawn from its fine cells of 3 mm by stony.js: a bush of
//   short overlapping branches, each shaded as a cylinder with a paler blunt end, dotted with
//   verrucae and corallites. A plating one (Montipora) is drawn by plate.js: thin shelves seen
//   from a little above, one tier over another. Its
//   colour per pixel is sampled smoothly from its patches (host over skeleton, symbiont
//   cover), lit by the patches' face light. With polyps out, the corallites hold pale polyps
//   and the outline a fine fuzz of tentacles. Living tissue paints a thin crust on the rock
//   around it.
// - A soft colony (xenia) is drawn by xenia.js: each stalk one rounded fleshy body along its
//   grown path, bent smoothly by the current and drooping as its polyps withdraw, the stalks
//   of a colony merged at their feet, and a bouquet of polyps at each far end, each with eight
//   feathered arms opening and closing with the simulated pulse, not in unison.
// - No coral floats: where a colony's cell sits on rock or sand, a foot reaches from it to the
//   drawn rock or bed (whose rounded outline can lie up to half a cell inside the cells). A
//   front layer colony whose cells lie over the rock holds on to it: it is drawn on the rock
//   face where its cells are, in front of the rock layer's corals.
//
// Everything that depends only on the shapes (outlines, factors, stalk lines, the polyps'
// layout, feet, the crust's pixels) is worked out when the shapes or the rock change, the
// colours when the coral state or the light changes; a frame copies the stony pixels, bends
// the stalks and draws the crowns and polyps.
//
// The page's draw(tank, corals, nowMs) remains accepted and drives the motes. The pure form is
// draw(scene, shapes, state, frame, timeS), where state is Corals.at(timeS × 1000). Both return
// the same reused RGBA pixel array. colonyAt uses the drawn bodies, front layer before rock.

import { SPRITES } from "./sprites.js";
import { Motes } from "./motes.js";
import { animalAt, drawAnimals, drawSprite, inHole, rockInFront, solidAt, GLASS as A_GLASS, FACE as A_FACE, PICK_PX } from "./animals.js";
import { drawPlace, footOf, rockAbove, offsetOf } from "./animalplace.js";
import { AnimalMotion } from "./animalmotion.js";
import { TROCHUS_REFLECTANCE, trochusSprite } from "./trochus.js";
import { CAPITELLA_REFLECTANCE, capitellaSprite } from "./capitella.js";
import { BERGHIA_REFLECTANCE, berghiaSprite, spiralSprite } from "./berghia.js";
import { ELASMOPUS_REFLECTANCE, elasmopusSprite } from "./elasmopus.js";
import { CRAB_REFLECTANCE, crabSprite } from "./crab.js";
import { FoodMotion } from "./food.js";
import { GRAMMA_REFLECTANCE, grammaSprite } from "./gramma.js";
import { aiptasiaSprite } from "./aiptasia.js";
import { PUMP_REFLECTANCE, turbineSprite, phaseAt, turbinePlace } from "./pumps.js";
import {
  REFLECTANCE, ANIMAL_BANDS, COPEPOD_ALPHA, GRAIN, ROCK_TEXTURE, HOST_OVER_SKELETON, SYMBIONT_OPTICAL_DEPTH, SYMBIONT_DEPTH_MAX, HOST_PASSES,
  FLUTTER_SHARE, BUD_BELOW, STALK_LEAN_SLIGHT, STALK_LEAN_STRONG, LEAN_SLIGHT_M_S, LEAN_STRONG_M_S,
  XENIA_BEATS_PER_MIN, XENIA_RATE_SPREAD,
  HOLE_ANIMAL,
} from "./palette.js";
import { holeAtCell, placeInHole } from "./holes.js";
import { grainFactor, rockFactor, linearToBytes } from "./scene.js";
import { sampleCells } from "./body.js";
import { lifted, nightReflect } from "./night.js";
import { plateBody } from "./plate.js";
import { stonyBody } from "./stony.js";
import {
  stalkLine, bendOf, bent, lineBuffers, drawTube, drawKnob, crownLayout, polypOpenness, drawPolyp, polypAxis, hash, CROWN_TONE,
} from "./xenia.js";
import { DEPTH, FRONT_TO, project, scaleAt } from "./projection.js";
import { phaseOf, flutter, restShare, closeDepth } from "./motion.js";
import { formPigments, hostReflectance, emitted } from "./fluorescence.js";

const NB = 16;
const LONGEST_STEP_MS = 1000;
// The particle motes a polyp's sting sets where the stung coral lost tissue, once per
// `CoralAttacked`, and a dying polyp at its body. Display choices: a few, to be seen leaving,
// without emptying the water.
const STING_MOTES = 3;
const DEATH_MOTES = 12;
// How far out along its body a polyp's light is looked for, environment cells: its height.
const POLYP_LIGHT_CELLS = 4;
const FLAG_PATCH = 1;
const FLAG_SOFT = 2;
const FLAG_DEAD = 8;
export const CORAL_PX = 2;
const ROCK = 1;
const SAND = 2;
const WHITE = new Float32Array(NB).fill(1);
const CRUST_PX = 3;
const CRUST_SHARE = 0.6;
const DROOP = 0.3;
const CHANNELS = 37;
const LIGHT_AT = 16;
const HOST_AT = 32;
const KNOWN_AT = 33;
const LIVING_AT = 34;
const SYM_AT = 35;
const PIGMENT_AT = 36;
// The palettes of the animals drawn as sprites, by species.
const SPRITE_COLOURS = {
  trochus: TROCHUS_REFLECTANCE, capitella: CAPITELLA_REFLECTANCE, elasmopus: ELASMOPUS_REFLECTANCE, crab: CRAB_REFLECTANCE,
  gramma: GRAMMA_REFLECTANCE, berghia: BERGHIA_REFLECTANCE,
};

// The feeding ring is this far across from its middle, fine cells (reef-core food.rs), and this deep in
// the tank; its colour and the food's (reddish brown pellets), reflectances in the 16 bands.
const RING_FINE = 10;
const RING_DEPTH = 0.15;
const RING_REFLECTANCE = new Array(16).fill(0.6);
const FOOD_REFLECTANCE = Array.from({ length: 16 }, (_, k) => 0.12 + 0.045 * k);

// The sprite of the fish at index `i` of the animals picture; hovering under a ledge it turns its belly
// to the rock.
function fishOf(animals, i, headingRad, world) {
  const fish = animals.fish?.get(animals.id[i]);
  const over = fish?.doing === "hover" && rockAbove(world, animals.layer[i], animals.x[i], animals.y[i]);
  const gape = fish?.stance === "threaten" || fish?.stance === "attack";
  return grammaSprite({ lengthMm: fish?.lengthMm, headingRad, over: over && !gape, gape });
}

// The sprite of the slug at index `i` of the animals picture (one in a hole sits on its floor), and of the egg
// spiral at `i` of its spirals.
function slugOf(animals, i, headingRad, world, inIt) {
  const foot = inIt ? undefined : footOf(world, animals.layer[i], animals.x[i], animals.y[i]);
  return berghiaSprite({ ...animals.slug?.get(animals.id[i]), headingRad, foot, view: animals.layer[i] === A_FACE && !inIt ? "above" : "side" });
}
function spiralOf(spirals, i, world) {
  const foot = footOf(world, spirals.layer[i], spirals.x[i], spirals.y[i]);
  return spiralSprite({ acrossMm: spirals.across[i], foot, view: spirals.layer[i] === A_FACE ? "above" : "side" });
}

// The sprite of the crab at index `i` of the animals picture.
function crabOf(animals, i, headingRad, world) {
  const foot = footOf(world, animals.layer[i], animals.x[i], animals.y[i]);
  return crabSprite({ ...animals.crab?.get(animals.id[i]), headingRad, foot, young: animals.stage[i] === 0,
    view: animals.layer[i] === A_FACE && !inHole(animals, i) ? "above" : "side" });
}

// A soft stalk is this many fine cells across (the species' stalk width when hello has none).
// A crown shows at most this many polyps, however many it has: at 1.5 mm a pixel more of them
// merge into one mass and none reads as a polyp.
const CROWN_SHOWN = 5;
// A stalk at least this long (picture pixels) carries its polyps on stems of full length.
const STEM_FULL_PX = 18;
const STALK_CELLS = 3;
const STALK_FILL = 1.1;
// Feet: how far (picture pixels) a foot reaches for the drawn rock or bed, and its radius (fine
// cells) where it leaves the coral and where it meets the ground, spreading on it.
const FOOT_REACH = 8;
const FOOT_FROM = 0.9;
const FOOT_ON = 1.6;
// The faces a foot stands on (Scene.face codes): the bed, the cut, the rock.
const GROUND = new Set([3, 4, 5]);
// Polyps of a stony colony (drawStonyPolyps). Display choices, set by eye against photographs
// of P. damicornis with its polyps out (a pale fuzz over the colony, the outline soft) and in
// (a smooth, crisp outline in the tissue's colour):
// - POLYP_SYM: the share of the tissue's symbionts a polyp's thin tentacles show, so the polyps
//   are paler than the tissue and show its host pigment (and the glow of a glowing form).
// - POLYP_SPREAD: how much the polyps of one patch differ in how far out they are (each its
//   own seeded share of the patch's extension, 1 ± half of this).
// - POLYP_PALE: the brightness of a polyp on its corallite.
// - POLYP_SHARE: how much of a polyp's colour lies on its corallite at full extension; half of it on
//   a plate, whose polyps are the smallest (under 1 mm), with no tuft and no fringe.
// - TUFT_SHARE: how much of a polyp's colour lies on the four pixels round its corallite at
//   full extension (the tentacles over the surface).
// - FUZZ_REACH: art pixels the tentacles of a polyp at the outline reach beyond it at full
//   extension; FUZZ_PALE their brightness, FUZZ_SHARE their colour's share over what lies
//   behind them at the first pixel out (less further out: they are thin and see-through).
const POLYP_SYM = 0.4;
const POLYP_SPREAD = 0.5;
const POLYP_PALE = 1.3;
const POLYP_SHARE = 0.7;
const TUFT_SHARE = 0.2;
const FUZZ_REACH = 1.7;
const FUZZ_PALE = 1.3;
const FUZZ_SHARE = 0.55;
const NEIGHBOURS4 = [[1, 0], [-1, 0], [0, 1], [0, -1]];
// How far the tissue's colour at a growing tip's end goes toward grey (paler tips).
const TIP_GREY = 0.45;

export const ART_OF_SPECIES = {
  pocillopora_damicornis: "pocillopora", pulsing_xenia: "xenia", montipora_capricornis: "montipora",
};

export function materialsOf(sprites, materialOf, reflectanceOf) {
  const out = {};
  for (const [name, sprite] of Object.entries(sprites)) out[name] = materialOf(sprite, reflectanceOf);
  return out;
}

// The simulated tissue blend in 16 bands. The host's pigment transmission, taken HOST_PASSES
// times (the light goes through the tissue to the skeleton and back out), lies over the
// skeleton by the patch's symbiont density, then the symbiont swatch attenuates it by density
// times chlorophyll pigment, at most to SYMBIONT_DEPTH_MAX.
export function tissueReflectance(skel, skelAt, host, hostAt, swatch, sym, pigment, out) {
  const s = sym / 255;
  const p = pigment / 255;
  const k = HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) * s;
  const depth = Math.min(SYMBIONT_DEPTH_MAX, SYMBIONT_OPTICAL_DEPTH * s * p);
  for (let b = 0; b < NB; b++) {
    const sk = skel[skelAt + b];
    const seen = host[hostAt + b] ** HOST_PASSES;
    out[b] = (sk + (seen - sk) * k) * swatch[b] ** depth;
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

// The factor that, put on the linear colour `lin`, rolls its highlights off softly instead of
// clipping them: below ROLL_KNEE (of the brightest channel) the factor is kept; above it the
// brightest channel approaches 1 without reaching it. The coral's colour is often bright at
// the simulated light already, and its structure (a verruca's lit side, a polyp's tentacles)
// shows as small steps above it, which clipping would flatten into one colour.
export function rolled(lin, f) {
  const high = Math.max(lin[0], lin[1], lin[2]) * f;
  if (high <= ROLL_KNEE || high <= 0) return f;
  const over = (high - ROLL_KNEE) / (1 - ROLL_KNEE);
  return (f * (ROLL_KNEE + (1 - ROLL_KNEE) * (1 - Math.exp(-over)))) / high;
}
const ROLL_KNEE = 0.8;

// How far a stalk of length `length` leans (picture pixels, signed, right positive) in a current
// `vx` (m/s): none below LEAN_SLIGHT_M_S, then from STALK_LEAN_SLIGHT to STALK_LEAN_STRONG of
// its length at LEAN_STRONG_M_S and beyond; flutter (-1 to 1) takes up to FLUTTER_SHARE of it
// back and forth.
export function leanPx(vx, length, flutterNow) {
  const a = Math.abs(vx);
  if (a < LEAN_SLIGHT_M_S) return 0;
  const t = Math.min(1, (a - LEAN_SLIGHT_M_S) / (LEAN_STRONG_M_S - LEAN_SLIGHT_M_S));
  const share = STALK_LEAN_SLIGHT + (STALK_LEAN_STRONG - STALK_LEAN_SLIGHT) * t;
  return Math.sign(vx) * share * length * (1 - FLUTTER_SHARE * 0.5 * (1 + flutterNow));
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

// A kept drawing: the samples a part of a soft body was drawn with (picture pixel, depth, how
// it is laid, colour), to be laid again in later frames.
class Kept {
  constructor() {
    this.n = 0;
    this.at = new Int32Array(64);
    this.z = new Float32Array(64);
    this.blend = new Float32Array(64);
    this.rgb = new Uint8Array(192);
  }

  push(p, z, blend, r, g, b) {
    const n = this.n;
    if (n === this.at.length) {
      const grown = (old, per) => { const a = new old.constructor(2 * n * per); a.set(old); return a; };
      this.at = grown(this.at, 1);
      this.z = grown(this.z, 1);
      this.blend = grown(this.blend, 1);
      this.rgb = grown(this.rgb, 3);
    }
    this.at[n] = p;
    this.z[n] = z;
    this.blend[n] = blend;
    this.rgb[3 * n] = r; this.rgb[3 * n + 1] = g; this.rgb[3 * n + 2] = b;
    this.n = n + 1;
  }
}

// Whether two coral states give the bodies the same colours: the same symbionts, pigment,
// host and light on every patch (and the same patches known). False when either is not such a state.
function sameColours(a, b) {
  if (!a || !b || !a.sym || !b.sym || a.n !== b.n) return false;
  const same = (x, y) => {
    if (x === y) return true;
    if (!x || !y || x.length !== y.length) return false;
    for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return false;
    return true;
  };
  return same(a.sym, b.sym) && same(a.pigment, b.pigment) && same(a.host, b.host) && same(a.light, b.light) && same(a.has, b.has);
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
    this.frontSand = new Uint8Array(n);
    this.nightRefl = new Float64Array(3);
    this.seenWeight = 0;
    this.frontN = 0;
    this.frontGrain = new Float32Array(n);
    this.hitColony = [new Int32Array(n), new Int32Array(n)];
    this.hitStalk = [new Int32Array(n), new Int32Array(n)];
    // the nearest surface drawn per pixel by the soft corals of the layer being drawn
    this.zbuf = new Float32Array(n).fill(-Infinity);
    this.hz = [0, 0, 0];
    // counts up whenever a colour a kept drawing was made with may have changed
    this.colourVersion = 0;
    // the pixels a soft body was drawn on in this layer (kept: thousands a frame)
    this.touched = new Int32Array(4096);
    this.touchedN = 0;
    this.refl = new Float32Array(NB);
    this.host = new Float32Array(NB);
    this.light = new Float32Array(NB);
    this.sample = new Float32Array(CHANNELS);
    this.glow = new Float64Array(NB);
    this.lin = new Float64Array(4);
    this.lin2 = new Float64Array(4);
    this.rgb = new Uint8Array(4);
    this.materials = materials;
    this.motes = new Motes();
    this.moteMs = null;
    this.moteEpoch = 0;
    this.moteLight = null;
    this.moteColours = new Map();
    // the animals' colours per environment cell, made from the light there (cleared with it)
    this.animalColours = new Map();
    this.animalLight = null;
    // the polyps' places for the motes (polypMoteAt) by id, of the last polyps picture and of
    // the polyps gone from it, and the picture and frame the motes last took
    this.polypPlaces = new Map();
    this.gonePolypPlaces = new Map();
    this.motePolyps = null;
    this.moteFrame = null;
    // the stream turbines (`api/equipment`'s `turbines`), drawn unless the viewer turned them
    // off (the Layers panel); their colours per palette index from the light at their cell
    this.pumps = [];
    this.pumpsShown = true;
    this.pumpColours = new Map();
    this.pumpLight = null;
    // where each animal is between two animals pictures (animalmotion.js), the picture it
    // last took and the moment drawn
    this.animalMotion = new AnimalMotion();
    this.seenAnimals = null;
    this.animalMs = 0;
    this.foodMotion = new FoodMotion();
    // per animal of the last picture: its offset from its plain place by the picture before
    // and by this one (animalplace.js offsetOf)
    this.animalOffFrom = [];
    this.animalOffTo = [];
    this.painter = this.makePainter();
    this.forget();
  }

  get moving() {
    return (
      this.motes.count > 0 ||
      this.animalMotion.busy(this.animalMs) ||
      this.foodMotion.busy(this.animalMs) ||
      (this.pumpsShown && this.pumps.some((t) => t.turnover_per_h > 0))
    );
  }

  // The tank's turbines as `api/equipment` gives them (`turbines`), or none.
  setPumps(turbines) {
    this.pumps = Array.isArray(turbines) ? turbines : [];
  }

  // Whether the turbines are drawn (the Layers panel's switch).
  showPumps(on) {
    this.pumpsShown = Boolean(on);
  }

  setMaterials(materials) {
    this.materials = materials;
    this.moteColours.clear();
    this.animalColours.clear();
    this.forget();
  }

  forget() {
    this.seenShapes = null;
    this.seenRockKinds = null;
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
    this.colonyFeet = [];
  }

  // Both the page's old call and the pure five-argument interface draw into the same pixels.
  draw(scene, shapes, state, frame, timeS) {
    let tank = null;
    if (scene && scene.hello && shapes && typeof shapes.at === "function") {
      tank = scene;
      const corals = shapes;
      const nowMs = state;
      this.stepMotes(tank, corals, nowMs);
      this.takeAnimals(tank, corals, nowMs);
      state = corals.at(nowMs);
      shapes = corals.shapes;
      frame = tank.frame;
      timeS = nowMs / 1000;
      scene = this.scene;
      // (the scene's own cells: the light as sent over its gain, not rounded back to bytes)
      this.lightPicture = tank.light ? this.scene.cellLight : null;
      this.rawState = corals.state;
    } else {
      // (the page's call while its tank holds no aquarium, between two of them: nothing to
      // draw, and the tank is no scene to take)
      if (!scene || !scene.pixels) return this.pixels;
      this.scene = scene;
      this.lightPicture = null;
      this.rawState = state?.light || state;
      this.width = scene.width;
      this.height = scene.height;
    }
    this.render(shapes, state, frame, timeS, tank);
    return this.pixels;
  }

  render(shapes, state, frame, timeS, tank) {
    const scene = this.scene;
    this.pixels.set(scene.pixels);
    this.hitColony[0].fill(0);
    this.hitColony[1].fill(0);
    this.hitStalk[0].fill(0);
    this.hitStalk[1].fill(0);
    const rows = frame?.colonies || [];
    this.resolveArt(rows);
    this.frontKinds = tank?.frontKinds ?? null;
    if (shapes !== this.seenShapes || scene.kinds !== this.seenRockKinds) {
      if (shapes) this.index(shapes);
      this.seenShapes = shapes;
      this.seenRockKinds = scene.kinds;
      this.seenState = undefined;
    }
    this.state = state;
    const weightChanged = scene.weight !== this.seenWeight;
    this.seenWeight = scene.weight;
    if (weightChanged) { this.valuesDirty = true; this.moteColours.clear(); this.animalColours.clear(); }
    const lightChanged = weightChanged || scene.seenLight !== this.seenSceneLight || scene.kinds !== this.seenSceneKinds ||
      (tank?.frontKinds ?? null) !== this.seenFrontKinds;
    if (lightChanged) {
      const front = tank?.frontKinds ?? null;
      if (front !== this.seenFrontKinds) this.frontGrainOf(front);
      this.seenSceneLight = scene.seenLight;
      this.seenSceneKinds = scene.kinds;
      this.seenFrontKinds = front;
      this.colourFront(front);
    }
    // The bodies' colours come from the state's symbionts, host and light, not from how far
    // the polyps are out or where they are in their beat: a state that differs in those alone
    // (most do) leaves the colours as they are.
    const stateChanged = this.rawState !== this.seenState && !sameColours(this.rawState, this.seenState);
    if (shapes && (stateChanged || scene.seenLight !== this.seenValueLight || this.valuesDirty)) {
      this.colourBodies();
      this.seenValueLight = scene.seenLight;
      this.valuesDirty = false;
      this.colourVersion++;
    }
    this.seenState = this.rawState;
    if (lightChanged || scene.updates !== this.seenUpdates) {
      this.seenUpdates = scene.updates;
      this.colourVersion++;
    }
    this.drawLayer(0);
    this.drawAdrift(rows, false);
    if (tank) this.drawPolyps(tank, 0);
    if (tank) this.drawMotes(tank);
    if (tank) this.drawAnimals(tank, "rock");
    if (tank) this.drawPumps(tank, timeS, false);
    this.drawFront();
    this.drawLayer(1);
    this.drawAdrift(rows, true);
    if (tank) this.drawPolyps(tank, 1);
    if (tank) this.drawFood(tank);
    if (tank) this.drawAnimals(tank, "front");
    if (tank) this.drawPumps(tank, timeS, true);
  }

  // The turbines of the front layer (`front`) or behind it (pumps.js): each hung on the side
  // pane behind its outlet at its depth, its propeller turning with its flow at `timeS`, its
  // palette lit by the light of its cell and hazed by its depth.
  drawPumps(tank, timeS, front) {
    if (!this.pumpsShown || this.pumps.length === 0 || !tank.light) return;
    const light = this.scene.seenLight ? this.scene.cellLight : tank.light;
    if (light !== this.pumpLight) {
      this.pumpLight = light;
      this.pumpColours.clear();
    }
    const W = this.hello.width, H = this.hello.height, cp = this.scene.cellPx;
    const spectrum = new Float32Array(NB);
    const hz = [0, 0, 0];
    const haze = (r, g, b, py, d) => this.scene.hazed(r, g, b, py, d, hz);
    for (const t of this.pumps) {
      if ((t.depth < FRONT_TO) !== front) continue;
      const cell = Math.min(H - 1, Math.max(0, t.y)) * W + Math.min(W - 1, Math.max(0, t.x));
      const colours = PUMP_REFLECTANCE.map((r, k) => {
        if (!r) return null;
        const key = cell * PUMP_REFLECTANCE.length + k;
        let rgb = this.pumpColours.get(key);
        if (!rgb) {
          for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
          this.lit(spectrum, r, 1, null);
          rgb = [this.rgb[0], this.rgb[1], this.rgb[2]];
          this.pumpColours.set(key, rgb);
        }
        return rgb;
      });
      const place = turbinePlace(t, W, cp);
      const [px, py] = project(this.width, place.x, place.y, place.d);
      const sprite = turbineSprite(phaseAt(timeS, t.turnover_per_h), place.right);
      drawSprite(this.pixels, this.width, this.height, sprite, colours, Math.round(px), Math.round(py), place.d, haze);
    }
  }

  // A new animals picture to the motion (animalmotion.js), each animal's depth as drawn at
  // its new place; a new tank (the corals' epoch) starts the motion afresh.
  takeAnimals(tank, corals, nowMs) {
    if (corals.epoch !== this.animalEpoch) {
      this.animalEpoch = corals.epoch;
      this.animalMotion = new AnimalMotion();
      this.seenAnimals = null;
    }
    this.animalMs = nowMs;
    const animals = tank.animals;
    if (!animals || animals === this.seenAnimals || !tank.frame) return;
    const names = (this.hello.animal_species || []).map((s) => s.name);
    const world = this.animalWorld(tank);
    const view = this.animalView();
    // the offsets (bed's snap, rim's pull) each animal was drawn with by the last picture and
    // gets by this one, blended on its way (animalPlaceAt)
    const was = new Map();
    const prev = this.seenAnimals;
    if (prev) for (let j = 0; j < prev.n; j++) was.set(prev.id[j], offsetOf(world, prev, j, view));
    this.animalOffTo = Array.from({ length: animals.n }, (_, i) => offsetOf(world, animals, i, view));
    this.animalOffFrom = this.animalOffTo.map((to, i) => was.get(animals.id[i]) ?? to);
    this.seenAnimals = animals;
    this.animalMotion.take(animals, BigInt(tank.frame.step), nowMs, names, (i) => drawPlace(world, animals, i, view).depth);
  }

  // The cells animalplace.js reads what an animal stands on from, and the view it draws by.
  animalWorld(tank) {
    return { w: this.hello.width, h: this.hello.height, kinds: this.scene.kinds, frontKinds: tank.frontKinds ?? null };
  }

  animalView() {
    return { tankW: this.width, cellPx: this.scene.cellPx, bedY: (x, d) => this.scene.bedY(x, d) };
  }

  // Where animal `i` of the animals picture `animals` is drawn at the moment: `{ px, py,
  // depth, hideDepth }`. On its way between two depths it is hidden as by the nearer of the
  // two, so that it never vanishes behind the rock in the middle of a dart onto it.
  animalPlaceAt(tank, animals) {
    const world = this.animalWorld(tank);
    const view = this.animalView();
    const motion = this.animalMotion;
    const known = animals === this.seenAnimals;
    const ms = this.animalMs;
    return (i) => {
      if (!known) return this.inItsHole(animals, i, drawPlace(world, animals, i, view), animals.heading[i], 1);
      const m = motion.at(i, ms);
      const depth = m.depthFrom + (m.depthTo - m.depthFrom) * m.t;
      const from = this.animalOffFrom[i], to = this.animalOffTo[i];
      const off = [from[0] + (to[0] - from[0]) * m.t, from[1] + (to[1] - from[1]) * m.t];
      const p = drawPlace(world, animals, i, view, { x: m.x, y: m.y, depth, off });
      p.moving = m.t < 1;
      if (m.t > 0 && m.t < 1) p.hideDepth = Math.min(m.depthFrom, m.depthTo);
      return this.inItsHole(animals, i, p, m.heading, m.t);
    };
  }

  // The number of the hole animal `i` is in (holes.js), 0 for one that is in none.
  holeOf(animals, i) {
    return inHole(animals, i) ? holeAtCell(this.scene.holes, animals.x[i], animals.y[i]) : 0;
  }

  // The place `p` of animal `i`: for one that goes into its hole led to its place there as it comes (`t`
  // of its way, facing `heading`), and once in it, seen in the mouth only.
  inItsHole(animals, i, p, heading, t) {
    const k = this.holeOf(animals, i);
    if (k === 0) return p;
    const swims = animals.fish?.has(animals.id[i]) === true;
    const long = swims ? fishOf(animals, i, heading, null).w : 0;
    const q = placeInHole(this.scene.holes[k - 1], long, { tankW: this.width, cellPx: this.scene.cellPx, swims, left: Math.cos(heading) < -1e-9 });
    if (t < 1) return { ...p, px: p.px + (q.px - p.px) * t, py: p.py + (q.py - p.py) * t };
    const { rockAt, holeAt } = this.scene;
    const corals = this.hitColony[0];
    q.cover = (px, py) => {
      const at = Math.floor(py) * this.width + Math.floor(px);
      return !(rockAt[at] >= 0) || holeAt[rockAt[at]] !== k || corals[at] > 0;
    };
    return q;
  }

  // Where animal `i` of the animals picture `animals` faces at the moment, radians: turning
  // along its way (animalmotion.js) when the picture is the one the motion took.
  animalHeadingAt(animals) {
    const known = animals === this.seenAnimals;
    const motion = this.animalMotion;
    const ms = this.animalMs;
    return (i) => (known ? motion.at(i, ms).heading : animals.heading[i]);
  }

  // The animal drawn at the picture's art pixel (px, py) at the moment last drawn: its index
  // in the tank's animals picture, or -1.
  animalAt(tank, px, py) {
    if (!tank || !tank.animals) return -1;
    const animals = tank.animals;
    const names = (this.hello.animal_species || []).map((s) => s.name);
    const world = this.animalWorld(tank);
    const headingOf = this.animalHeadingAt(animals);
    const spriteOf = (i) => {
      const name = names[animals.species[i]];
      if (name === "capitella") return capitellaSprite(headingOf(i));
      if (name === "elasmopus") return elasmopusSprite(headingOf(i), footOf(world, animals.layer[i], animals.x[i], animals.y[i]));
      if (name === "crab") return crabOf(animals, i, headingOf(i), world);
      if (name === "gramma") return fishOf(animals, i, headingOf(i), world);
      if (name === "berghia") return slugOf(animals, i, headingOf(i), world, this.holeOf(animals, i) > 0);
      if (name !== "trochus") return null;
      const layer = animals.layer[i];
      const view = layer === A_GLASS ? "foot" : layer === A_FACE ? "shell" : "side";
      const foot = view === "side" ? footOf(world, layer, animals.x[i], animals.y[i]) : undefined;
      return trochusSprite(view, headingOf(i), foot);
    };
    return animalAt(animals, this.animalPlaceAt(tank, animals), px, py, spriteOf);
  }

  // The animals of one pass (animals.js drawAnimals: "rock" behind the front layer, "front"
  // before it), each at its place of the moment (animalPlaceAt), one art pixel of a copepod's
  // colour under the light of its environment cell, hazed by its depth. One drawn behind the
  // rock's depth is hidden where the rock layer's rock or corals are drawn; one behind the
  // front layer's depth where the front layer's solids or corals are. A trochus is its sprite
  // (trochus.js): from the side on rock, sand and the side panes, its foot turned to what it
  // stands on; its foot on the glass; its shell on the rock's face; its palette lit by the
  // light of its cell. A bristle worm is its sprite (capitella.js), an amphipod its own
  // (elasmopus.js), a crab its own (crab.js), lit the same way; a crab, a slug or a fish in its hole is
  // seen in the hole's mouth, in its shade (holes.js). One on the glass is drawn in the front pass.
  drawAnimals(tank, pass) {
    const animals = tank.animals;
    if (!animals || (animals.n === 0 && !(animals.spirals?.n > 0)) || !tank.light) return;
    const light = this.scene.seenLight ? this.scene.cellLight : tank.light;
    if (light !== this.animalLight) {
      this.animalLight = light;
      this.animalColours.clear();
    }
    const W = this.hello.width, H = this.hello.height, cp = this.scene.cellPx;
    const refl = REFLECTANCE.copepod;
    const spectrum = new Float32Array(NB);
    const colourOf = (i) => {
      const cx = Math.min(W - 1, Math.max(0, Math.floor(animals.x[i] / 2)));
      const cy = Math.min(H - 1, Math.max(0, Math.floor(animals.y[i] / 2)));
      const cell = cy * W + cx;
      let rgb = this.animalColours.get(cell);
      if (!rgb) {
        for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
        this.lit(spectrum, refl, 1, null);
        rgb = [this.rgb[0], this.rgb[1], this.rgb[2]];
        this.animalColours.set(cell, rgb);
      }
      return rgb;
    };
    const names = (this.hello.animal_species || []).map((s) => s.name);
    const world = this.animalWorld(tank);
    const headingOf = this.animalHeadingAt(animals);
    // the palette of `name` under the light at fine cell (x, y), `shade` of it
    const coloursAt = (name, x, y, shade = 1) => {
      const cx = Math.min(W - 1, Math.max(0, Math.floor(x / 2)));
      const cy = Math.min(H - 1, Math.max(0, Math.floor(y / 2)));
      const cell = cy * W + cx;
      return SPRITE_COLOURS[name].map((r, k) => {
        if (!r) return null;
        const key = `${name}:${cell}:${k}:${shade}`;
        let rgb = this.animalColours.get(key);
        if (!rgb) {
          for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
          this.lit(spectrum, r, shade, null);
          rgb = [this.rgb[0], this.rgb[1], this.rgb[2]];
          this.animalColours.set(key, rgb);
        }
        return rgb;
      });
    };
    const spriteOf = (i) => {
      const name = names[animals.species[i]];
      if (!SPRITE_COLOURS[name]) return null;
      const shade = name === "gramma" && this.holeOf(animals, i) > 0 ? HOLE_ANIMAL : 1;
      const colours = coloursAt(name, animals.x[i], animals.y[i], shade);
      if (name === "capitella") return { sprite: capitellaSprite(headingOf(i)), colours };
      if (name === "elasmopus") {
        return { sprite: elasmopusSprite(headingOf(i), footOf(world, animals.layer[i], animals.x[i], animals.y[i])), colours };
      }
      if (name === "crab") return { sprite: crabOf(animals, i, headingOf(i), world), colours };
      if (name === "gramma") return { sprite: fishOf(animals, i, headingOf(i), world), colours };
      if (name === "berghia") return { sprite: slugOf(animals, i, headingOf(i), world, this.holeOf(animals, i) > 0), colours };
      const layer = animals.layer[i];
      const view = layer === A_GLASS ? "foot" : layer === A_FACE ? "shell" : "side";
      const foot = view === "side" ? footOf(world, layer, animals.x[i], animals.y[i]) : undefined;
      return { sprite: trochusSprite(view, headingOf(i), foot), colours };
    };
    const hz = [0, 0, 0];
    const haze = (r, g, b, py, d) => this.scene.hazed(r, g, b, py, d, hz);
    const rockHits = this.hitColony[0], frontHits = this.hitColony[1];
    const front = tank.frontKinds ?? null;
    const hidden = (px, py, d) => {
      const at = Math.floor(py) * this.width + Math.floor(px);
      if (d > DEPTH.rock && (rockHits[at] > 0 || rockInFront(this.scene.kinds, W, H, this.width, cp, px, py))) return true;
      return d > DEPTH.front && (frontHits[at] > 0 || solidAt(front, W, H, this.width, cp, px, py, DEPTH.front));
    };
    const placeAt = this.animalPlaceAt(tank, animals);
    const alphaOf = (i) => (names[animals.species[i]] === "tisbe" ? COPEPOD_ALPHA : 1);
    const eggs = animals.spirals;
    if (eggs?.n > 0) {
      const view = this.animalView();
      drawAnimals(this.pixels, this.width, cp, eggs, pass, () => null, haze, hidden,
        (i) => ({ sprite: spiralOf(eggs, i, world), colours: coloursAt("berghia", eggs.x[i], eggs.y[i]) }),
        (i) => drawPlace(world, eggs, i, view));
    }
    drawAnimals(this.pixels, this.width, cp, animals, pass, colourOf, haze, hidden, spriteOf, placeAt, alphaOf);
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
      this.polypPlaces = new Map();
      this.gonePolypPlaces = new Map();
      this.motePolyps = null;
      this.moteMs = null;
    }
    const dt = this.moteMs === null ? 0 : Math.min(Math.max(nowMs - this.moteMs, 0), LONGEST_STEP_MS);
    this.moteMs = nowMs;
    const readings = tank.frame && tank.frame.readings;
    motes.setReadings(
      readings ? readings.pom_c : null,
      readings ? readings.drift_c : null,
      readings ? readings.larvae_n : null,
    );
    motes.setWater(tank);
    motes.step(dt);
    this.releasePolypMotes(tank);
  }

  // What leaves a polyp shows where it leaves (design, section 7). A frame's `CoralAttacked`
  // whose attacker is a polyp's colony (the frame's `polyp_colonies`) sets STING_MOTES of the
  // particle motes at the stung coral's cell nearest that polyp, where the tissue was lost, once
  // per event; a polyp's death (`PolypDied`) DEATH_MOTES at its body, where it was last drawn.
  // The motes are moved there, not added: their number still follows the open water's
  // particles (motes.js: release).
  releasePolypMotes(tank) {
    const polyps = tank.polyps;
    if (polyps && polyps !== this.motePolyps) {
      this.motePolyps = polyps;
      const now = new Map();
      for (const p of polyps) now.set(p.id, this.polypMoteAt(p));
      this.gonePolypPlaces = new Map([...this.polypPlaces].filter(([id]) => !now.has(id)));
      this.polypPlaces = now;
    }
    const frame = tank.frame;
    if (!frame || frame === this.moteFrame) return;
    this.moteFrame = frame;
    // the pictures name a polyp by the low 32 bits of its id
    const placeOf = (id) => {
      const low = Number(id) % 4294967296;
      return this.polypPlaces.get(low) ?? this.gonePolypPlaces.get(low);
    };
    const polypOfColony = new Map((frame.polyp_colonies || []).map(([polyp, colony]) => [colony, polyp]));
    for (const e of frame.events || []) {
      const died = e && e.PolypDied;
      if (died) {
        const at = placeOf(died.id);
        if (at) this.motes.release(at.body[0], at.body[1], at.depth, DEATH_MOTES);
        continue;
      }
      const sting = e && e.CoralAttacked;
      if (!sting || !polypOfColony.has(sting.attacker)) continue;
      const at = this.stungAt(tank, sting.victim, placeOf(polypOfColony.get(sting.attacker)));
      if (at) this.motes.release(at[0], at[1], at[2], STING_MOTES);
    }
  }

  // Where colony `victim` (an id) lost tissue to a sting from the polyp at `from` (polypMoteAt,
  // or undefined): its cell nearest the polyp's crown (its first cell without one), as
  // `[x, y, depth]` in environment cells and the colony's depth share; null when the shapes do
  // not hold the colony.
  stungAt(tank, victim, from) {
    const rows = tank.frame && tank.frame.colonies;
    const shapes = tank.shapes;
    if (!rows || !shapes) return null;
    const colony = rows.findIndex((r) => r.id === victim);
    if (colony < 0) return null;
    const c = shapes.cells, per = this.scene.cellPx / CORAL_PX;
    let best = -1, bestD = Infinity;
    for (let i = 0; i < c.colony.length; i++) {
      if (c.colony[i] !== colony) continue;
      const d = from ? ((c.x[i] + 0.5) / per - from.crown[0]) ** 2 + ((c.y[i] + 0.5) / per - from.crown[1]) ** 2 : 0;
      if (d < bestD) {
        bestD = d;
        best = i;
      }
      if (!from) break;
    }
    if (best < 0) return null;
    const depth = this.colonyDepth && this.colonyDepth[colony] !== undefined ? this.colonyDepth[colony]
      : c.layer[best] === 1 ? DEPTH.front : DEPTH.rock;
    return [(c.x[best] + 0.5) / per, (c.y[best] + 0.5) / per, depth];
  }

  // Where a polyp's motes start, environment cells (fractional) and a depth share: `body` a
  // cell out from its foot along the normal, `crown` two.
  polypMoteAt(p) {
    const per = this.scene.cellPx / CORAL_PX;
    const fx = (p.x + 0.5) / per, fy = (p.y + 0.5) / per;
    const nx = Math.sin(p.normal), ny = -Math.cos(p.normal);
    return { body: [fx + nx, fy + ny], crown: [fx + 2 * nx, fy + 2 * ny], depth: this.polypDepth(p) };
  }

  // The depth a polyp is drawn at, as its colony's would be (depthOf): the rock layer's, or the
  // front layer's unless its foot's cell is the rock's.
  polypDepth(p) {
    if (p.layer !== 1) return DEPTH.rock;
    const per = this.scene.cellPx / CORAL_PX, cw = this.scene.cellsWide, kinds = this.scene.kinds;
    const ex = Math.floor(p.x / per), ey = Math.floor(p.y / per);
    return kinds && kinds[ey * cw + ex] === ROCK ? DEPTH.rock : DEPTH.front;
  }

  // Where polyp `p` is drawn: `{ px, py, depth }`, the picture's art pixel of its anchor (its
  // foot's middle): the art pixel of its foot's fine cell on the side of the rock it stands
  // on, projected at its depth.
  polypPlace(p) {
    const depth = this.polypDepth(p);
    const nx = Math.sin(p.normal), ny = -Math.cos(p.normal);
    const x = Math.floor(p.x * CORAL_PX + 1 - 0.5 * nx), y = Math.floor(p.y * CORAL_PX + 1 - 0.5 * ny);
    const [px, py] = project(this.width, x + 0.5, y + 0.5, depth);
    return { px: Math.floor(px), py: Math.floor(py), depth };
  }

  // The feeding ring, a pale line afloat at the surface, and the falling food, one art pixel a
  // morsel (about 1 mg of food), each at a depth of its own in the front layer, lit where it is.
  drawFood(tank) {
    const food = tank.food;
    if (!food || !tank.light) return;
    this.foodMotion.take(food, this.animalMs, this.animalMotion.msPerStep);
    const light = this.scene.seenLight ? this.scene.cellLight : tank.light;
    const W = this.hello.width, H = this.hello.height, per = this.scene.cellPx / 2;
    const spectrum = new Float32Array(NB), hz = [0, 0, 0];
    const put = (x, y, depth, refl) => {
      const cell = Math.min(H - 1, Math.max(0, y >> 1)) * W + Math.min(W - 1, Math.max(0, x >> 1));
      for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
      this.lit(spectrum, refl, 1, null);
      const [px, py] = project(this.width, x * per, y * per, depth).map(Math.floor);
      if (px < 0 || py < 0 || px >= this.width || py >= this.height) return;
      const rgb = this.scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], py, depth, hz);
      for (let k = 0; k < 3; k++) this.pixels[4 * (py * this.width + px) + k] = rgb[k];
    };
    for (let i = -2 * RING_FINE; i <= 2 * RING_FINE; i++) put(food.ring + i / 2, 0, RING_DEPTH, RING_REFLECTANCE);
    const [near, far] = ANIMAL_BANDS[1];
    this.foodMotion.places(this.animalMs).forEach(([x, y], i) => {
      put(x, y, near + this.foodMotion.depth[i] * (far - near), FOOD_REFLECTANCE);
    });
  }

  // The environment cell whose light polyp `p` is drawn in: its foot's (cx, cy), or, where that
  // holds no light, the first lit one out along its body. A polyp's own body fills its foot's cell,
  // and the light picture has no light inside a filled cell: drawn by it the polyp was black.
  polypLightCell(p, cx, cy, light) {
    const W = this.hello.width, H = this.hello.height;
    const nx = Math.sin(p.normal), ny = -Math.cos(p.normal);
    for (let k = 0; k <= POLYP_LIGHT_CELLS; k++) {
      const x = Math.round(cx + k * nx), y = Math.round(cy + k * ny);
      if (x < 0 || y < 0 || x >= W || y >= H) break;
      const cell = y * W + x;
      for (let b = 0; b < NB; b++) if (light[NB * cell + b] > 0) return cell;
    }
    return cy * W + cx;
  }

  // The polyps of the rock layer (`layer` 0, drawn over its corals) or the front layer (1):
  // each its sprite (aiptasia.js) at its place, its palette lit by the light it stands in
  // (polypLightCell) and hazed by its depth. Its colony's cells are not drawn as coral (the
  // server leaves them out of the shapes).
  drawPolyps(tank, layer) {
    const polyps = tank.polyps;
    if (!polyps || polyps.length === 0 || !tank.light) return;
    const light = this.scene.seenLight ? this.scene.cellLight : tank.light;
    if (light !== this.animalLight) {
      this.animalLight = light;
      this.animalColours.clear();
    }
    const W = this.hello.width, H = this.hello.height, per = this.scene.cellPx / CORAL_PX;
    const spectrum = new Float32Array(NB);
    const hz = [0, 0, 0];
    const haze = (r, g, b, py, d) => this.scene.hazed(r, g, b, py, d, hz);
    for (const p of polyps) {
      if ((p.layer === 1 ? 1 : 0) !== layer) continue;
      const sprite = aiptasiaSprite("side", p);
      const cx = Math.min(W - 1, Math.max(0, Math.floor(p.x / per)));
      const cy = Math.min(H - 1, Math.max(0, Math.floor(p.y / per)));
      const cell = this.polypLightCell(p, cx, cy, light);
      const colours = sprite.refl.map((r, k) => {
        if (!r) return null;
        const key = `aiptasia:${cell}:${r[0]}:${r[15]}:${k}`;
        let rgb = this.animalColours.get(key);
        if (!rgb) {
          for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
          this.lit(spectrum, r, 1, null);
          rgb = [this.rgb[0], this.rgb[1], this.rgb[2]];
          this.animalColours.set(key, rgb);
        }
        return rgb;
      });
      const at = this.polypPlace(p);
      drawSprite(this.pixels, this.width, this.height, sprite, colours, at.px, at.py, at.depth, haze);
    }
  }

  // The polyp drawn at the picture's art pixel (px, py), front layer first, within PICK_PX of
  // one of its pixels: its index in the tank's polyps picture, or -1.
  polypAt(tank, px, py) {
    const polyps = tank && tank.polyps;
    if (!polyps || !this.hello) return -1;
    let best = -1, bestKey = Infinity;
    polyps.forEach((p, i) => {
      const s = aiptasiaSprite("side", p);
      const at = this.polypPlace(p);
      const x0 = at.px - s.ax, y0 = at.py - s.ay;
      let d2 = Infinity;
      for (let sy = 0; sy < s.h; sy++) {
        for (let sx = 0; sx < s.w; sx++) {
          if (s.px[sy * s.w + sx] === 0) continue;
          d2 = Math.min(d2, (x0 + sx + 0.5 - px) ** 2 + (y0 + sy + 0.5 - py) ** 2);
        }
      }
      if (d2 > PICK_PX * PICK_PX) return;
      const key = (p.layer === 1 ? 0 : 1e6) + d2;
      if (key < bestKey) {
        bestKey = key;
        best = i;
      }
    });
    return best;
  }

  drawMotes(tank) {
    const mats = this.materials;
    if (!mats || !tank.light || this.motes.count === 0) return;
    if (tank.light !== this.moteLight) {
      this.moteLight = tank.light;
      this.moteColours.clear();
    }
    this.motes.draw(this.pixels, this.scene, (m, kind) => {
      if (kind === "larva") return this.larvaRgb(tank, m);
      const mat = mats[SPRITES.motes[kind][m.sprite]];
      if (!mat) return null;
      const cell = Math.floor(m.y) * this.hello.width + Math.floor(m.x);
      const key = cell * 8 + (kind === "cell" ? 4 : 0) + m.sprite;
      let rgb = this.moteColours.get(key);
      if (!rgb) {
        const lit = this.moteRgb(mat, this.scene.seenLight ? this.scene.cellLight : tank.light, cell);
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

  // A larva mote's colour: REFLECTANCE.larva under the light of its environment cell.
  larvaRgb(tank, m) {
    const light = this.scene.seenLight ? this.scene.cellLight : tank.light;
    const cell = Math.floor(m.y) * this.hello.width + Math.floor(m.x);
    const key = -1 - cell;
    let rgb = this.moteColours.get(key);
    if (!rgb) {
      const spectrum = new Float32Array(NB);
      for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
      this.lit(spectrum, REFLECTANCE.larva, 1, null);
      rgb = [this.rgb[0], this.rgb[1], this.rgb[2]];
      this.moteColours.set(key, rgb);
    }
    return rgb;
  }

  moteRgb(mat, light, cell) {
    const spectrum = new Float32Array(NB);
    for (let b = 0; b < NB; b++) spectrum[b] = light[NB * cell + b];
    const out = new Uint8Array(3 * mat.width * mat.height);
    for (let i = 0; i < mat.width * mat.height; i++) {
      this.lit(spectrum, mat.refl.subarray(NB * i, NB * i + NB), 1, null);
      out.set(this.rgb.subarray(0, 3), 3 * i);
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

  // ---- shapes: worked out when the shapes or the rock change ----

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
    this.colonyDepth = byColony.map((list, col) => this.depthOf(list, this.colonyLayer[col]));
    this.bodies = byColony.map((list, col) => {
      const stony = list.filter((i) => !(c.flags[i] & FLAG_SOFT));
      return stony.length ? this.makeStony(col, stony) : null;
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
    this.stalkBodies = shapes.stalks.map((st, k) => this.makeStalk(st, k, groups[k]));
    this.colonyFeet = byColony.map((_, col) => this.makeFeet(col));
    this.valuesDirty = true;
  }

  // The depth a colony is drawn at: the front layer's, or the rock's for a rock layer colony
  // and for a front layer colony holding on to the rock (one of its cells over rock).
  depthOf(cellIndices, layer) {
    if (layer !== 1) return DEPTH.rock;
    const c = this.shapes.cells, kinds = this.scene.kinds, cw = this.scene.cellsWide;
    const per = this.scene.cellPx / CORAL_PX;
    for (const i of cellIndices) {
      const ex = Math.floor(c.x[i] / per), ey = Math.floor(c.y[i] / per);
      if (kinds && kinds[ey * cw + ex] === ROCK) return DEPTH.rock;
    }
    return DEPTH.front;
  }

  layerOf(colony) {
    return this.colonyLayer[colony] === 1 ? 1 : 0;
  }

  // Whether the environment cell under fine cell (x, y) of a colony in `layer` is solid ground.
  groundAt(layer, x, y) {
    const per = this.scene.cellPx / CORAL_PX, cw = this.scene.cellsWide;
    const ex = Math.floor(x / per), ey = Math.floor(y / per);
    if (ex < 0 || ex >= cw || ey < 0 || ey >= this.scene.cellsHigh) return false;
    const kinds = layer === 1 && this.frontKinds ? this.frontKinds : this.scene.kinds;
    const k = kinds ? kinds[ey * cw + ex] : 0;
    return k === ROCK || k === SAND;
  }

  // From the picture point (x, y) along (dx, dy): the first point the scene draws as ground,
  // within FOOT_REACH, or null.
  groundAlong(x, y, dx, dy) {
    const face = this.scene.face;
    if (!face) return null;
    for (let t = 0; t <= FOOT_REACH; t += 0.5) {
      const px = Math.floor(x + dx * t), py = Math.floor(y + dy * t);
      if (px < 0 || py < 0 || px >= this.width || py >= this.height) return null;
      if (GROUND.has(face[py * this.width + px])) return [x + dx * t, y + dy * t, t];
    }
    return null;
  }

  makeStony(colony, cellIndices) {
    const c = this.shapes.cells;
    const layer = this.layerOf(colony);
    const depth = this.colonyDepth[colony];
    const M = 5;
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const i of cellIndices) {
      minX = Math.min(minX, c.x[i]); maxX = Math.max(maxX, c.x[i]);
      minY = Math.min(minY, c.y[i]); maxY = Math.max(maxY, c.y[i]);
    }
    minX -= M; minY -= M; maxX += M; maxY += M;
    const cw = maxX - minX + 1, ch = maxY - minY + 1;
    const mask = new Uint8Array(cw * ch);
    const own = new Set();
    for (const i of cellIndices) {
      mask[(c.y[i] - minY) * cw + c.x[i] - minX] = 1;
      own.add(`${c.x[i]},${c.y[i]}`);
    }
    const pxPerCell = CORAL_PX * scaleAt(depth);
    const [left, top] = project(this.width, minX * CORAL_PX, minY * CORAL_PX, depth).map(Math.round);
    // feet: from a cell whose next cell down or to a side is ground and not its own, to the
    // ground as drawn
    const feet = [];
    for (const i of cellIndices) {
      for (const [dx, dy] of [[0, 1], [-1, 0], [1, 0]]) {
        const nx = c.x[i] + dx, ny = c.y[i] + dy;
        if (own.has(`${nx},${ny}`) || !this.groundAt(layer, nx, ny)) continue;
        const [sx, sy] = project(this.width, CORAL_PX * (c.x[i] + 0.5), CORAL_PX * (c.y[i] + 0.5), depth);
        const hit = this.groundAlong(sx, sy, dx, dy);
        if (!hit) continue;
        const ex = hit[0] + dx * 0.8, ey = hit[1] + dy * 0.8;
        feet.push({ x0: sx - left, y0: sy - top, x1: ex - left, y1: ey - top, r: FOOT_FROM * pxPerCell });
        feet.push({ x0: ex - left - dy * 0.6 * pxPerCell, y0: ey - top, x1: ex - left + dy * 0.6 * pxPerCell, y1: ey - top, r: FOOT_ON * pxPerCell * 0.6 });
      }
    }
    // a plate (Montipora) grows at its thin margin, with no knobbed branch ends: no tips drawn
    const row = this.rows && this.rows[colony];
    const plate = !!row && ART_OF_SPECIES[this.hello.species?.[row.species]?.name] === "montipora";
    const tips = plate ? [] : this.shapes.tips.filter((t) => t.colony === colony).map((t) => ({ x: t.x - minX, y: t.y - minY, dir: t.dir }));
    const living = cellIndices.some((i) => !(c.flags[i] & FLAG_DEAD));
    const root = [c.x[cellIndices[0]] - minX, c.y[cellIndices[0]] - minY];
    const make = plate ? plateBody : stonyBody;
    const look = make(mask, cw, ch, pxPerCell, { tips, feet, root, seed: this.seed + colony * 131, living, strength: this.shading });
    // the picture pixels of the body and of its crust on the rock
    const at = [], from = [];
    for (let y = 0; y < look.h; y++) for (let x = 0; x < look.w; x++) {
      const o = y * look.w + x;
      if (!look.inside[o]) continue;
      const px = left + x, py = top + y;
      if (px < 0 || py < 0 || px >= this.width || py >= this.height) continue;
      at.push(py * this.width + px);
      from.push(o);
    }
    const crustAt = [], crustFrom = [];
    if (living) {
      for (let py = Math.max(0, top - CRUST_PX); py < Math.min(this.height, top + look.h + CRUST_PX); py++) {
        for (let px = Math.max(0, left - CRUST_PX); px < Math.min(this.width, left + look.w + CRUST_PX); px++) {
          if (this.scene.faceAt(px, py) !== "rockface") continue;
          const bx0 = px - left, by0 = py - top;
          if (bx0 >= 0 && by0 >= 0 && bx0 < look.w && by0 < look.h && look.inside[by0 * look.w + bx0]) continue;
          let best = -1, bestD = Infinity;
          for (let y = Math.max(0, by0 - CRUST_PX); y <= Math.min(look.h - 1, by0 + CRUST_PX); y++) {
            for (let x = Math.max(0, bx0 - CRUST_PX); x <= Math.min(look.w - 1, bx0 + CRUST_PX); x++) {
              if (!look.inside[y * look.w + x]) continue;
              const d = (x - bx0) ** 2 + (y - by0) ** 2;
              if (d < bestD) { bestD = d; best = y * look.w + x; }
            }
          }
          if (best < 0 || bestD > CRUST_PX * CRUST_PX) continue;
          crustAt.push(py * this.width + px);
          crustFrom.push(best);
        }
      }
    }
    // the polyps' places, each with its patch
    const patchCells = cellIndices.filter((i) => c.flags[i] & FLAG_PATCH);
    const sites = look.sites.map((s) => {
      const gx = minX + (s.x + 0.5) / pxPerCell, gy = minY + (s.y + 0.5) / pxPerCell;
      let best = -1, bestD = Infinity;
      for (const i of patchCells) {
        const d = (c.x[i] + 0.5 - gx) ** 2 + (c.y[i] + 0.5 - gy) ** 2;
        if (d < bestD) { bestD = d; best = i; }
      }
      return { ...s, patch: best >= 0 ? this.shapes.patchOfCell[best] : -1, chance: hash(s.x, s.y, this.seed + 17) };
    });
    return {
      colony, stalk: null, layer, depth, minX, minY, cw, ch, mask, body: look, pxPerCell, left, top,
      cellIndices, shade: look.factor, at: Int32Array.from(at), from: Int32Array.from(from),
      rgb: new Uint8Array(3 * at.length), known: new Uint8Array(at.length),
      crustAt: Int32Array.from(crustAt), crustFrom: Int32Array.from(crustFrom), crustRgb: new Uint8Array(3 * crustAt.length),
      crustOk: new Uint8Array(crustAt.length), sites, siteLin: new Float32Array(3 * sites.length),
      values: new Float32Array(cw * ch * CHANNELS), living: 0,
    };
  }

  makeStalk(st, k, cellIndices) {
    if (!cellIndices.length || !st.steps.length) return null;
    const c = this.shapes.cells;
    const colony = st.colony;
    const depth = this.colonyDepth[colony];
    const scale = scaleAt(depth);
    const points = st.steps.map(([x, y]) => project(this.width, CORAL_PX * (x + 0.5), CORAL_PX * (y + 0.5), depth));
    const line = stalkLine(points);
    const species = this.hello.species?.[this.rows[colony]?.species];
    const across = species?.soft?.stalk_width_cells ?? STALK_CELLS;
    // (a little over half its cells' width, so neighbouring stalks touch without a seam)
    const radius = (STALK_FILL * across * CORAL_PX * scale) / 2;
    // the cells of each step: those nearest it
    const stepCells = st.steps.map(() => []);
    for (const i of cellIndices) {
      let best = 0, bestD = Infinity;
      st.steps.forEach(([x, y], s) => {
        const d = (c.x[i] - x) ** 2 + (c.y[i] - y) ** 2;
        if (d < bestD) { bestD = d; best = s; }
      });
      stepCells[best].push(i);
    }
    const patches = cellIndices.filter((i) => c.flags[i] & FLAG_PATCH).map((i) => this.shapes.patchOfCell[i]);
    const count = polypCount(st, species);
    const seed = this.seed + 977 * k + 31 * colony;
    return {
      colony, stalk: k, layer: this.layerOf(colony), depth, steps: st.steps, line, radius, stepCells, patches,
      cellIndices, crown: crownLayout(Math.min(count, CROWN_SHOWN), seed, XENIA_RATE_SPREAD), seed, phase: phaseOf(st.steps[0][0], st.steps[0][1]),
      bentLine: lineBuffers(line.n), toneLin: new Float32Array(3 * st.steps.length), toneOk: false,
      side: phaseOf(st.steps[0][1], st.steps[0][0]) < 0.5 ? -1 : 1,
    };
  }

  // The clump at the feet of a soft colony's stalks and their feet on the rock: pieces drawn as
  // short tubes and knobs, in picture pixels.
  makeFeet(colony) {
    const stalks = this.stalkBodies.filter((s) => s && s.colony === colony);
    if (!stalks.length) return null;
    const pieces = [];
    for (const s of stalks) {
      const { line, radius } = s;
      const x = line.x[0], y = line.y[0];
      // toward the rock: back along the stalk's first way, else down
      let hit = this.groundAlong(x, y, -line.tx[0], -line.ty[0]);
      if (!hit) hit = this.groundAlong(x, y, 0, 1);
      if (hit && hit[2] > 0) {
        const len = Math.hypot(hit[0] - x, hit[1] - y) || 1;
        const ux = (hit[0] - x) / len, uy = (hit[1] - y) / len;
        pieces.push({ x0: x, y0: y, x1: hit[0] + ux, y1: hit[1] + uy, r: radius * 1.3, stalk: s.stalk });
      }
      pieces.push({ x0: x, y0: y, x1: x, y1: y, r: radius * 1.35, stalk: s.stalk });
    }
    // neighbouring feet merge into one clump
    for (let a = 0; a < stalks.length; a++) for (let b = a + 1; b < stalks.length; b++) {
      const p = stalks[a].line, q = stalks[b].line;
      const d = Math.hypot(p.x[0] - q.x[0], p.y[0] - q.y[0]);
      if (d >= 5 * stalks[a].radius) continue;
      // each half belongs to the stalk whose foot it leaves
      const mx = (p.x[0] + q.x[0]) / 2, my = (p.y[0] + q.y[0]) / 2;
      pieces.push({ x0: p.x[0], y0: p.y[0], x1: mx, y1: my, r: stalks[a].radius * 1.15, stalk: stalks[a].stalk });
      pieces.push({ x0: q.x[0], y0: q.y[0], x1: mx, y1: my, r: stalks[b].radius * 1.15, stalk: stalks[b].stalk });
    }
    return pieces;
  }

  hasPatch(p) {
    return p >= 0 && this.state && (!this.state.has || this.state.has[p]);
  }

  meanPatches(patches, col) {
    let n = 0, sym = 0, host = 0, pigment = 0;
    const light = new Float32Array(NB);
    for (const p of patches) {
      if (!this.hasPatch(p)) continue;
      n++;
      sym += this.state.sym[p];
      host += this.state.host[p];
      pigment += this.state.pigment[p];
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
    return { sym: sym / n, host: host / n, pigment: pigment / n, light };
  }

  // ---- colours: worked out when the coral state or the light changes ----

  colourBodies() {
    if (!this.shapes) return;
    for (const body of this.bodies) if (body) this.colourStony(body);
    for (const s of this.stalkBodies) if (s) this.colourStalk(s);
  }

  colourStony(body) {
    body.values.fill(0);
    body.living = 0;
    body.known.fill(0);
    body.crustOk.fill(0);
    const art = this.artOf[body.colony];
    if (!art) return;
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
        info = { sym: 0, host: 0, pigment: 0, light: this.placeLight(c.layer[i], c.x[i], c.y[i]) };
      } else {
        const p = this.shapes.patchOfCell[i];
        info = (c.flags[i] & FLAG_PATCH) && this.hasPatch(p) ? {
          sym: this.state.sym[p], host: this.state.host[p], pigment: this.state.pigment[p],
          light: this.state.light.subarray(NB * p, NB * p + NB),
        } : mean;
      }
      if (!info) continue;
      const hostCm2 = dead ? 0 : (info.host / 127) * art.hostCm2;
      const skel = art.kind === "pocillopora" || art.kind === "montipora" ? REFLECTANCE.sand : WHITE;
      if (dead) body.values.set(skel, at);
      else {
        hostReflectance(art.pigments, hostCm2, this.host);
        tissueReflectance(skel, 0, this.host, 0, art.swatch, info.sym, info.pigment, this.refl);
        body.values.set(this.refl, at);
        body.living++;
      }
      for (let b = 0; b < NB; b++) body.values[at + LIGHT_AT + b] = info.light[b];
      body.values[at + HOST_AT] = hostCm2;
      body.values[at + SYM_AT] = dead ? 0 : info.sym;
      body.values[at + PIGMENT_AT] = dead ? 0 : info.pigment;
      body.values[at + KNOWN_AT] = 1;
      body.values[at + LIVING_AT] = dead ? 0 : 1;
    }
    const look = body.body;
    // the body's pixels
    for (let k = 0; k < body.at.length; k++) {
      const o = body.from[k];
      const [x, y] = drawnFrom(look, o);
      sampleCells(body.values, CHANNELS, body.mask, body.cw, body.ch, body.pxPerCell, x, y, this.sample);
      if (this.sample[KNOWN_AT] < 0.5) continue;
      const p = body.at[k], py = Math.floor(p / this.width);
      this.currentColony = body.colony;
      this.fillLightRefl();
      // near a growing tip the tissue is thinner and its symbionts fewer: paler, its colour
      // nearer grey (its hue kept; it is lighter by the factor's tip share)
      const pale = look.pale[o] * TIP_GREY * this.sample[LIVING_AT];
      if (pale > 0) {
        let mean = 0;
        for (let b = 0; b < NB; b++) mean += this.refl[b] / NB;
        for (let b = 0; b < NB; b++) this.refl[b] += (mean - this.refl[b]) * pale;
      }
      const glow = this.sample[LIVING_AT] >= 0.5 ? this.sampleGlow() : null;
      this.lit(this.light, this.refl, look.factor[o], glow);
      const h = this.scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], py, body.depth, this.hz);
      body.rgb[3 * k] = Math.round(h[0]); body.rgb[3 * k + 1] = Math.round(h[1]); body.rgb[3 * k + 2] = Math.round(h[2]);
      body.known[k] = 1;
    }
    // the crust's colour (mixed over the rock each frame)
    for (let k = 0; k < body.crustAt.length; k++) {
      const o = body.crustFrom[k];
      const [x, y] = drawnFrom(look, o);
      sampleCells(body.values, CHANNELS, body.mask, body.cw, body.ch, body.pxPerCell, x, y, this.sample);
      if (this.sample[KNOWN_AT] < 0.5 || this.sample[LIVING_AT] < 0.5) continue;
      this.fillLightRefl();
      this.lit(this.light, this.refl, 1, null);
      const py = Math.floor(body.crustAt[k] / this.width);
      const h = this.scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], py, body.depth, this.hz);
      body.crustRgb[3 * k] = Math.round(h[0]); body.crustRgb[3 * k + 1] = Math.round(h[1]); body.crustRgb[3 * k + 2] = Math.round(h[2]);
      body.crustOk[k] = 1;
    }
    // the polyps' colour: the tissue at their place with a share POLYP_SYM of its symbionts and
    // nothing under it but the tentacle's own pale flesh, unshaded, with its glow
    body.sites.forEach((s, k) => {
      sampleCells(body.values, CHANNELS, body.mask, body.cw, body.ch, body.pxPerCell, ...drawnFrom(look, s.y * look.w + s.x), this.sample);
      if (this.sample[KNOWN_AT] < 0.5 || this.sample[LIVING_AT] < 0.5) { body.siteLin[3 * k] = -1; return; }
      this.fillLightRefl();
      hostReflectance(art.pigments, this.sample[HOST_AT], this.host);
      tissueReflectance(WHITE, 0, this.host, 0, art.swatch, POLYP_SYM * this.sample[SYM_AT], this.sample[PIGMENT_AT], this.refl);
      this.currentColony = body.colony;
      this.shownLin(this.light, this.refl, this.lin, 0, this.sampleGlow());
      body.siteLin[3 * k] = this.lin[0]; body.siteLin[3 * k + 1] = this.lin[1]; body.siteLin[3 * k + 2] = this.lin[2];
    });
  }

  // A stalk's colour along it, per step: its cells' tissue, lit by the stalk's lit face (the
  // brightest light among its cells: the simulation shadows the cells inside and under a stalk,
  // which are no surface of the drawn body).
  colourStalk(s) {
    s.toneOk = false;
    const art = this.artOf[s.colony];
    if (!art) return;
    const c = this.shapes.cells;
    let bestP = -1, bestSum = -1;
    for (const p of s.patches) {
      if (!this.hasPatch(p)) continue;
      let sum = 0;
      for (let b = 0; b < NB; b++) sum += this.state.light[NB * p + b];
      if (sum > bestSum) { bestSum = sum; bestP = p; }
    }
    const fallback = this.meanPatches(s.patches, s.colony);
    if (!fallback) return;
    const light = bestP >= 0 ? this.state.light.subarray(NB * bestP, NB * bestP + NB) : fallback.light;
    s.light = Float32Array.from(light);
    const hostOf = (sym, host, pigment) => {
      const hostCm2 = (host / 127) * art.hostCm2;
      hostReflectance(art.pigments, hostCm2, this.host);
      return tissueReflectance(WHITE, 0, this.host, 0, art.swatch, sym, pigment, new Float32Array(NB));
    };
    s.stepCells.forEach((cells, k) => {
      const ps = cells.filter((i) => c.flags[i] & FLAG_PATCH).map((i) => this.shapes.patchOfCell[i]);
      const info = this.meanPatches(ps, -1) || fallback;
      this.shownLin(light, hostOf(info.sym, info.host, info.pigment), this.lin, 0, null);
      s.toneLin[3 * k] = this.lin[0]; s.toneLin[3 * k + 1] = this.lin[1]; s.toneLin[3 * k + 2] = this.lin[2];
    });
    // the polyps' thin flesh holds a share POLYP_SYM of the symbionts of the far end's tissue
    const far = this.meanPatches(s.stepCells[s.stepCells.length - 1].filter((i) => c.flags[i] & FLAG_PATCH).map((i) => this.shapes.patchOfCell[i]), -1) || fallback;
    this.shownLin(light, hostOf(POLYP_SYM * far.sym, far.host, far.pigment), this.lin, 0, null);
    s.crownLin = Float32Array.from(this.lin.subarray(0, 3));
    s.toneOk = true;
  }

  // ---- a frame ----

  drawLayer(layer) {
    if (!this.shapes) return;
    for (const body of this.bodies) {
      if (!body || body.layer !== layer || !this.artOf[body.colony]) continue;
      this.drawCrust(body);
      this.drawStony(body);
    }
    for (let col = 0; col < this.colonyFeet.length; col++) {
      if (this.layerOf(col) !== layer || !this.artOf[col]) continue;
      this.drawSoftColony(col);
    }
    this.closePinholes(layer);
    for (let k = 0; k < this.touchedN; k++) this.zbuf[this.touched[k]] = -Infinity;
    this.touchedN = 0;
  }

  // A soft body is drawn by sampling its surface every half pixel; where two tubes' edges meet,
  // a pixel can fall between the samples of both. Such a pinhole (a pixel no sample hit, with
  // three or four of its four neighbours drawn) takes the mean of those neighbours.
  closePinholes(layer) {
    const W = this.width, H = this.height, z = this.zbuf, px = this.pixels;
    const hit = this.hitColony[layer], hs = this.hitStalk[layer];
    const n = this.touchedN;
    for (let k = 0; k < n; k++) {
      const p0 = this.touched[k];
      for (let di = 0; di < 4; di++) {
        const p = p0 + (di === 0 ? 1 : di === 1 ? -1 : di === 2 ? W : -W);
        if (p < W || p >= W * (H - 1) || p % W === 0 || p % W === W - 1 || z[p] !== -Infinity) continue;
        let m = 0, r = 0, g = 0, b = 0, top = -Infinity, from = p0;
        for (let ei = 0; ei < 4; ei++) {
          const q = p + (ei === 0 ? 1 : ei === 1 ? -1 : ei === 2 ? W : -W);
          if (z[q] === -Infinity) continue;
          m++;
          r += px[4 * q]; g += px[4 * q + 1]; b += px[4 * q + 2];
          if (z[q] > top) { top = z[q]; from = q; }
        }
        if (m < 3) continue;
        px[4 * p] = Math.round(r / m); px[4 * p + 1] = Math.round(g / m); px[4 * p + 2] = Math.round(b / m);
        z[p] = top;
        this.touch(p);
        hit[p] = hit[from];
        hs[p] = hs[from];
      }
    }
  }

  drawCrust(body) {
    const px = this.pixels, hit = this.hitColony[body.layer], hs = this.hitStalk[body.layer];
    for (let k = 0; k < body.crustAt.length; k++) {
      if (!body.crustOk[k]) continue;
      const p = body.crustAt[k], at = 4 * p;
      for (let ch = 0; ch < 3; ch++) px[at + ch] = Math.round((1 - CRUST_SHARE) * px[at + ch] + CRUST_SHARE * body.crustRgb[3 * k + ch]);
      hit[p] = body.colony + 1;
      hs[p] = 0;
    }
  }

  drawStony(body) {
    const px = this.pixels, hit = this.hitColony[body.layer], hs = this.hitStalk[body.layer];
    for (let k = 0; k < body.at.length; k++) {
      if (!body.known[k]) continue;
      const p = body.at[k], at = 4 * p;
      px[at] = body.rgb[3 * k]; px[at + 1] = body.rgb[3 * k + 1]; px[at + 2] = body.rgb[3 * k + 2];
      hit[p] = body.colony + 1;
      hs[p] = 0;
    }
    this.drawStonyPolyps(body);
  }

  // Polyps out of the corallites, each as far out as its patch's extension (eased, so they come
  // out and go in smoothly) times its own seeded share: on its corallite a pale speck, round it
  // a tuft of tentacles over the surface, and at the outline tentacles reaching out beyond it,
  // thinner and more see-through further out. Polyps in leave the colony smooth and crisp.
  drawStonyPolyps(body) {
    if (!this.state || !this.state.ext) return;
    const look = body.body;
    const inside = (x, y) => x >= 0 && y >= 0 && x < look.w && y < look.h && look.inside[y * look.w + x];
    for (let k = 0; k < body.sites.length; k++) {
      const s = body.sites[k];
      if (body.siteLin[3 * k] < 0 || !this.hasPatch(s.patch)) continue;
      const e = Math.min(1, this.state.ext[s.patch] * (1 + POLYP_SPREAD * (s.chance - 0.5)));
      if (!(e > 0)) continue;
      this.lin2[0] = body.siteLin[3 * k]; this.lin2[1] = body.siteLin[3 * k + 1]; this.lin2[2] = body.siteLin[3 * k + 2];
      this.putLin(body.left + s.x, body.top + s.y, this.lin2, POLYP_PALE, POLYP_SHARE * e * (look.source ? 0.5 : 1), body);
      if (look.source) continue;
      for (const [i, j] of NEIGHBOURS4) {
        if (inside(s.x + i, s.y + j)) this.putLin(body.left + s.x + i, body.top + s.y + j, this.lin2, POLYP_PALE, TUFT_SHARE * e, body);
      }
      if (!s.edge) continue;
      // out along the surface's way to the first pixel outside, then on as far as they reach
      const reach = FUZZ_REACH * e;
      let drawn = 0, lastX = -1, lastY = -1;
      for (let t = 0.5; t < 6 && drawn < Math.ceil(reach); t += 0.5) {
        const bx = Math.floor(s.x + 0.5 + s.nx * t), by = Math.floor(s.y + 0.5 + s.ny * t);
        if (bx === lastX && by === lastY) continue;
        lastX = bx; lastY = by;
        if (inside(bx, by)) {
          if (drawn > 0) break;
          continue;
        }
        drawn++;
        const share = (FUZZ_SHARE * Math.min(1, reach - (drawn - 1))) / drawn;
        this.putLin(body.left + bx, body.top + by, this.lin2, FUZZ_PALE, share, body);
      }
    }
  }

  // Writes the linear colour `lin` × `factor` at picture pixel (x, y), mixed in by `share`, for
  // a stony body.
  putLin(x, y, lin, factor, share, body) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    linearToBytes(lin, rolled(lin, factor), this.rgb, 0);
    const c = this.scene.hazed(this.rgb[0], this.rgb[1], this.rgb[2], y, body.depth, this.hz);
    const p = y * this.width + x, at = 4 * p, px = this.pixels;
    for (let ch = 0; ch < 3; ch++) px[at + ch] = Math.round(px[at + ch] + (c[ch] - px[at + ch]) * share);
    this.hitColony[body.layer][p] = body.colony + 1;
    this.hitStalk[body.layer][p] = 0;
  }

  // The painter xenia.js draws through: the current stalk's colours, a depth per pixel.
  makePainter() {
    const self = this;
    return {
      stalk: null,
      put(x, y, z, tone, factor, blend) {
        const s = this.stalk;
        const px = Math.floor(x), py = Math.floor(y);
        if (px < 0 || py < 0 || px >= self.width || py >= self.height) return;
        const p = py * self.width + px;
        const n = s.steps.length;
        const f = Math.min(n - 1, Math.max(0, tone * (n - 1)));
        const i = Math.floor(f), t = f - i, j = Math.min(n - 1, i + 1);
        const lin = self.lin2;
        if (tone >= CROWN_TONE && s.crownLin) lin.set(s.crownLin);
        else for (let ch = 0; ch < 3; ch++) lin[ch] = s.toneLin[3 * i + ch] * (1 - t) + s.toneLin[3 * j + ch] * t;
        linearToBytes(lin, rolled(lin, factor), self.rgb, 0);
        const c = self.scene.hazed(self.rgb[0], self.rgb[1], self.rgb[2], py, s.depth, self.hz);
        const r = Math.round(c[0]), g = Math.round(c[1]), b = Math.round(c[2]);
        // (as a kept sample holds it, so that a drawing laid again falls as it first did)
        z = Math.fround(z);
        if (this.keep) this.keep.push(p, z, blend, r, g, b);
        self.lay(s, p, z, blend, r, g, b);
      },
      // the drawing being kept (a Kept), or null
      keep: null,
    };
  }

  touch(p) {
    if (this.touchedN === this.touched.length) {
      const grown = new Int32Array(2 * this.touched.length);
      grown.set(this.touched);
      this.touched = grown;
    }
    this.touched[this.touchedN++] = p;
  }

  // Lays one sample of a soft body's drawing at picture pixel `p`, depth `z`: over what is
  // further back (`blend` 1), mixed in (between 0 and 1), or as an outline (below 0: only over
  // something drawn further back).
  lay(s, p, z, blend, r, g, b) {
    const zbuf = this.zbuf;
    if (blend < 0) {
      if (zbuf[p] === -Infinity || zbuf[p] >= z) return;
      zbuf[p] = z;
      blend = 1;
    } else if (blend >= 1) {
      if (z <= zbuf[p]) return;
      if (zbuf[p] === -Infinity) this.touch(p);
      zbuf[p] = z;
    } else if (zbuf[p] > z + 1) return;
    const at = 4 * p, out = this.pixels;
    if (blend >= 1) {
      out[at] = r; out[at + 1] = g; out[at + 2] = b;
    } else {
      out[at] = Math.round(out[at] + (r - out[at]) * blend);
      out[at + 1] = Math.round(out[at + 1] + (g - out[at + 1]) * blend);
      out[at + 2] = Math.round(out[at + 2] + (b - out[at + 2]) * blend);
    }
    this.hitColony[s.layer][p] = s.colony + 1;
    this.hitStalk[s.layer][p] = s.stalk + 1;
  }

  // Draws `draw()` through the painter for stalk `s` and keeps its samples in `kept`.
  record(s, kept, draw) {
    const painter = this.painter;
    kept.n = 0;
    painter.stalk = s;
    painter.keep = kept;
    draw();
    painter.keep = null;
  }

  // Lays a kept drawing of stalk `s` again: the same samples in the same order.
  replay(s, kept) {
    const { at, z, blend, rgb } = kept;
    for (let k = 0; k < kept.n; k++) this.lay(s, at[k], z[k], blend[k], rgb[3 * k], rgb[3 * k + 1], rgb[3 * k + 2]);
  }

  // How far a stalk leans and droops now (picture pixels).
  stalkMotion(s) {
    const flow = this.state?.colonyFlow || [];
    const vx = 2 * s.colony < flow.length ? flow[2 * s.colony] : 0;
    const fl = flutter(s.phase, this.state?.flutterMs?.[s.colony] ?? 0, vx);
    const length = s.line.length;
    let ext = 0, n = 0;
    for (const p of s.patches) if (this.hasPatch(p)) { ext += this.state.ext[p]; n++; }
    ext = n ? ext / n : 1;
    return { lean: leanPx(vx, length, fl), droop: DROOP * length * (1 - ext), ext };
  }

  // A soft colony's drawing is made of many samples (a stalk's tube, each polyp), and making
  // them is most of a frame's work. Each part's samples are therefore kept with their colours
  // and laid again in the following frames, until the part changed by a step one can see: the
  // stalk leant or drooped a quarter of a pixel further, the polyps came a 64th further out, a
  // polyp's hand opened or closed by a 16th, or the colours changed (`colourVersion`).
  drawSoftColony(col) {
    const painter = this.painter;
    const version = this.colourVersion;
    // the clump at the feet, below the stalks: it does not move
    for (const piece of this.colonyFeet[col] || []) {
      const s = this.stalkBodies[piece.stalk];
      if (!s || !s.toneOk) continue;
      if (piece.kept && piece.keptVersion === version) {
        this.replay(s, piece.kept);
        continue;
      }
      if (!piece.kept) piece.kept = new Kept();
      piece.keptVersion = version;
      this.record(s, piece.kept, () => {
        const len = Math.hypot(piece.x1 - piece.x0, piece.y1 - piece.y0);
        if (len < 0.5) { drawKnob(painter, piece.x0, piece.y0, piece.r, -piece.r, 0); return; }
        const line = stalkLine([[piece.x0, piece.y0], [piece.x1, piece.y1]]);
        for (let i = 0; i < line.n; i++) { line.tx[i] = (piece.x1 - piece.x0) / len; line.ty[i] = (piece.y1 - piece.y0) / len; }
        drawTube(painter, line, line.n, piece.r / 1.35, -piece.r, s.seed + 5);
      });
    }
    for (const s of this.stalkBodies) {
      if (!s || s.colony !== col || !s.toneOk) continue;
      const m = this.stalkMotion(s);
      const lean = Math.round(m.lean * 4) / 4, droop = Math.round(m.droop * 4) / 4;
      const k = s.kept || (s.kept = { version: -1, lean: NaN, droop: NaN, tube: new Kept(), turn: 0, polyps: [] });
      if (k.version !== version || k.lean !== lean || k.droop !== droop) {
        k.version = version;
        k.lean = lean;
        k.droop = droop;
        // (the polyps stand on the stalk's end: they are drawn anew with it)
        k.turn++;
        const b = bent(s.line, bendOf(s.line, lean, droop, s.side), s.bentLine);
        this.record(s, k.tube, () => drawTube(painter, b, s.line.n, s.radius, 0, s.seed));
      } else {
        this.replay(s, k.tube);
      }
      this.drawCrown(s, s.bentLine, m.ext, k);
    }
  }

  drawCrown(s, b, ext, k) {
    const n = s.line.n;
    const ex = b.x[n - 1], ey = b.y[n - 1], wx = b.tx[n - 1], wy = b.ty[n - 1];
    // the beat of the stalk's polyps: only the cells that carry them pulse (the far end's), so
    // the furthest-run beat among the stalk's patches is theirs, and so is that patch's pulse: it
    // sets how often the polyps rest and how far they close (motion.js)
    let beatMs = 0, pulse = 0;
    if (this.state.beatMs) for (const p of s.patches) {
      if (!this.hasPatch(p)) continue;
      const q = this.state.pulse ? this.state.pulse[p] : 1;
      if (this.state.beatMs[p] > beatMs || (this.state.beatMs[p] === beatMs && q > pulse)) {
        beatMs = this.state.beatMs[p];
        pulse = q;
      }
    }
    const beats = (beatMs * XENIA_BEATS_PER_MIN) / 60000;
    const rest = restShare(pulse), depth = closeDepth(pulse);
    const scale = scaleAt(s.depth);
    const out = Math.round(ext * 64);
    // a short stalk carries its polyps on shorter stems, so its crown does not hang over its neighbours' feet
    const short = Math.min(1, s.line.length / STEM_FULL_PX);
    // the hindmost first: each hand shades those behind it
    const order = s.crown.map((p, q) => [polypAxis(p, wx, wy)[2], q]).sort((a, b) => a[0] - b[0]);
    for (const [, q] of order) {
      const p = s.crown[q];
      const open = Math.round(polypOpenness(p, beats, rest, depth) * 16);
      const key = (k.turn * 128 + out) * 32 + open;
      const kp = k.polyps[q] || (k.polyps[q] = { key: -1, kept: new Kept() });
      if (kp.key === key) {
        this.replay(s, kp.kept);
        continue;
      }
      kp.key = key;
      this.record(s, kp.kept, () =>
        drawPolyp(this.painter, ex, ey, wx, wy, s.radius, p, open / 16, out / 64, BUD_BELOW, 0, p.stem * short, p.size * scale));
    }
  }

  // A piece adrift: a small closed xenia at its place and depth.
  drawAdrift(rows, front) {
    for (let col = 0; col < rows.length; col++) {
      const row = rows[col], drift = row.adrift;
      if (!drift || (drift.depth < 0.3) !== front) continue;
      const art = this.artOf[col];
      if (!art || art.kind !== "xenia") continue;
      const scale = scaleAt(drift.depth);
      const [x, y] = project(this.width, drift.x * this.scene.cellPx, drift.y * this.scene.cellPx, drift.depth);
      const light = this.placeLight(drift.depth < 0.3 ? 1 : 0, Math.floor(2 * drift.x), Math.floor(2 * drift.y));
      hostReflectance(art.pigments, art.hostCm2, this.host);
      const refl = tissueReflectance(WHITE, 0, this.host, 0, art.swatch, 255, 255, new Float32Array(NB));
      this.shownLin(light, refl, this.lin, 0, null);
      const piece = { colony: col, stalk: -1, layer: front ? 1 : 0, depth: drift.depth, steps: [0], toneLin: Float32Array.from(this.lin.subarray(0, 3)) };
      const painter = this.painter;
      painter.stalk = piece;
      const r = 2.6 * scale;
      drawKnob(painter, x, y, r, 0, 0);
      for (let q = 0; q < 4; q++) {
        const a = -Math.PI / 2 + (q - 1.5) * 0.6;
        drawKnob(painter, x + Math.cos(a) * r, y + Math.sin(a) * r, 1.1 * scale, r, 0, 1.05);
      }
      for (let k = 0; k < this.touchedN; k++) this.zbuf[this.touched[k]] = -Infinity;
      this.touchedN = 0;
    }
  }

  sampleGlow() {
    const art = this.artOf[this.currentColony];
    return art && art.glowing ? emitted(this.light, art.pigments, this.sample[HOST_AT], this.glow, this.hello.band_full_umol) : null;
  }

  fillLightRefl() {
    for (let b = 0; b < NB; b++) {
      this.light[b] = this.sample[LIGHT_AT + b];
      this.refl[b] = this.sample[b];
    }
  }

  // The converter's linear colour of a surface in a light, with the night lift (night.js) when
  // the scene has one: every colour of a coral, a mote and the front layer passes here.
  shownLin(light, refl, out, at, glow) {
    const conv = this.scene.converter;
    conv.shown(light, refl, out, at, glow);
    const w = this.scene.weight;
    if (!(w > 0)) return;
    const mine = at === 0 ? out : out.subarray(at, at + 3);
    lifted(mine, nightReflect(conv, refl, this.nightRefl), 1, w, mine);
  }

  lit(light, refl, shade, glow) {
    this.shownLin(light, refl, this.lin, 0, glow);
    linearToBytes(this.lin, rolled(this.lin, shade), this.rgb, 0);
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
    // (what the front layer's sand and rock cover is no longer there to be hit). The sand
    // shows the scene's own colour there, the face at the glass with its grains (sandform.js);
    // the rock its flat front colour.
    const hit = this.hitColony[0], hs = this.hitStalk[0];
    const sp = this.scene.pixels;
    for (let k = 0; k < this.frontN; k++) {
      hit[this.frontIdx[k]] = 0;
      hs[this.frontIdx[k]] = 0;
      const at = this.frontIdx[k] * 4;
      if (this.frontSand[k]) {
        px[at] = sp[at]; px[at + 1] = sp[at + 1]; px[at + 2] = sp[at + 2];
      } else {
        px[at] = this.frontRgb[3 * k]; px[at + 1] = this.frontRgb[3 * k + 1]; px[at + 2] = this.frontRgb[3 * k + 2];
      }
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
        this.shownLin(light, kind === ROCK ? REFLECTANCE.rock : REFLECTANCE.sand, this.lin, 0);
        for (let j = 0; j < cp; j++) for (let i = 0; i < cp; i++) {
          const p = (cp * y + j) * this.width + cp * x + i;
          this.frontIdx[this.frontN] = p;
          this.frontSand[this.frontN] = kind === SAND ? 1 : 0;
          linearToBytes(this.lin, this.frontGrain[p], this.frontRgb, 3 * this.frontN);
          this.frontN++;
        }
      }
    }
  }
}

// The pixel of a stony body whose cells give pixel `o` its light and tissue: itself, or for a
// plate seen from above, which reaches out before and behind its cells, the cell's it belongs to.
function drawnFrom(look, o) {
  const q = look.source ? look.source[o] : o;
  return [q % look.w, Math.floor(q / look.w)];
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
  return art;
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
