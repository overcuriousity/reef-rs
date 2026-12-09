// The trochus snail drawn as pixel art (pure: no DOM). A trade trochus is about 2.5 cm across
// (cast design; the species file), 17 art pixels of 1.5 mm: a conical shell of cream with
// oblique red-brown streaks and darker sutures between its whorls, on a grey-olive foot.
// On rock and sand it is seen from the side; on the front glass it is seen through the pane,
// from below its foot: an oval foot with its head and tentacles at the front, the shell's
// rim showing round it.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the copepod's are (coralscene.js) and hazed by its depth. The look follows
// photographs of Trochus and Tectus in the trade; a display choice, to be judged by the owner
// in a browser (framework design, section 10).

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// The palette: index 0 is clear.
export const SHELL = 1;
export const STREAK = 2;
export const SUTURE = 3;
export const FOOT = 4;
export const HEAD = 5;
export const RIM = 6;
export const TROCHUS_REFLECTANCE = [
  null,
  ramp(0.5, 0.72), // the shell's cream
  ramp(0.07, 0.42), // its red-brown streaks
  ramp(0.04, 0.16), // the dark sutures and outline
  ramp(0.16, 0.28), // the foot, grey-olive
  ramp(0.07, 0.11), // the head and tentacles, dark
  ramp(0.55, 0.62), // the pale rim of the shell's base
];

const SIDE_W = 17;
const SIDE_H = 13;
const FOOT_N = 17;

// The side view facing right (+x).
function sideRight() {
  const w = SIDE_W, h = SIDE_H;
  const px = new Uint8Array(w * h);
  const base = h - 2; // the shell's lowest row; the foot is below it
  const mid = (w - 1) / 2;
  for (let y = 0; y <= base; y++) {
    const half = 0.5 + (mid * y) / base;
    for (let x = 0; x < w; x++) {
      const d = Math.abs(x - mid);
      if (d > half) continue;
      let c = SHELL;
      if ((x + 2 * y) % 6 < 2 || (x * 7 + y * 3) % 11 === 0) c = STREAK; // oblique streaks, mottled
      if (y === 4 || y === 7 || y === base) c = SUTURE; // the sutures between whorls, the base
      if (d > half - 1) c = SUTURE; // its outline
      px[y * w + x] = c;
    }
  }
  // the foot, longer towards the head, with the head and its tentacle at the front
  for (let x = 3; x < w; x++) px[(h - 1) * w + x] = FOOT;
  px[(h - 1) * w + (w - 1)] = HEAD;
  px[(h - 2) * w + (w - 1)] = HEAD;
  return { w, h, px, ax: Math.round(mid), ay: h - 1 };
}

function mirrored(s) {
  const px = new Uint8Array(s.w * s.h);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) px[y * s.w + x] = s.px[y * s.w + (s.w - 1 - x)];
  return { w: s.w, h: s.h, px, ax: s.w - 1 - s.ax, ay: s.ay };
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
      if (r > c + 0.4) continue;
      // along the heading (u, forward) and across it (v)
      const u = dx * cos + dy * sin, v = -dx * sin + dy * cos;
      let p = r > c - 1.4 ? RIM : SHELL;
      if (p === RIM && Math.round(Math.atan2(dy, dx) * 4) % 3 === 0) p = STREAK; // the streaks reach the rim
      const foot = (u / 6.5) ** 2 + (v / 4.2) ** 2 <= 1;
      if (foot) p = (Math.round(u) * 5 + Math.round(v) * 3) % 7 === 0 ? HEAD : FOOT; // the foot, mottled
      if (u > 4.5 && u <= 6.8 && Math.abs(v) < 1.6) p = HEAD; // the head
      if (u > 6 && u < 8 && Math.abs(Math.abs(v) - 2.2) < 0.6) p = HEAD; // its tentacles
      px[y * n + x] = p;
    }
  }
  return { w: n, h: n, px, ax: c, ay: c };
}

// The snail's sprite: `view` "side" (on rock and sand) or "foot" (on the glass), heading in
// radians (0 along +x, y down). `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row,
// and the anchor, the foot's middle, which is drawn at the snail's place.
export function trochusSprite(view, headingRad) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  if (view === "foot") {
    const step = ((Math.round((h / (2 * Math.PI)) * 16) % 16) + 16) % 16;
    return footView(step);
  }
  const right = sideRight();
  return Math.cos(h) < 0 ? mirrored(right) : right;
}
