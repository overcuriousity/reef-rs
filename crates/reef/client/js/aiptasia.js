// The glass anemone, Exaiptasia diaphana, drawn as pixel art (pure: no DOM). An adult open
// polyp is about 2.5 cm tall (design, Goals): 17 art pixels of 1.5 mm, as the trochus and the
// worm are drawn. The shapes follow the mockups the owner accepted
// (https://claude.ai/artifact/GY9DnD9V2uHPgU7j7Lh5WE): seen from the side on rock, a pale
// brown column with a darker stripe, a dark oral disc with the pale mouth in its middle and
// long, thin tentacles with pale tips spreading from it; closed, the column shrunk onto its
// foot; reopening, the tentacles half out; creeping, the foot drawn out to one side; stinging,
// one tentacle reaching out; bleached, the same shape in pale, see-through colours. One look
// per stage: a foot piece (a speck of foot on the rock), a young polyp with a few tentacles,
// the adult.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the other animals' are (coralscene.js) and hazed by its depth. They are the
// mockups' colours under white light, and go toward the mockups' bleached colours as the
// symbionts fall (`sym`, the symbionts against the species' full density). A display choice,
// to be judged by the owner in a browser (framework design, section 10).

// The palette: index 0 is clear.
export const TIP = 1;
export const TENTACLE = 2;
export const DISC = 3;
export const MOUTH = 4;
export const COLUMN = 5;
export const STRIPE = 6;
export const FOOT = 7;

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

// The looks, upright (the foot on the lowest row), from the mockups. `T` a tentacle's tip, `t`
// a tentacle, `D` the oral disc, `M` the mouth, `C` the column, `S` its stripe, `F` the foot.
const ADULT_OPEN = [
  "..T.....T.....T..",
  "...t....t....t...",
  "T...t...t...t...T",
  ".t...t..t..t...t.",
  "..t...t.t.t...t..",
  "Tt.t...ttt...t.tT",
  "..ttttDDDDDtttt..",
  "...tDDDDMDDDDt...",
  "....DDDDDDDDD....",
  ".....CCCCCCC.....",
  "......CCSCC......",
  "......CCSCC......",
  "......CCSCC......",
  "......CCSCC......",
  ".....CCCSCCC.....",
  "....CCCCSCCCC....",
  "...FFFFFFFFFFF...",
];
const ADULT_HALF = [
  "....T...T...T....",
  ".....t..t..t.....",
  "...T.t..t..t.T...",
  "....tttDDDttt....",
  ".....DDDMDDD.....",
  "......CCCCC......",
  "......CCSCC......",
  ".....CCCSCCC.....",
  "....FFFFFFFFF....",
];
const ADULT_SHUT = [
  ".......CCC.......",
  "......CCSCC......",
  ".....CCCSCCC.....",
  "....CCCCSCCCC....",
  "....FFFFFFFFF....",
];
const YOUNG_OPEN = [
  "T..T..T",
  ".t.t.t.",
  "TtDMDtT",
  "..CCC..",
  "..CSC..",
  ".FFFFF.",
];
const YOUNG_HALF = [
  ".T.T.T.",
  ".tDMDt.",
  "..CCC..",
  "..CSC..",
  ".FFFFF.",
];
const YOUNG_SHUT = [
  "..CCC..",
  "..CSC..",
  ".FFFFF.",
];
const PIECE = ["FF"];

const CODE = { ".": 0, T: TIP, t: TENTACLE, D: DISC, M: MOUTH, C: COLUMN, S: STRIPE, F: FOOT };

// How far a creeping foot is drawn out, and how far a stinging tentacle reaches past the
// crown, art pixels. Display choices after the mockups.
const CREEP_PX = 3;
const STING_PX = 3;

function grid(rows) {
  const h = rows.length, w = rows[0].length;
  const px = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[y * w + x] = CODE[rows[y][x]];
  return { w, h, px, ax: Math.floor(w / 2), ay: h - 1 };
}

// `s` widened by `n` clear columns on its right.
function widened(s, n) {
  const w = s.w + n;
  const px = new Uint8Array(w * s.h);
  for (let y = 0; y < s.h; y++) px.set(s.px.subarray(y * s.w, (y + 1) * s.w), y * w);
  return { ...s, w, px };
}

// The foot drawn out CREEP_PX to the right: the foot glides that way.
function creeping(s) {
  const out = widened(s, CREEP_PX);
  const y = out.h - 1;
  let last = -1;
  for (let x = 0; x < out.w; x++) if (out.px[y * out.w + x] === FOOT) last = x;
  for (let x = last + 1; x <= last + CREEP_PX && x < out.w; x++) out.px[y * out.w + x] = FOOT;
  return out;
}

