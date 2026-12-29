// The trochus snail drawn as pixel art (pure: no DOM). A trade trochus is about 2.5 cm across
// (cast design; the species file), 17 art pixels of 1.5 mm: a straight-sided conical shell of cream
// with oblique red-brown flames running down its whorls, a fine dark suture between them, on a
// grey-olive foot with the head and its tentacles reaching out in front.
// On rock, sand and the side panes it is seen from the side, its foot turned toward what it
// stands on (a wall, an overhang); on the front glass it is seen through the pane, from below
// its foot: an oval foot with its head and tentacles at the front, the shell's pearly base
// showing round it; on the rock's front face it is seen from its shell's side, the whorls from
// above and the head at the front. The shell is rounded by shading: lit on its upper left when
// seen from above, on its middle from the side.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the copepod's are (coralscene.js) and hazed by its depth. The look follows
// photographs of Trochus and Tectus in the trade; a display choice, to be judged by the owner
// in a browser (framework design, section 10).

import { standing } from "./turning.js";

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// Reflectance of a red-brown: from half of `a` at 400 nm to `a` at 560 nm, rising to `b` at 630 nm
// and beyond.
const redBrown = (a, b) => Array.from({ length: 16 }, (_, k) => {
  const nm = 400 + 18.75 * (k + 0.5);
  return nm < 560 ? a * (0.5 + (nm - 400) / 320) : a + (b - a) * Math.min(1, (nm - 560) / 70);
});

// The palette: index 0 is clear.
export const SHELL = 1;
export const STREAK = 2;
export const SUTURE = 3;
export const FOOT = 4;
export const HEAD = 5;
export const RIM = 6;
export const SHELL_SHADE = 7;
export const STREAK_SHADE = 8;
export const SOLE = 9;
export const SHELL_LIT = 10;
export const TROCHUS_REFLECTANCE = [
  null,
  ramp(0.42, 0.62), // the shell's cream
  redBrown(0.13, 0.4), // its red-brown flames
  ramp(0.05, 0.17), // the dark sutures and outline
  ramp(0.13, 0.24), // the foot, grey-olive
  ramp(0.06, 0.1), // the head and tentacles, dark
  ramp(0.6, 0.68), // the pearly base of the shell
  ramp(0.24, 0.4), // the cream in shade
  redBrown(0.07, 0.22), // the flames in shade
  ramp(0.26, 0.38), // the sole's paler middle
  ramp(0.62, 0.8), // the cream where the light falls
];

const SHELL_W = 17;
const FOOT_N = 17;
// Flames round the shell at its base, and how far each whorl's are turned against the whorl above,
// a share of the way from one flame to the next.
const FLAMES = 9;
const OBLIQUE = 0.35;

// The shell's colour where it is lit by `light` (0 to 1): in a flame or the cream between.
function shellAt(flame, light) {
  if (flame) return light < 0.45 ? STREAK_SHADE : STREAK;
  return light < 0.45 ? SHELL_SHADE : light > 0.86 ? SHELL_LIT : SHELL;
}

// Whether the shell is in a flame at `turns` round it (0 to 1) and `down` whorls from its top.
function inFlame(turns, down) {
  const f = turns * FLAMES + down * OBLIQUE;
  return f - Math.floor(f) < 0.4;
}

// The side view facing right (+x): the shell 17 wide, the head two further.
function sideRight() {
  const w = SHELL_W + 2, h = 16;
  const px = new Uint8Array(w * h);
  const mid = (SHELL_W - 1) / 2;
  const base = h - 3; // the shell's lowest row; the foot is below it
  const sutures = [2, 5, 9]; // the whorls grow toward the base
  for (let y = 0; y <= base; y++) {
    const half = Math.min(mid, 0.6 + (mid * y) / (base - 1.5));
    const whorl = sutures.filter((s) => y > s).length;
    for (let x = 0; x < SHELL_W; x++) {
      const d = x - mid;
      if (Math.abs(d) > half) continue;
      const across = Math.max(-1, Math.min(1, d / (half + 0.5)));
      const light = Math.sqrt(1 - across * across);
      // a whorl is lit on its shoulder and shaded where it tucks in under itself
      const under = sutures.includes(y + 1) || y === base;
      let c = shellAt(inFlame(0.5 + Math.asin(across) / (2 * Math.PI), whorl + y / 6), light - (under ? 0.35 : 0));
      if (sutures.includes(y) && light > 0.3) c = STREAK_SHADE;
      if (Math.abs(d) > half - 1 && y > 1) c = SUTURE;
      if (y === base && c !== SUTURE && Math.abs(d) > mid - 2) c = SUTURE;
      px[y * w + x] = c;
    }
  }
  // the foot under the shell, its sole on the ground, then the head with its snout and tentacle
  for (let x = 4; x <= 15; x++) px[(h - 2) * w + x] = x < 6 || x > 13 ? FOOT : SUTURE;
  for (let x = 2; x <= 16; x++) px[(h - 1) * w + x] = FOOT;
  for (const [x, y] of [[15, h - 2], [16, h - 2], [17, h - 2], [17, h - 1], [17, h - 3], [18, h - 4]]) px[y * w + x] = HEAD;
  return { w, h, px, ax: mid, ay: h - 1 };
}

