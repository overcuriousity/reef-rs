// The amphipod, Elasmopus pectenicrus, drawn as pixel art (pure: no DOM). An adult is about
// 8 mm long (animals/elasmopus/sheet.toml): at the art scale of the other animals, 1.5 mm an
// art pixel (capitella.js, trochus.js), a body of six art pixels with its antennae reaching two
// further, three high. Seen from the side, as amphipods are seen in a tank: an arched,
// side-flattened body of pale, half-clear tan, its back lit and the darker gut showing through, a
// red-brown eye at the front, two pairs of antennae, thin legs beneath and the tail curled down. It is
// drawn with its legs to what it stands on and mirrored to face the way it moves.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the copepod's are (coralscene.js) and hazed by its depth. The look follows
// photographs of Elasmopus and Parhyale; a display choice, to be judged by the owner in a
// browser (framework design, section 10).

import { standing } from "./turning.js";

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// The palette: index 0 is clear.
export const BODY = 1;
export const GUT = 2;
export const EYE = 3;
export const ANTENNA = 4;
export const BACK = 5;
export const LEG = 6;
export const ELASMOPUS_REFLECTANCE = [
  null,
  ramp(0.3, 0.5), // the body, a pale tan, half clear: lighter than the rock behind it
  ramp(0.12, 0.24), // the gut showing through, darker
  ramp(0.04, 0.3), // the eye, red-brown
  ramp(0.25, 0.4), // the antennae, fine and pale
  ramp(0.44, 0.64), // the arched back, where the light falls
  ramp(0.16, 0.27), // the legs, thin: mostly what lies behind them shows
];

// Facing right (+x), row by row: the back arched, the antennae forward and up, the tail
// curled down behind.
const B = BODY, G = GUT, E = EYE, A = ANTENNA, K = BACK, L = LEG;
const RIGHT_ROWS = [
  [0, 0, K, K, K, 0, 0, A],
  [0, B, G, G, B, E, A, 0],
  [B, 0, L, 0, L, L, 0, 0],
];
const W = RIGHT_ROWS[0].length, H = RIGHT_ROWS.length;
// The anchor, drawn at the amphipod's place: the middle of its body.
const AX = 3, AY = 1;

const RIGHT = { w: W, h: H, px: Uint8Array.from(RIGHT_ROWS.flat()), ax: AX, ay: AY };

const made = new Map();

// The amphipod's sprite for a heading in radians (0 along +x, y down) and the way `foot` to what it
// stands on (turning.js standing): facing right when the heading leads right or straight up or
// down, else left; on a wall or under a ledge turned to hold on to it. `{ w, h, px, ax, ay }`,
// palette indices (0 clear) row by row and the anchor.
export function elasmopusSprite(headingRad, foot = [0, 1]) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  const key = `${foot}${Math.cos(h) < -1e-9}${Math.sin(h) < -1e-9}`;
  let s = made.get(key);
  if (!s) {
    s = standing(RIGHT, h, foot);
    made.set(key, s);
  }
  return s;
}
