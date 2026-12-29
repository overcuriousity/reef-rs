// The stream turbines drawn as pixel art (pure: no DOM). A compact propeller pump of the kind
// reef keepers hang on a side pane, seen from the front of the tank: a flat black magnet pad on
// the glass, a short neck, a rounded dark grey motor housing with a glint along its top, and at its
// outlet a black basket of slats, rounded at its corners, round a three-bladed propeller, which
// turns: a blade coming to the viewer is broad and pale, one turned edge on thin. Drawn as a lean
// 26 by 14 art pixel nano-wavemaker (hidden by default); a display choice, to be judged by the
// owner in a browser.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the snail's are (trochus.js) and hazed by its depth.

// Reflectance flat over the 16 bands.
const flat = (r) => new Array(16).fill(r);

// The palette: index 0 is clear.
export const PAD = 1;
export const BODY = 2;
export const SHADE = 3;
export const SHINE = 4;
export const CAGE = 5;
export const BLADE = 6;
export const HUB = 7;
export const GLINT = 8;
export const INSIDE = 9;
export const SLAT_LIT = 10;
export const BLADE_SHADE = 11;
export const EDGE = 12;
export const PUMP_REFLECTANCE = [
  null,
  flat(0.035), // the rubber pad and its rim
  flat(0.09), // the housing's dark grey
  flat(0.05), // its shaded underside
  flat(0.22), // a highlight along its top
  flat(0.03), // the cage's black bars
  flat(0.42), // the propeller, pale translucent plastic
  flat(0.15), // the propeller's hub
  flat(0.42), // the glint on the housing
  flat(0.012), // the dark inside the basket
  flat(0.075), // the slats where the light falls
  flat(0.2), // a blade turned away
  flat(0.025), // the housing's lower edge and its seam
];

export const PUMP_W = 26;
export const PUMP_H = 14;
// The propeller's turning positions drawn: a turn in so many steps.
export const PHASES = 12;
// How fast the drawn propeller turns at 30 tank volumes an hour, turns a second; it turns in
// proportion to the flow, and stands at 0. A display choice: the real one turns some 30 times
// a second, which no screen shows as turning.
export const TURNS_PER_S_AT_30 = 2;

// The motor's half height at column `x` (4 to 13): an egg, blunt towards the basket.
const MOTOR = [2.5, 3.5, 4.5, 4.5, 5.5, 5.5, 5.5, 5.5, 4.5, 4.5];

