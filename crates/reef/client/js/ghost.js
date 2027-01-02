// What is drawn over the tank's picture and is not part of the tank (pure: no DOM): the frag
// being placed from the shop, and the outline of the colony selected.
//
// The frag being placed (the ghost) stands at the place it snapped to (placing.js), drawn as
// a body from its cells (body.js) at GHOST_ALPHA over the picture, in a plain colour of the
// card's colour form. Its cells are the server's frag there (`api/species/NAME/fit`: `cells`,
// `stalks`, `tips` in fine cells of 3 mm) once they have come, and until then the last frag
// the fit gave, moved there, or an upright frag of FRAG_FINE_CELLS. It is drawn at the depth
// the coral scene will draw the colony at (coralscene.js `depthOf`): the rock's, unless it is
// a front frag that does not lie over rock. Where nothing snaps it is grey and stands at the
// pointer's own place.
//
// The outline is one picture pixel round what is drawn of a colony, taken from the coral
// scene's hit maps (coralscene.js: `hitColony`, per layer, the colony's index plus one, the
// front layer on top as `colonyAt` reads them).
//
// Both are given as `{ left, top, w, h, rgba }`: an RGBA image of `w` × `h` picture art pixels
// whose top left corner is at (`left`, `top`) of the picture; its alpha says how much of it
// covers the picture.

import { bodyOf, shadeOf } from "./body.js";
import { cellsOverRock } from "./placing.js";
import { DEPTH, project, scaleAt } from "./projection.js";

// How much of the picture the ghost covers. Source: the plan's Task 20 ("at 70 % opacity").
export const GHOST_ALPHA = 0.7;

// A shop frag's height in fine cells of 3 mm: a stony piece of 5 cm (spec of stage 2's
// completion, 4.3), a soft coral's stalk of 15 mm (reef-core's SOFT_FRAG_M).
export const FRAG_FINE_CELLS = 17;
export const SOFT_FRAG_FINE_CELLS = 5;

// Art pixels per fine cell at the front glass (1.5 mm art pixels, 3 mm fine cells).
const FINE_PX = 2;

// The ghost's colour per colour form, sRGB bytes. Display choice: a plain mark of the form
// while placing, not the simulated colour (which needs the place's light and the patches).
export const FORM_RGB = Object.freeze({
  pink: [214, 120, 160],
  green: [112, 186, 104],
  cream: [226, 212, 178],
});
const OTHER_RGB = [200, 200, 200];

// How far the tips and the crowns are taken toward white, and their reach in fine cells.
const TIP_LIGHTER = 0.35;
const TIP_REACH = 1.5;
const CROWN_REACH = 2.5;

// The outline's colour. Display choice: a pale line that reads over water, rock and sand.
const OUTLINE_RGB = [236, 244, 240];

// How far from upright an earlier frag may lean, its cells' mean seen from its foot, to stand
// in for the frag at another place. Display choice: 20°, about the lean of a frag on a gentle slope.
const LAST_LEAN_MOST = (20 * Math.PI) / 180;

// How far from upright the frag of `shape` (cells and a snapped foot) leans, radians.
function leanOf(shape) {
  const n = shape.cells.length;
  const mx = shape.cells.reduce((s, [x]) => s + x, 0) / n - shape.snapped.x;
  const my = shape.cells.reduce((s, [, y]) => s + y, 0) / n - shape.snapped.y;
  return Math.abs(Math.atan2(mx, -my));
}

