// The nudibranch Berghia stephanieae and its egg spirals, drawn as pixel art (pure: no DOM), 1.5 mm an art
// pixel at the slug's own length: 8 at 12 mm, 13 at 20 mm, its white tentacles reaching further. Its body is
// pale and half clear with a white patch on the back; on it stand clusters of appendages (cerata), white at
// the tip and brown below. The brown is digested anemone and fades within two or three days without food, so a
// pale slug is a hungry one. The look follows the written description of the species on the Sea Slug Forum
// (seaslugforum.net/find/aeolstep); that of the egg spirals is a display choice.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its place as the
// other animals' are (coralscene.js) and hazed by its depth.

import { quarterTurned, standing } from "./turning.js";

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// The palette: index 0 is clear; the brown of the cerata in four steps from faded to just fed.
export const BODY = 1;
export const WHITE = 2;
export const EYE = 3;
export const BROWN = 4;
export const BROWN_STEPS = 4;
const SHADE = BROWN + BROWN_STEPS;
export const BERGHIA_REFLECTANCE = [
  null,
  ramp(0.42, 0.52), // the body, half clear
  ramp(0.85, 0.9), // the patch on the back, the tips, the tentacles, the eggs
  ramp(0.04, 0.06), // the eye
  ramp(0.44, 0.58), // the cerata, empty
  ramp(0.3, 0.5),
  ramp(0.17, 0.42),
  ramp(0.07, 0.34), // just fed
  ramp(0.3, 0.38), // the foot, in the body's shade
];

const ART_PX_MM = 1.5;

const blank = (w, h) => ({ w, h, px: new Uint8Array(w * h) });
const put = (s, x, y, p) => {
  if (x >= 0 && x < s.w && y >= 0 && y < s.h) s.px[y * s.w + x] = p;
};

// The columns of the back that carry cerata, from the tail: in clusters of two with a gap between.
const tufted = (x, len) => x >= 1 && x < len - 2 && (len < 7 || (len - 3 - x) % 3 !== 2);

// From the side, facing right, `len` art pixels long.
function side(len, brown) {
  const reach = len >= 7 ? 2 : 1, tall = len >= 11 ? 3 : len >= 5 ? 2 : 1;
  const s = blank(len + reach, tall + 2);
  const foot = s.h - 1, back = s.h - 2;
  // the foot and the body, the tail a point
  for (let x = 0; x < len; x++) put(s, x, foot, x === len - 1 ? BODY : SHADE);
  for (let x = 1; x < len; x++) put(s, x, back, BODY);
  for (let x = 1; x < len; x++) {
    if (!tufted(x, len)) continue;
    // the last clusters lower than those in front
    const up = Math.max(1, x < len * 0.3 ? tall - 1 : tall);
    for (let k = 0; k < up; k++) put(s, x, back - k, brown);
    put(s, x, back - up, WHITE);
  }
  if (len >= 7) put(s, len - 1, back, EYE);
  // a rhinophore up, the oral tentacles forward
  if (len >= 5) put(s, len - 1, back - 1, WHITE);
  for (let k = 0; k < reach; k++) put(s, len + k, k === 0 ? back : back - 1, WHITE);
  return { ...s, ax: len >> 1, ay: foot };
}

// From above, facing right.
function above(len, brown) {
  const reach = len >= 7 ? 2 : 1;
  const s = blank(len + reach, len >= 11 ? 7 : 5);
  const mid = s.h >> 1;
  for (let x = 0; x < len; x++) put(s, x, mid, x > len * 0.45 && x < len - 2 ? WHITE : BODY);
  for (const way of [-1, 1]) {
    for (let x = 1; x < len; x++) {
      if (!tufted(x, len)) continue;
      const out = x < len * 0.3 ? mid - 1 : mid;
      for (let k = 1; k < out; k++) put(s, x, mid + way * k, brown);
      put(s, x, mid + way * Math.max(1, out), WHITE);
    }
    put(s, len - 1, mid + way, WHITE);
    for (let k = 0; k < reach; k++) put(s, len + k, mid + way * (k + 1), WHITE);
  }
  return { ...s, ax: len >> 1, ay: mid };
}

const made = new Map();
const kept = (key, make) => {
  let s = made.get(key);
  if (!s) made.set(key, (s = make()));
  return s;
};

// The slug's sprite: `lengthMm`, how brown its cerata still are (`brown`, 0 to 1), its heading in radians, the
// way `foot` to what it stands on (turning.js standing) and the `view`, "side" or, on the rock's face, "above".
export function berghiaSprite({ lengthMm = 12, brown = 1, headingRad = 0, foot = [0, 1], view = "side" } = {}) {
  const len = Math.min(20, Math.max(2, Math.round((Number.isFinite(lengthMm) ? lengthMm : 12) / ART_PX_MM)));
  const share = Number.isFinite(brown) ? Math.min(1, Math.max(0, brown)) : 1;
  const tint = BROWN + Math.min(BROWN_STEPS - 1, Math.floor(share * BROWN_STEPS));
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  if (view === "above") {
    const k = ((Math.round(h / (Math.PI / 2)) % 4) + 4) % 4;
    return kept(`a${len},${tint},${k}`, () => quarterTurned(above(len, tint), k));
  }
  const key = `s${len},${tint},${foot},${Math.cos(h) < -1e-9},${Math.sin(h) < -1e-9}`;
  return kept(key, () => standing(side(len, tint), h, foot));
}

// The egg spirals, a white thread wound round on the rock, at three widths: from above (on the rock's face)
// and slantwise.
const O = 0, T = WHITE, S = SHADE;
const SPIRALS = {
  above: [
    [[T, T], [T, S]],
    [[T, T, T], [T, S, T], [T, T, S]],
    [[O, T, T, T, O], [T, S, S, S, T], [T, S, T, S, T], [T, S, T, T, S], [O, T, S, O, O]],
  ],
  side: [[[T, T]], [[T, S, T], [O, T, O]], [[O, T, T, T, O], [T, S, T, S, T], [O, T, T, T, O]]],
};

// The sprite of an egg spiral `acrossMm` wide: seen from above on the rock's face, else slantwise.
export function spiralSprite({ acrossMm = 8, foot = [0, 1], view = "side" } = {}) {
  const size = acrossMm >= 6 ? 2 : acrossMm >= 3.5 ? 1 : 0;
  return kept(`e${size},${foot},${view}`, () => {
    const rows = SPIRALS[view][size];
    const h = rows.length, w = rows[0].length;
    const s = { w, h, px: Uint8Array.from(rows.flat()), ax: w >> 1, ay: view === "above" ? h >> 1 : h - 1 };
    return view === "above" ? s : standing(s, 0, foot);
  });
}