// The view from under the foot through the pane, turned to `step` sixteenths of a turn.
function footView(step) {
  const n = FOOT_N;
  const px = new Uint8Array(n * n);
  const c = (n - 1) / 2;
  const a = (step * 2 * Math.PI) / 16;
  const cos = Math.cos(a), sin = Math.sin(a);
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const dx = x - c, dy = y - c;
      const r = Math.hypot(dx, dy);
      if (r > c + 0.3) continue;
      // along the heading (u, forward) and across it (v)
      const u = dx * cos + dy * sin, v = -dx * sin + dy * cos;
      // the base: pearly, a groove round it, the flames of the side reaching over its rim
      let p = r > 5.6 && r < 6.4 ? SHELL_SHADE : RIM;
      if (r > c - 0.8) p = inFlame(Math.atan2(v, u) / (2 * Math.PI) + 0.5, 0) ? STREAK : SHELL_SHADE;
      // the foot: a dark edge, a paler sole, a line along its middle
      const foot = ((u + 0.6) / 6) ** 2 + (v / 3.9) ** 2;
      if (foot <= 1) p = foot > 0.62 ? FOOT : Math.abs(v) < 0.5 && Math.abs(u + 0.6) < 3 ? FOOT : SOLE;
      if ((u - 5.6) ** 2 + (v / 1.2) ** 2 < 2.4) p = HEAD; // the head
      if (u > 5.4 && u < 8.4 && Math.abs(Math.abs(v) - 0.42 * (u - 1.2)) < 0.55) p = HEAD; // its tentacles, spread
      px[y * n + x] = p;
    }
  }
  return { w: n, h: n, px, ax: c, ay: c };
}

// The view from the shell's side (on the rock's front face, seen from the front): the cone
// from above, its whorls rings round the apex, flamed, lit from the upper left whichever way the
// snail faces, the head and its tentacles showing at the front; turned to `step` sixteenths of a turn.
function shellView(step) {
  const n = FOOT_N + 2;
  const px = new Uint8Array(n * n);
  const c = (n - 1) / 2;
  const a = (step * 2 * Math.PI) / 16;
  const cos = Math.cos(a), sin = Math.sin(a);
  const edge = 7.6;
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const dx = x - c, dy = y - c;
      const r = Math.hypot(dx, dy);
      const u = dx * cos + dy * sin, v = -dx * sin + dy * cos;
      if (r > edge) {
        // the head's snout and two tentacles, out beyond the shell's front
        if (u > 0 && ((u < 8.9 && Math.abs(v) < 1.1) || (u < 9.6 && Math.abs(Math.abs(v) - 2.2) < 0.55))) px[y * n + x] = HEAD;
        continue;
      }
      const turns = Math.atan2(v, u) / (2 * Math.PI) + 0.5;
      // how far the cone's side here faces the light
      const light = r < 1 ? 1 : 0.62 - (0.38 * (dx * 0.6 + dy * 0.8)) / r;
      // three whorls show, parted by dark sutures; the flames read on the widest only, the two
      // above it are worn plain
      let p = shellAt(r > 5.2 && inFlame(turns, 0), light);
      if ((r >= 2 && r < 2.5) || (r >= 4.4 && r < 5.3)) p = light < 0.62 ? STREAK_SHADE : STREAK; // the sutures
      if (r > edge - 0.9 && light < 0.6) p = SUTURE; // the shaded edge
      if (r < 1) p = SHELL_LIT; // the apex
      px[y * n + x] = p;
    }
  }
  return { w: n, h: n, px, ax: c, ay: c };
}

// The snail's sprite: `view` "side" (on rock, sand and the side panes), "foot" (on the front
// glass, seen through it) or "shell" (on the rock's front face, seen from its shell's side);
// heading in radians (0 along +x, y down); `foot` the way to what it stands on in the side
// view (`[0, 1]` below, `[-1, 0]` a wall to its left, `[1, 0]` to its right, `[0, -1]` an
// overhang above): the side view is turned to put its foot there and faces the way it crawls
// along it. `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row, and the anchor, the
// foot's middle, which is drawn at the snail's place.
export function trochusSprite(view, headingRad, foot = [0, 1]) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  const step = ((Math.round((h / (2 * Math.PI)) * 16) % 16) + 16) % 16;
  if (view === "foot") return footView(step);
  if (view === "shell") return shellView(step);
  return standing(sideRight(), h, foot);
}
