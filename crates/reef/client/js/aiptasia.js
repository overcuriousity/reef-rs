// The glass anemone, Exaiptasia diaphana, drawn as pixel art (pure: no DOM). An adult open
// polyp is about 2.5 cm tall (design, Goals): 17 art pixels of 1.5 mm, as the trochus and the
// worm are drawn. The shapes follow the mockups the owner accepted
// (https://claude.ai/artifact/GY9DnD9V2uHPgU7j7Lh5WE): seen from the side on rock, a pale
// brown column, rounded by its shading and finely lined along its length, a dark oral disc with
// the pale mouth in its middle and many long, thin tentacles with pale tips arching out from it,
// those behind the disc darker; closed, the column shrunk onto its foot, a few tips showing;
// reopening, the tentacles half out; creeping, the foot drawn out to one side; stinging, one
// tentacle reaching out; bleached, the same shape in pale, see-through colours. One look per
// stage: a foot piece (a speck of foot on the rock), a young polyp with a few tentacles, the
// adult. A polyp on a slope is drawn leaning, not a turned picture of an upright one, so that its
// tentacles stay whole at every angle.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the other animals' are (coralscene.js) and hazed by its depth. They are the
// mockups' colours under white light, and go toward the mockups' bleached colours as the
// symbionts fall (`sym`, the symbionts against the species' full density). A display choice,
// to be judged by the owner in a browser (framework design, section 10).

import { quarterTurned } from "./turning.js";

// The palette: index 0 is clear.
export const TIP = 1;
export const TENTACLE = 2;
export const DISC = 3;
export const MOUTH = 4;
export const COLUMN = 5;
export const STRIPE = 6;
export const FOOT = 7;
export const COLUMN_LIT = 8;
export const COLUMN_SHADE = 9;
export const TENTACLE_BACK = 10;
export const DISC_LIT = 11;

// The mockups' colours, with symbionts and bleached, per palette index.
const COLOURS = [
  null,
  ["#efe8d8", "#fbfaf6"], // the tentacles' pale tips
  ["#b89a6a", "#e3ddd0"], // the tentacles
  ["#7a5a3a", "#cfc6b5"], // the oral disc
  ["#e8d6b0", "#f3efe6"], // the mouth
  ["#a58456", "#ddd4c2"], // the column
  ["#8a6a42", "#c9bfae"], // the column's stripe
  ["#94744a", "#d6ccb8"], // the foot
  ["#c4a676", "#ece5d6"], // the column's lit side
  ["#7c5e3a", "#bcb19e"], // its shaded side
  ["#8d7049", "#c8c0b0"], // the tentacles behind the disc
  ["#96744c", "#dcd4c5"], // the disc's near rim
];

// How many steps of paleness the sprites are made in (sprites are cached by them).
const PALE_STEPS = 32;

// Where the crown is drawn shut, and half open: the crown's mean extension below these. A
// display choice.
export const CLOSED_BELOW = 0.25;
export const OPEN_FROM = 0.6;

// The 16 band centres of the light picture, nm (as the server's bands: 400 to 700 nm).
const BAND_NM = Array.from({ length: 16 }, (_, k) => 400 + (300 * (k + 0.5)) / 16);

// A reflectance in the 16 bands that looks like the sRGB colour `hex` under white light: its
// linear blue at 450 nm, green at 540 nm and red at 610 nm, straight between them and level
// beyond.
function reflectanceOf(hex) {
  const lin = [1, 3, 5].map((i) => {
    const e = parseInt(hex.slice(i, i + 2), 16) / 255;
    return e <= 0.04045 ? e / 12.92 : ((e + 0.055) / 1.055) ** 2.4;
  });
  const [r, g, b] = lin;
  return BAND_NM.map((nm) => {
    if (nm <= 450) return b;
    if (nm <= 540) return b + ((g - b) * (nm - 450)) / 90;
    if (nm <= 610) return g + ((r - g) * (nm - 540)) / 70;
    return r;
  });
}