// The shape to draw while placing at `place` (`{ layer, x, y, snapped, overRock }`: a place
// snapped to, or with `snapped` false the pointer's own fine cell): the fit's frag (`fit`, an
// answer that snapped), or else `last` (an earlier one) moved to the place if it stands about
// upright (LAST_LEAN_MOST: a frag leaning off a wall would lie wrong elsewhere), or else an upright
// frag of FRAG_FINE_CELLS with its foot there, a stem that forks, or for a soft coral (`soft`)
// a short stalk. Grey unless the frag is the fit's or the place is a snapped one. Over rock
// as the place says, or for the fit's frag as its cells lie on `scene` (placing.js
// cellsOverRock), when a scene is given. Returns `{ layer, cells, stalks, tips, grey, overRock }`.
export function ghostShape(fit, place, last, soft = false, scene = null) {
  const overRock = Boolean(place && place.overRock);
  const grey = !(place && place.snapped);
  if (fit && fit.snapped && (fit.cells || []).length > 0) {
    return {
      layer: fit.snapped.layer, cells: fit.cells, stalks: fit.stalks || [], tips: fit.tips || [], grey: false,
      overRock: scene ? cellsOverRock(fit.cells, scene) : overRock,
    };
  }
  if (last && last.snapped && (last.cells || []).length > 0 && leanOf(last) <= LAST_LEAN_MOST) {
    const dx = place.x - last.snapped.x;
    const dy = place.y - last.snapped.y;
    return {
      layer: place.layer,
      cells: last.cells.map(([x, y]) => [x + dx, y + dy]),
      stalks: (last.stalks || []).map((s) => ({ ...s, steps: s.steps.map(([x, y]) => [x + dx, y + dy]) })),
      tips: (last.tips || []).map((t) => ({ ...t, x: t.x + dx, y: t.y + dy })),
      grey,
      overRock,
    };
  }
  const cells = [];
  if (soft) {
    for (let k = 0; k < SOFT_FRAG_FINE_CELLS; k++) for (let dx = -1; dx <= 1; dx++) cells.push([place.x + dx, place.y - k]);
    return { layer: place.layer, cells, stalks: [], tips: [], grey, overRock };
  }
  // a branch three cells wide (9 mm) that forks about a centimetre above its foot, as the
  // species does, into two arms spreading as they rise
  const stem = 3;
  for (let k = 0; k < FRAG_FINE_CELLS; k++) {
    const y = place.y - k;
    const spread = Math.ceil((k - stem + 1) * 0.7) + 1;
    const arm = k < stem ? [0] : [-spread, spread];
    for (const a of arm) for (let dx = -1; dx <= 1; dx++) cells.push([place.x + a + dx, y]);
  }
  return {
    layer: place.layer, cells: [...new Map(cells.map((c) => [c.join(), c])).values()], stalks: [], tips: [], grey, overRock,
  };
}

// The ghost's image for `shape` (from ghostShape) of colour form `form`, in a picture `tankW`
// art pixels wide; null for a shape without cells.
export function ghostImage(shape, form, tankW) {
  const cells = shape.cells || [];
  if (cells.length === 0) return null;
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const [x, y] of cells) {
    minX = Math.min(minX, x); maxX = Math.max(maxX, x);
    minY = Math.min(minY, y); maxY = Math.max(maxY, y);
  }
  // a cell of room on every side, for the rounded outline
  minX -= 1; minY -= 1; maxX += 1; maxY += 1;
  const cw = maxX - minX + 1, ch = maxY - minY + 1;
  const mask = new Uint8Array(cw * ch);
  for (const [x, y] of cells) mask[(y - minY) * cw + (x - minX)] = 1;
  const depth = shape.layer === "front" && !shape.overRock ? DEPTH.front : DEPTH.rock;
  const pxPerCell = FINE_PX * scaleAt(depth);
  const body = bodyOf(mask, cw, ch, pxPerCell, { below: 0, seed: 1 });
  const shade = shadeOf(body);
  const [left, top] = project(tankW, minX * FINE_PX, minY * FINE_PX, depth).map(Math.round);
  let base = FORM_RGB[form] || OTHER_RGB;
  if (shape.grey) {
    const g = Math.round((base[0] + base[1] + base[2]) / 3);
    base = [g, g, g];
  }
  // the tips and the stalks' ends, paler: [x, y, reach] in fine cells (cell centres)
  const light = [
    ...(shape.tips || []).map((t) => [t.x + 0.5, t.y + 0.5, TIP_REACH]),
    ...(shape.stalks || []).filter((s) => s.steps.length > 0)
      .map((s) => [s.steps[s.steps.length - 1][0] + 0.5, s.steps[s.steps.length - 1][1] + 0.5, CROWN_REACH]),
  ];
  const alpha = Math.round(255 * GHOST_ALPHA);
  const rgba = new Uint8ClampedArray(body.w * body.h * 4);
  for (let y = 0; y < body.h; y++) for (let x = 0; x < body.w; x++) {
    const o = y * body.w + x;
    if (!body.inside[o]) continue;
    const u = minX + (x + 0.5) / pxPerCell, v = minY + (y + 0.5) / pxPerCell;
    const pale = light.some(([lx, ly, r]) => (u - lx) ** 2 + (v - ly) ** 2 <= r * r);
    for (let k = 0; k < 3; k++) {
      const c = base[k] * shade[o];
      rgba[4 * o + k] = Math.round(pale ? c + (255 - c) * TIP_LIGHTER : c);
    }
    rgba[4 * o + 3] = alpha;
  }
  return { left, top, w: body.w, h: body.h, rgba };
}