// One tentacle reaching out sideways from the crown, past its other tentacles, its tip at the
// end: it touches what it stings (the mockup's sting at a xenia stalk beside it).
function stinging(s) {
  // the oral disc's top row, and the crown's rightmost pixel on the row above it
  let disc = -1;
  for (let y = 0; y < s.h && disc < 0; y++) {
    for (let x = 0; x < s.w; x++) if (s.px[y * s.w + x] === DISC) disc = y;
  }
  if (disc < 1) return s;
  const from = disc - 1;
  let right = -1;
  for (let x = 0; x < s.w; x++) if (s.px[from * s.w + x] !== 0) right = x;
  const out = widened(s, STING_PX + 1);
  for (let k = 1; k <= STING_PX + 1; k++) {
    // out along the row, rising one row half way
    const y = k > (STING_PX + 1) / 2 ? from - 1 : from;
    out.px[y * out.w + right + k] = k === STING_PX + 1 ? TIP : TENTACLE;
  }
  return out;
}

// `s` sheared along x by `f`: each row `dy` rows below the anchor (negative above it) moves
// `round(f * dy)` to the right; or along y (`alongY`): each column `dx` right of the anchor
// moves `round(f * dx)` down. Every pixel is kept, none doubled.
function sheared(s, f, alongY = false) {
  if (f === 0) return s;
  const n = alongY ? s.w : s.h;
  const moves = Array.from({ length: n }, (_, i) => Math.round(f * (i - (alongY ? s.ax : s.ay))));
  const lo = Math.min(0, ...moves), hi = Math.max(0, ...moves);
  const w = alongY ? s.w : s.w + hi - lo, h = alongY ? s.h + hi - lo : s.h;
  const px = new Uint8Array(w * h);
  for (let y = 0; y < s.h; y++) {
    for (let x = 0; x < s.w; x++) {
      const [X, Y] = alongY ? [x, y + moves[x] - lo] : [x + moves[y] - lo, y];
      px[Y * w + X] = s.px[y * s.w + x];
    }
  }
  return alongY ? { ...s, w, h, px, ay: s.ay - lo } : { ...s, w, h, px, ax: s.ax - lo };
}

// `s` leant `angle` radians clockwise on the screen (at most an eighth of a turn): the rows
// above the foot shift sideways (a shear along x, so the thin tentacles stay whole), and the
// foot's row tilts the same way to lie along the slope it stands on.
function leant(s, angle) {
  if (angle === 0) return s;
  const t = Math.tan(angle);
  const body = sheared(s, -t);
  // the foot's row alone, along y: each pixel `dx` right of the anchor `round(t * dx)` down
  const foot = body.h - 1;
  const moves = Array.from({ length: body.w }, (_, x) => Math.round(t * (x - body.ax)));
  const lo = Math.min(0, ...moves), hi = Math.max(0, ...moves);
  const h = body.h + hi - lo;
  const px = new Uint8Array(body.w * h);
  px.set(body.px.subarray(0, foot * body.w), -lo * body.w);
  for (let x = 0; x < body.w; x++) {
    const p = body.px[foot * body.w + x];
    if (p !== 0) px[(foot - lo + moves[x]) * body.w + x] = p;
  }
  return { ...body, h, px, ay: body.ay - lo };
}

// `s` turned `k` quarter turns clockwise on the screen (y down) about its anchor: one turn
// stands it to the right (its foot to the left).
function quarter(s, k) {
  let out = s;
  for (let t = 0; t < ((k % 4) + 4) % 4; t++) {
    const { w, h } = out;
    const px = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[x * h + (h - 1 - y)] = out.px[y * w + x];
    out = { ...out, w: h, h: w, px, ax: h - 1 - out.ay, ay: out.ax };
  }
  return out;
}

// `s` stood along `step` sixteenths of a turn clockwise from up: the nearest quarter turn, and
// the rest (up to an eighth of a turn) by shears.
function turned(s, step) {
  const k = Math.round(step / 4) % 4;
  const rest = step - 4 * Math.round(step / 4);
  return quarter(leant(s, (rest * Math.PI) / 8), k);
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
  const rows = st === 0 ? PIECE : st === 1 ? [YOUNG_SHUT, YOUNG_HALF, YOUNG_OPEN][look] : [ADULT_SHUT, ADULT_HALF, ADULT_OPEN][look];
  let shape = grid(rows);
  // a piece has no crown to sting with and no column to creep under
  if (sting && st > 0 && look > 0) shape = stinging(shape);
  if (creep && st > 0) shape = creeping(shape);
  shape = trimmed(turned(shape, step));
  s = { ...shape, refl: aiptasiaReflectance(pale / PALE_STEPS) };
  if (cache.size > 4096) cache.clear();
  cache.set(key, s);
  return s;
}