const WITH = COLOURS.map((c) => (c ? reflectanceOf(c[0]) : null));
const BLEACHED = COLOURS.map((c) => (c ? reflectanceOf(c[1]) : null));

// The palette at paleness `pale` (0 full of symbionts, 1 without).
export function aiptasiaReflectance(pale) {
  const t = Math.min(1, Math.max(0, pale));
  return WITH.map((r, k) => (r ? r.map((v, b) => v + (BLEACHED[k][b] - v) * t) : null));
}

// The looks: the column's height from the foot to the disc, its half width at the foot, the waist
// and the disc, the disc's half width and half depth as seen from a little above, and the
// tentacles, `[start, way, length, curl, behind]` each: where it leaves the disc (-1 its left end, 1
// its right), its way (radians from up, positive to the right), its length, how much further it
// turns by its tip, and whether it stands behind the disc. All in art pixels.
const ADULT_OPEN = {
  height: 9, foot: 4.8, waist: 2.3, top: 3.4, disc: [4.4, 1.5],
  tentacles: [
    [-0.75, -0.6, 7, -0.05, 1], [-0.42, -0.3, 6.8, 0.1, 1], [0, 0.03, 6.6, -0.05, 1], [0.42, 0.34, 6.6, 0.1, 1], [0.75, 0.63, 7, 0.05, 1],
    [-0.95, -1.02, 5, -0.2, 0], [-1, -1.7, 4, -0.5, 0], [-0.55, -0.55, 4.2, 0.3, 0],
    [0.95, 1.05, 5, 0.2, 0], [1, 1.73, 4, 0.5, 0], [0.55, 0.52, 4.2, -0.3, 0],
  ],
};
const ADULT_HALF = {
  height: 5, foot: 4.5, waist: 2.6, top: 3, disc: [3.4, 1.2],
  tentacles: [
    [-0.6, -0.4, 4, 0.3, 1], [0, 0, 4, 0, 1], [0.6, 0.4, 4, -0.3, 1],
    [-1, -0.9, 3.6, 0.5, 0], [-0.4, -0.2, 3, 0.2, 0], [0.4, 0.2, 3, -0.2, 0], [1, 0.9, 3.6, -0.5, 0],
  ],
};
// shut: a mound without a disc, the tips of its tentacles showing in the hole at its top
const ADULT_SHUT = { height: 4.4, foot: 4.6, waist: 4, top: 1.6, disc: null, tentacles: [] };
const YOUNG_OPEN = {
  height: 3, foot: 2.4, waist: 1.3, top: 1.6, disc: [2, 0.9],
  tentacles: [[0, 0, 3, 0, 1], [-0.6, -0.55, 3.2, -0.1, 1], [0.6, 0.55, 3.2, 0.1, 1], [-1, -1.2, 2.6, -0.3, 0], [1, 1.2, 2.6, 0.3, 0]],
};
const YOUNG_HALF = {
  height: 2.4, foot: 2.4, waist: 1.4, top: 1.5, disc: [1.6, 0.7],
  tentacles: [[0, 0, 2, 0, 1], [-1, -0.5, 1.8, 0.2, 0], [1, 0.5, 1.8, -0.2, 0]],
};
const YOUNG_SHUT = { height: 2.4, foot: 2.4, waist: 1.7, top: 1, disc: null, tentacles: [] };

// How far a creeping foot is drawn out, and how far a stinging tentacle reaches from the disc,
// art pixels. Display choices after the mockups.
const CREEP_PX = 3;
const STING_PX = 9;
// The room a polyp is drawn in to every side of its foot, art pixels.
const ROOM_PX = 24;

// A foot piece: a speck of foot flat on the rock.
const PIECE = { w: 2, h: 1, px: Uint8Array.of(FOOT, FOOT), ax: 1, ay: 0 };

