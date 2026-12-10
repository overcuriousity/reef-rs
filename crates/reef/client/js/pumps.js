// The stream turbines drawn as pixel art (pure: no DOM). A compact propeller pump of the kind
// reef keepers hang on a side pane, seen from the front of the tank: a flat black magnet pad on
// the glass, a short neck, a rounded dark grey motor housing, and at its outlet a black cage of
// bars round a three-bladed propeller, which turns. Drawn as a lean 26 by 14 art pixel
// nano-wavemaker (hidden by default); a display choice, to be judged by the owner in a browser.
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
export const PUMP_REFLECTANCE = [
  null,
  flat(0.035), // the rubber pad and its rim
  flat(0.09), // the housing's dark grey
  flat(0.05), // its shaded underside
  flat(0.22), // a highlight along its top
  flat(0.03), // the cage's black bars
  flat(0.42), // the propeller, pale translucent plastic
  flat(0.15), // the propeller's hub
];

export const PUMP_W = 26;
export const PUMP_H = 14;
// The propeller's turning positions drawn: a turn in so many steps.
export const PHASES = 12;
// How fast the drawn propeller turns at 30 tank volumes an hour, turns a second; it turns in
// proportion to the flow, and stands at 0. A display choice: the real one turns some 30 times
// a second, which no screen shows as turning.
export const TURNS_PER_S_AT_30 = 2;

// Lean nano-wavemaker facing right (its outlet at the right): slim magnet pad x 0..1, short
// neck x 2..3, low-profile motor x 4..13, compact slotted shroud & propeller x 14..25.
function facingRight(phase) {
  const w = PUMP_W, h = PUMP_H;
  const px = new Uint8Array(w * h);
  const cy = (h - 1) / 2;
  const set = (x, y, c) => {
    if (x >= 0 && y >= 0 && x < w && y < h) px[y * w + x] = c;
  };
  // slim magnet pad on the glass
  for (let y = 2; y < h - 2; y++) for (let x = 0; x < 2; x++) set(x, y, PAD);
  // short stem between pad and motor
  for (let y = Math.round(cy - 2); y <= Math.round(cy + 2); y++) for (let x = 2; x < 4; x++) set(x, y, PAD);
  // lean rounded motor housing
  const r = 4.5;
  for (let x = 4; x < 14; x++) {
    const end = Math.min(x - 4, 13 - x);
    const rx = end === 0 ? r - 1.5 : end === 1 ? r - 0.5 : r;
    for (let y = Math.round(cy - rx); y <= Math.round(cy + rx); y++) {
      const t = (y - cy) / r;
      set(x, y, t < -0.55 ? SHINE : t > 0.5 ? SHADE : BODY);
    }
  }
  // compact open-slat shroud
  const rc = 6;
  const y0 = Math.round(cy - rc);
  const y1 = Math.round(cy + rc);
  for (let x = 14; x < w; x++) {
    for (let y = y0; y <= y1; y++) {
      const ring = x === 14 || x === 20 || x === w - 1;
      const bar = y === y0 || y === y1 || (y - y0) % 3 === 0;
      if (ring || bar) set(x, y, CAGE);
    }
  }
  // compact hub and 3 turning blades inside the shroud
  for (const x of [17, 18]) for (let y = Math.round(cy - 1); y <= Math.round(cy + 1); y++) set(x, y, HUB);
  for (let k = 0; k < 3; k++) {
    const a = 2 * Math.PI * (phase / PHASES + k / 3);
    const reach = Math.cos(a) * (rc - 1);
    const width = 1 + Math.round(Math.abs(Math.sin(a)));
    const steps = Math.round(Math.abs(reach));
    for (let s = 1; s <= steps; s++) {
      const y = Math.round(cy + Math.sign(reach) * s);
      const lean = Math.round((s / rc) * 2 * Math.sin(a));
      for (let dx = 0; dx < width; dx++) {
        const x = 17 + dx + lean;
        if (x >= 15 && x < w - 1 && px[y * w + x] !== CAGE) set(x, y, BLADE);
      }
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
