// The trochus snail drawn as pixel art (pure: no DOM). A trade trochus is about 2.5 cm across
// (cast design; the species file), 17 art pixels of 1.5 mm: a conical shell of cream with
// oblique red-brown streaks and darker sutures between its whorls, on a grey-olive foot.
// On rock, sand and the side panes it is seen from the side, its foot turned toward what it
// stands on (a wall, an overhang); on the front glass it is seen through the pane, from below
// its foot: an oval foot with its head and tentacles at the front, the shell's rim showing
// round it; on the rock's front face it is seen from its shell's side, the whorls from above
// and the head at the front.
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

// `s` turned `k` quarter turns clockwise on the screen (y down): one turn brings its bottom
// row to its left edge.
function turned(s, k) {
  let out = s;
  for (let t = 0; t < ((k % 4) + 4) % 4; t++) {
    const { w, h } = out;
    const px = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[x * h + (h - 1 - y)] = out.px[y * w + x];
    out = { w: h, h: w, px, ax: h - 1 - out.ay, ay: out.ax };
  }
  return out;
}

// The view from the shell's side (on the rock's front face, seen from the front): the cone
// from above, its whorls a spiral of sutures, streaked, the head showing at the front; turned
// to `step` sixteenths of a turn.
function shellView(step) {
  const n = FOOT_N;
  const px = new Uint8Array(n * n);
  const c = (n - 1) / 2;
  const a = (step * 2 * Math.PI) / 16;
  const cos = Math.cos(a), sin = Math.sin(a);
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const dx = x - c, dy = y - c;
      const r = Math.hypot(dx, dy);
      const u = dx * cos + dy * sin, v = -dx * sin + dy * cos;
      // the head and its tentacles, out beyond the shell's front
      if (u > c - 1.5 && u <= c + 0.4 && Math.abs(v) < 1.6) {
        px[y * n + x] = HEAD;
        continue;
      }
      if (r > c - 1.2) continue;
      // the whorls: a spiral out from the apex, turned with the snail
      const turn = (Math.atan2(v, u) / (2 * Math.PI) + r / 2.6) % 1;
      let p = SHELL;
      if (Math.round(Math.atan2(v, u) * 5 + r) % 4 === 0) p = STREAK; // oblique streaks
      if ((turn + 1) % 1 < 0.16) p = SUTURE; // the sutures between whorls
      if (r > c - 2.2 || r < 0.8) p = SUTURE; // the outline and the apex
      px[y * n + x] = p;
    }
  }
  return { w: n, h: n, px, ax: c, ay: c };
}

// The quarter turns that bring the side view's foot (its bottom) toward `foot`.
const TURNS = { "0,1": 0, "-1,0": 1, "0,-1": 2, "1,0": 3 };
// Where the side view's forward (+x) points on the screen after each number of turns.
const FORWARD = [[1, 0], [0, 1], [-1, 0], [0, -1]];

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
  const k = TURNS[`${foot[0]},${foot[1]}`] ?? 0;
  const [fx, fy] = FORWARD[k];
  const right = sideRight();
  const facing = Math.cos(h) * fx + Math.sin(h) * fy < 0 ? mirrored(right) : right;
  return turned(facing, k);
}