// The column's half width at height `v`: flared at the foot, a waist, wider under the disc.
function widthAt(look, v) {
  const u = Math.min(1, Math.max(0, v / look.height));
  const flare = Math.max(0, 1 - v / Math.min(3.2, look.height));
  if (!look.disc) return look.top + (look.foot - look.top) * Math.sqrt(1 - u * u);
  return look.waist + (look.foot - look.waist) * flare ** 1.6 + (look.top - look.waist) * u ** 3;
}

// The polyp of `look` leaning `angle` radians clockwise from up (at most an eighth of a turn).
function drawn(look, angle, creep, sting) {
  const n = 2 * ROOM_PX + 1;
  const px = new Uint8Array(n * n);
  const cos = Math.cos(angle), sin = Math.sin(angle);
  const set = (x, y, p) => {
    const X = ROOM_PX + x, Y = ROOM_PX + y;
    if (X >= 0 && X < n && Y >= 0 && Y < n) px[Y * n + X] = p;
  };
  // a place `u` to the right and `v` up along the polyp, on the screen from its foot (y down)
  const onScreen = (u, v) => [u * cos + v * sin, u * sin - v * cos];
  const rimY = look.disc ? look.disc[1] : 0;
  // a tentacle: a thin arc, one pixel after the other, no corner filled twice
  const tentacle = ([start, way, length, curl, behind], tone) => {
    const u0 = start * (look.disc[0] - 0.4);
    const v0 = look.height + (behind ? 0.5 : -0.2) * rimY;
    let u = u0, v = v0;
    const path = [];
    const steps = Math.ceil(length * 4);
    for (let i = 0; i <= steps; i++) {
      const [sx, sy] = onScreen(u, v);
      const x = Math.round(sx), y = Math.round(sy);
      const last = path[path.length - 1];
      if (!last || last[0] !== x || last[1] !== y) path.push([x, y]);
      const a = way + curl * (i / steps);
      u += Math.sin(a) * (length / steps);
      v += Math.cos(a) * (length / steps);
    }
    const thin = path.filter((p, i) => {
      const b = path[i - 1], c = path[i + 1];
      if (!b || !c || Math.abs(b[0] - c[0]) !== 1 || Math.abs(b[1] - c[1]) !== 1) return true;
      path[i] = b; // left out: the next corner is judged against what is kept
      return false;
    });
    thin.forEach(([x, y], i) => set(x, y, i === thin.length - 1 ? TIP : tone));
  };
  for (const t of look.tentacles) if (t[4]) tentacle(t, TENTACLE_BACK);
  // the column and the disc, pixel by pixel
  for (let y = -ROOM_PX; y <= ROOM_PX; y++) {
    for (let x = -ROOM_PX; x <= ROOM_PX; x++) {
      const u = x * cos + y * sin, v = x * sin - y * cos;
      if (v > -0.5 && v < 0.5) {
        const reach = widthAt(look, 0);
        if (u >= -reach && u <= reach + (creep ? CREEP_PX : 0)) set(x, y, FOOT);
        continue;
      }
      if (look.disc) {
        const [a, b] = look.disc;
        const du = u / (a + 0.3), dv = (v - look.height) / (b + 0.1);
        if (du * du + dv * dv <= 1) {
          set(x, y, dv < -0.35 ? DISC_LIT : DISC);
          continue;
        }
      }
      if (v < 0 || v > look.height + (look.disc ? 0 : 0.2)) continue;
      const half = widthAt(look, v);
      // a creeping polyp leans after its foot
      const across = (u - (creep ? Math.max(0, 1.5 - v * 0.5) : 0)) / half;
      if (Math.abs(across) > 1) continue;
      // lit from the upper left of the screen
      const side = across * cos;
      let p = side < -0.35 ? COLUMN_LIT : side > 0.45 ? COLUMN_SHADE : COLUMN;
      if (p === COLUMN && Math.abs(u) < 0.5 && v < look.height - 1.5 && look.height > 3) p = STRIPE;
      set(x, y, p);
    }
  }
  if (look.disc) {
    const [mx, my] = onScreen(0, look.height);
    set(Math.round(mx), Math.round(my), MOUTH);
    for (const t of look.tentacles) if (!t[4]) tentacle(t, TENTACLE);
    // the stinging tentacle reaches past the others to what it touches
    if (sting) tentacle([1, 1.45, STING_PX, -0.1, 0], TENTACLE);
  } else {
    const [tx, ty] = onScreen(0, look.height - 0.4);
    set(Math.round(tx), Math.round(ty), TIP);
  }
  // the anchor is always the foot
  if (px[ROOM_PX * n + ROOM_PX] === 0) set(0, 0, FOOT);
  return { w: n, h: n, px, ax: ROOM_PX, ay: ROOM_PX };
}

