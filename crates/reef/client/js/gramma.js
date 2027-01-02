// The royal gramma, drawn as pixel art (pure: no DOM). It is drawn from its outline at its own
// length (33 art pixels of 1.5 mm at 5 cm, 53 at 8 cm), seen from the side: violet in front and
// yellow behind, the two mixed where they meet, a dark line through the eye and a black spot at the
// front of the back fin. Its belly turns to the rock: under a ledge it hangs upside down.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its place
// as the other animals' are (coralscene.js) and hazed by its depth. A display choice, to be judged by
// the owner in a browser.

const bands = (at) => Array.from({ length: 16 }, (_, k) => at(400 + (300 * (k + 0.5)) / 16));
const step = (nm, from, to, a, b) => a + (b - a) * Math.min(1, Math.max(0, (nm - from) / (to - from)));
const violet = (k) => bands((nm) => k * (nm < 520 ? step(nm, 440, 520, 0.8, 0.16) : step(nm, 580, 640, 0.16, 0.95)));
const yellow = (k) => bands((nm) => k * step(nm, 480, 540, 0, 1));

// The palette: index 0 is clear.
export const VIOLET = 1;
export const DEEP = 2;
export const YELLOW = 3;
export const GOLD = 4;
export const DARK = 5;
export const EYE = 6;
export const FIN_VIOLET = 7;
export const FIN_YELLOW = 8;
export const GRAMMA_REFLECTANCE = [
  null,
  violet(1), // the front of the body
  violet(0.6), // its back, darker
  yellow(1), // the rear
  yellow(0.7), // its back
  bands(() => 0.02), // the line through the eye, the pupil, the spot on the fin
  bands(() => 0.75), // the eye's ring
  violet(0.8), // the fins
  yellow(0.85),
];

const ART_PX_MM = 1.5;
// Where violet gives way to yellow, and how wide the mixed part is, shares of its length.
const MEET = 0.5;
const MIXED = 0.16;
const TAIL_FROM = 0.8;

// Half the depth of the body at `u` of its length, a share of its length.
function halfDepth(u) {
  const body = 0.15 * Math.sin(Math.PI * Math.min(1, u / 0.86) ** 0.62) ** 0.7;
  return Math.max(body || 0, u > 0.5 ? 0.045 : 0);
}

function draw(len, gape) {
  // its fins stand up as it threatens
  const fin = gape ? 1.5 : 1;
  const up = Math.round(0.15 * len) + Math.max(2, Math.round(0.07 * fin * len));
  const down = Math.round(0.15 * len) + Math.max(2, Math.round(0.09 * fin * len));
  const w = len, h = up + down + 1;
  const px = new Uint8Array(w * h);
  const put = (x, y, p) => {
    if (x >= 0 && x < w && y >= 0 && y < h) px[y * w + x] = p;
  };
  for (let x = 0; x < w; x++) {
    // the nose is at the right: it swims along +x
    const u = 1 - (x + 0.5) / w;
    // the mixed part is a pattern of pixels, the more yellow the further back
    const rear = (y) => u + 0.03 * Math.sin(y) > MEET + MIXED * (((x * 5 + y * 3) % 8) / 8 - 0.5);
    const body = halfDepth(u) * len;
    for (let y = 0; y < h; y++) {
      const v = y - up;
      const r = rear(y);
      if (u > TAIL_FROM) {
        // the tail fin, notched
        const t = (u - TAIL_FROM) / (1 - TAIL_FROM);
        if (Math.abs(v) <= (0.045 + 0.09 * t) * len && Math.abs(v) >= (t - 0.6) * 0.12 * len) put(x, y, FIN_YELLOW);
        continue;
      }
      if (Math.abs(v) <= body) {
        const back = v < -0.45 * body;
        put(x, y, r ? (back ? GOLD : YELLOW) : back ? DEEP : VIOLET);
      } else if (v < 0 && u > 0.24 && u < 0.78 && -v <= body + 0.07 * fin * len) {
        put(x, y, r ? FIN_YELLOW : FIN_VIOLET); // the back fin
      } else if (v > 0 && u > 0.56 && u < 0.77 && v <= body + 0.06 * fin * len) {
        put(x, y, FIN_YELLOW); // the fin behind the belly
      } else if (v > 0 && u > 0.32 && u < 0.5 && v <= body + 0.09 * fin * len * (1 - (u - 0.32) / 0.18)) {
        put(x, y, FIN_VIOLET); // the belly fins
      }
    }
  }
  const at = (u, v) => [Math.floor((1 - u) * w), up + Math.round(v * len)];
  const big = len >= 45 ? 2 : 1;
  const [ex, ey] = at(0.12, -0.035);
  for (let d = -3 * big; d <= 3 * big; d++) {
    const x = ex + d, y = ey - Math.round(d / -3);
    if (px[y * w + x] > 0) put(x, y, DARK);
  }
  for (let y = 0; y < big; y++) for (let x = 0; x < big; x++) put(ex + x, ey + y, DARK);
  put(ex - 1, ey, EYE);
  put(ex + big, ey, EYE);
  const [sx, sy] = at(0.28, 0);
  const top = up - Math.floor(halfDepth(0.28) * len) - 1;
  for (let y = 0; y < big; y++) for (let x = 0; x <= big; x++) if (sy > top) put(sx - x, top - y, DARK);
  if (gape) {
    // the mouth wide open: two jaws, dark between them
    const deep = Math.max(3, Math.round(0.11 * len));
    for (let d = 0; d < deep; d++) {
      const x = w - 1 - d, open = Math.round((deep - d) * 0.45);
      const jaw = open + big + (d > 0 ? 1 : 0);
      for (let v = -jaw; v <= jaw; v++) {
        put(x, up + v, Math.abs(v) > open ? VIOLET : d < deep / 2 ? 0 : DARK);
      }
    }
  }
  return { w, h, px, ax: w >> 1, ay: up };
}

function flipped(s, leftward, over) {
  const px = new Uint8Array(s.px.length);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) {
    px[(over ? s.h - 1 - y : y) * s.w + (leftward ? s.w - 1 - x : x)] = s.px[y * s.w + x];
  }
  return { ...s, px, ax: leftward ? s.w - 1 - s.ax : s.ax, ay: over ? s.h - 1 - s.ay : s.ay };
}

const made = new Map();

// The gramma's sprite: `lengthMm` from nose to tail, its heading in radians (0 along +x) and whether it
// hangs upside down (`over`) or gapes at a rival (`gape`). `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row, and the
// anchor, its middle.
export function grammaSprite({ lengthMm = 50, headingRad = 0, over = false, gape = false } = {}) {
  const mm = Number.isFinite(lengthMm) ? lengthMm : 50;
  const len = Math.min(80, Math.max(12, Math.round(mm / ART_PX_MM)));
  const left = Number.isFinite(headingRad) && Math.cos(headingRad) < -1e-9;
  const key = `${len}${left}${over}${gape}`;
  let s = made.get(key);
  if (!s) {
    s = flipped(draw(len, gape), left, over);
    made.set(key, s);
  }
  return s;
}