// The outline of colony `colony` (its index in the shapes) as drawn in a picture of `w` × `h`
// art pixels: every pixel beside one where the colony is seen (4 neighbours), which is not
// itself the colony seen. `hits` are the coral scene's hit maps `[rock, front]`, each holding
// the colony's index plus one per picture pixel (0: none); the front layer's hides the rock
// layer's. Null when the colony is not seen anywhere.
export function outlineImage(hits, w, h, colony) {
  const [rock, front] = hits;
  const want = colony + 1;
  const seen = (p) => front[p] === want || (front[p] === 0 && rock[p] === want);
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (!seen(y * w + x)) continue;
    minX = Math.min(minX, x); maxX = Math.max(maxX, x);
    minY = Math.min(minY, y); maxY = Math.max(maxY, y);
  }
  if (minX === Infinity) return null;
  const left = Math.max(0, minX - 1), top = Math.max(0, minY - 1);
  const right = Math.min(w - 1, maxX + 1), bottom = Math.min(h - 1, maxY + 1);
  const iw = right - left + 1, ih = bottom - top + 1;
  const rgba = new Uint8ClampedArray(iw * ih * 4);
  for (let y = top; y <= bottom; y++) for (let x = left; x <= right; x++) {
    const p = y * w + x;
    if (seen(p)) continue;
    const beside = (x > 0 && seen(p - 1)) || (x < w - 1 && seen(p + 1)) || (y > 0 && seen(p - w)) || (y < h - 1 && seen(p + w));
    if (!beside) continue;
    const o = 4 * ((y - top) * iw + (x - left));
    rgba[o] = OUTLINE_RGB[0]; rgba[o + 1] = OUTLINE_RGB[1]; rgba[o + 2] = OUTLINE_RGB[2]; rgba[o + 3] = 255;
  }
  return { left, top, w: iw, h: ih, rgba };
}

// Palette tints for an animal sprite ghost (trochus.js indices 1..10) when valid vs invalid.
const ANIMAL_VALID_RGB = [
  null,
  [222, 206, 178],
  [164, 96, 78],
  [84, 72, 66],
  [132, 146, 126],
  [78, 86, 82],
  [214, 210, 198],
  [172, 158, 138],
  [116, 68, 58],
  [160, 170, 152],
  [240, 230, 208],
];

// The same for a crab's (crab.js indices 1..11).
export const CRAB_GHOST_RGB = [
  null,
  [122, 92, 68],
  [70, 52, 42],
  [138, 106, 78],
  [156, 110, 70],
  [226, 222, 208],
  [226, 130, 52],
  [214, 200, 172],
  [160, 124, 90],
  [240, 230, 206],
  [40, 34, 32],
  [186, 160, 128],
];

// The same for a gramma's (gramma.js indices 1..8).
export const GRAMMA_GHOST_RGB = [
  null,
  [146, 84, 190],
  [96, 52, 140],
  [240, 200, 60],
  [204, 158, 40],
  [24, 20, 28],
  [236, 232, 224],
  [126, 74, 170],
  [232, 190, 70],
];

// The same for a slug's (berghia.js indices 1..8).
export const BERGHIA_GHOST_RGB = [
  null,
  [186, 182, 176],
  [238, 238, 232],
  [30, 26, 26],
  [190, 180, 168],
  [176, 152, 124],
  [158, 118, 82],
  [134, 86, 50],
  [150, 146, 140],
];

// Translucent ghost image of an animal sprite (`{ w, h, px, ax, ay }`) anchored at picture art
// pixel (`px`, `py`): in `tints` (by default the trochus's) when `valid`, grey when `!valid`.
export function animalGhostImage(sprite, px, py, valid = true, tints = ANIMAL_VALID_RGB) {
  if (!sprite || !(sprite.w > 0 && sprite.h > 0)) return null;
  const { w, h, ax, ay } = sprite;
  const alpha = Math.round(255 * GHOST_ALPHA);
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let i = 0; i < w * h; i++) {
    const p = sprite.px[i];
    if (p === 0) continue;
    const base = tints[p] || OTHER_RGB;
    const o = 4 * i;
    if (valid) {
      rgba[o] = base[0];
      rgba[o + 1] = base[1];
      rgba[o + 2] = base[2];
    } else {
      const g = Math.round((base[0] + base[1] + base[2]) / 3);
      rgba[o] = g;
      rgba[o + 1] = g;
      rgba[o + 2] = g;
    }
    rgba[o + 3] = alpha;
  }
  return { left: Math.round(px - ax), top: Math.round(py - ay), w, h, rgba };
}