// `s` cut to the rows and columns that hold a pixel (the anchor's kept within).
function trimmed(s) {
  let top = s.ay, bottom = s.ay, left = s.ax, right = s.ax;
  for (let y = 0; y < s.h; y++) {
    for (let x = 0; x < s.w; x++) {
      if (s.px[y * s.w + x] === 0) continue;
      top = Math.min(top, y); bottom = Math.max(bottom, y);
      left = Math.min(left, x); right = Math.max(right, x);
    }
  }
  const w = right - left + 1, h = bottom - top + 1;
  if (w === s.w && h === s.h) return s;
  const px = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) px.set(s.px.subarray((y + top) * s.w + left, (y + top) * s.w + left + w), y * w);
  return { ...s, w, h, px, ax: s.ax - left, ay: s.ay - top };
}

const cache = new Map();

// The polyp's sprite: `view` "side" (on rock, seen from the side; the only view: a polyp
// stands on rock, never on the glass); `stage` 0 a foot piece, 1 young, 2 adult; `ext` its
// crown's mean extension (0 to 1); `sym` its symbionts against the full density (0 to 1;
// lower is paler); `normal` the rock's outward normal at its foot, radians (0 up, positive to
// the right), which its column stands along; `creeping` and `stinging` as the polyps picture
// says. `{ w, h, px, ax, ay, refl }`: palette indices (0 clear) row by row, the anchor (the
// foot's middle, drawn at the foot's place) and the palette's reflectances.
export function aiptasiaSprite(view, { stage = 2, ext = 1, sym = 1, normal = 0, creeping: creep = false, stinging: sting = false } = {}) {
  const e = Number.isFinite(ext) ? ext : 1;
  const look = e < CLOSED_BELOW ? 0 : e < OPEN_FROM ? 1 : 2;
  const n = Number.isFinite(normal) ? normal : 0;
  const step = ((Math.round((n / (2 * Math.PI)) * 16) % 16) + 16) % 16;
  const pale = Math.round((1 - Math.min(1, Math.max(0, Number.isFinite(sym) ? sym : 1))) * PALE_STEPS);
  const st = stage >= 2 ? 2 : stage === 1 ? 1 : 0;
  const key = `${view}:${st}:${look}:${step}:${pale}:${creep ? 1 : 0}:${sting ? 1 : 0}`;
  let s = cache.get(key);
  if (s) return s;
  let shape = PIECE;
  const quarters = Math.round(step / 4);
  if (st > 0) {
    const kind = (st === 1 ? [YOUNG_SHUT, YOUNG_HALF, YOUNG_OPEN] : [ADULT_SHUT, ADULT_HALF, ADULT_OPEN])[look];
    // the nearest quarter turn, and the rest (up to an eighth of a turn) drawn leaning
    shape = drawn(kind, ((step - 4 * quarters) * Math.PI) / 8, creep, sting && look > 0);
  }
  shape = trimmed(quarterTurned(shape, quarters));
  s = { ...shape, refl: aiptasiaReflectance(pale / PALE_STEPS) };
  if (cache.size > 4096) cache.clear();
  cache.set(key, s);
  return s;
}