// Lean nano-wavemaker facing right (its outlet at the right): slim magnet pad x 0..1, short
// neck x 2..3, egg-shaped motor x 4..13, basket and propeller x 14..25.
function facingRight(phase) {
  const w = PUMP_W, h = PUMP_H;
  const px = new Uint8Array(w * h);
  const cy = (h - 1) / 2;
  const set = (x, y, c) => {
    if (x >= 0 && y >= 0 && x < w && y < h) px[y * w + x] = c;
  };
  // the magnet pad on the glass, its corners rounded, and the neck
  for (let y = 2; y < h - 2; y++) {
    set(0, y, PAD);
    if (y > 2 && y < h - 3) set(1, y, y < 5 ? SHADE : PAD);
  }
  for (let x = 2; x < 4; x++) for (let y = 5; y <= 8; y++) set(x, y, y === 5 ? SHADE : PAD);
  // the motor housing
  MOTOR.forEach((r, i) => {
    const x = 4 + i;
    for (let y = cy - r; y <= cy + r; y++) {
      const t = (y - cy) / r;
      set(x, y, t > 0.95 ? EDGE : t < -0.5 && t > -0.95 ? SHINE : t > 0.45 ? SHADE : BODY);
    }
  });
  for (let x = 7; x < 11; x++) set(x, 3, GLINT);
  for (let y = 4; y <= 9; y++) set(12, y, EDGE); // the seam where the motor comes off
  // the basket: dark inside, a hoop at each end and one between, slats along it
  const top = 0, bottom = h - 1;
  for (let x = 14; x < w; x++) {
    const inset = x === 14 || x === w - 1 ? 2 : x === 15 || x === w - 2 ? 1 : 0;
    for (let y = top + inset; y <= bottom - inset; y++) set(x, y, INSIDE);
  }
  // the propeller, seen from its side: each blade as high as it stands across the view, broad
  // where it faces the viewer
  const hub = 18;
  for (let k = 0; k < 3; k++) {
    const a = 2 * Math.PI * (phase / PHASES + k / 3);
    const reach = Math.cos(a) * 5.4;
    const near = Math.sin(a);
    const half = 0.5 + 0.9 * Math.abs(near);
    for (let y = 1; y < h - 1; y++) {
      const s = (y - cy) / reach;
      if (!(s > 0.1 && s <= 1)) continue;
      const lean = near * s * 1.8;
      const wide = half * Math.sin(Math.PI * (0.2 + 0.7 * s));
      for (let x = 15; x < w - 2; x++) if (Math.abs(x - hub - lean) <= wide) set(x, y, near >= -0.2 ? BLADE : BLADE_SHADE);
    }
  }
  for (let x = hub - 2; x <= hub + 1; x++) for (let y = 6; y <= 7; y++) set(x, y, HUB);
  set(hub + 2, 6, HUB);
  set(hub + 2, 7, HUB);
  // the slats and hoops lie over it
  for (let x = 14; x < w; x++) {
    const inset = x === 14 || x === w - 1 ? 2 : x === 15 || x === w - 2 ? 1 : 0;
    for (let y = top + inset; y <= bottom - inset; y++) {
      const hoop = x === 14 || x === w - 1 || x === 22;
      const rim = y === top + inset || y === bottom - inset;
      const slat = y === 3 || y === 10;
      if (hoop || rim || slat) set(x, y, y <= 3 && !hoop ? SLAT_LIT : CAGE);
    }
  }
  return px;
}

function mirrored(px) {
  const out = new Uint8Array(px.length);
  for (let y = 0; y < PUMP_H; y++) for (let x = 0; x < PUMP_W; x++) out[y * PUMP_W + x] = px[y * PUMP_W + (PUMP_W - 1 - x)];
  return out;
}

const made = new Map();

// The turbine's sprite at propeller position `phase` (0 to PHASES - 1), its outlet toward +x
// (`right`) or -x. `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row, and the anchor,
// the middle of the pad's outer face, which is drawn on the glass it hangs on.
export function turbineSprite(phase, right) {
  const p = ((Math.round(phase) % PHASES) + PHASES) % PHASES;
  const key = `${p}${right ? "r" : "l"}`;
  let sprite = made.get(key);
  if (!sprite) {
    const px = facingRight(p);
    const ay = Math.floor(PUMP_H / 2);
    sprite = right ? { w: PUMP_W, h: PUMP_H, px, ax: 0, ay } : { w: PUMP_W, h: PUMP_H, px: mirrored(px), ax: PUMP_W - 1, ay };
    made.set(key, sprite);
  }
  return sprite;
}

// The propeller's position at `timeS` seconds for a turbine moving `turnover` tank volumes an
// hour: 0 while it stands.
export function phaseAt(timeS, turnover) {
  if (!(turnover > 0) || !Number.isFinite(timeS)) return 0;
  const turns = timeS * TURNS_PER_S_AT_30 * (turnover / 30);
  return Math.floor((turns - Math.floor(turns)) * PHASES);
}

// Where a turbine of `api/equipment`'s `turbines` (`{ x, y, depth, dir, turnover_per_h }`) is
// drawn in a tank `cellsWide` environment cells long of `cellPx` art pixels each: `{ x, y, d,
// right }`, its anchor in the tank's art pixels before projection. It hangs on the side pane
// behind its outlet: its outlet points along `dir`'s x, its pad on the glass at the tank's left
// end for a turbine blowing right, at the right end for one blowing left. Its height is its
// cell's middle.
export function turbinePlace(t, cellsWide, cellPx) {
  const right = !(t.dir && t.dir[0] < 0);
  return { x: right ? 0 : cellsWide * cellPx - 1, y: (t.y + 0.5) * cellPx, d: t.depth, right };
}
