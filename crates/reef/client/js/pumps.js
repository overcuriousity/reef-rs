// The stream turbines drawn as pixel art (pure: no DOM). A compact propeller pump of the kind
// reef keepers hang on a side pane, seen from the front of the tank: a flat black magnet pad on
// the glass, a short neck, a rounded dark grey motor housing, and at its outlet a black cage of
// bars round a three-bladed propeller, which turns. The real thing is about 9 cm long with an
// outlet of 5 cm (`hydro.turbine_m`): 60 by 34 art pixels of 1.5 mm. The look follows
// photographs of such pumps; a display choice, to be judged by the owner in a browser.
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

export const PUMP_W = 60;
export const PUMP_H = 34;
// The propeller's turning positions drawn: a turn in so many steps.
export const PHASES = 12;
// How fast the drawn propeller turns at 30 tank volumes an hour, turns a second; it turns in
// proportion to the flow, and stands at 0. A display choice: the real one turns some 30 times
// a second, which no screen shows as turning.
export const TURNS_PER_S_AT_30 = 2;

// The sprite facing right (its outlet at the right): pad at x 0..2, neck 3..6, housing
// 7..33, cage 34..59.
function facingRight(phase) {
  const w = PUMP_W, h = PUMP_H;
  const px = new Uint8Array(w * h);
  const cy = (h - 1) / 2;
  const set = (x, y, c) => {
    if (x >= 0 && y >= 0 && x < w && y < h) px[y * w + x] = c;
  };
  // the pad: a flat plate on the glass, as tall as the cage
  for (let y = 1; y < h - 1; y++) for (let x = 0; x < 3; x++) set(x, y, PAD);
  // the neck between pad and housing
  for (let y = Math.round(cy - 4); y <= Math.round(cy + 4); y++) for (let x = 3; x < 7; x++) set(x, y, PAD);
  // the housing: a cylinder of radius 12 lying along x, its ends rounded
  const r = 12;
  for (let x = 7; x < 34; x++) {
    const end = Math.min(x - 7, 33 - x);
    const rx = end < 3 ? r - (3 - end) : r;
    for (let y = Math.round(cy - rx); y <= Math.round(cy + rx); y++) {
      const t = (y - cy) / r; // -1 at its top, 1 at its bottom
      set(x, y, t < -0.6 ? SHINE : t > 0.55 ? SHADE : BODY);
    }
  }
  // the cage: a cylinder of radius 16, its bars along x every 3 rows, rings at both ends and
  // across its middle, the outlet ring a little proud
  const rc = 16;
  for (let x = 34; x < w; x++) {
    for (let y = Math.round(cy - rc); y <= Math.round(cy + rc); y++) {
      const ring = x === 34 || x === 35 || x === 46 || x >= w - 2;
      const bar = (y - Math.round(cy - rc)) % 3 === 0;
      if (ring || bar) set(x, y, CAGE);
    }
  }
  // the propeller inside: three blades round the hub on the pump's axis, each seen edge on
  // as a stroke from the hub out to its tip's height, cos of its angle; a blade turned toward
  // the viewer is wide, one seen edge on narrow
  const hubX = [40, 41, 42];
  for (const x of hubX) for (let y = Math.round(cy - 2); y <= Math.round(cy + 2); y++) set(x, y, HUB);
  for (let k = 0; k < 3; k++) {
    const a = (2 * Math.PI * (phase / PHASES + k / 3));
    const reach = Math.cos(a) * (rc - 2);
    const width = 1 + Math.round(3 * Math.abs(Math.sin(a)));
    const steps = Math.round(Math.abs(reach));
    for (let s = 3; s <= steps; s++) {
      const y = Math.round(cy + Math.sign(reach) * s);
      // the blade leans along the axis as it turns: a propeller's pitch
      const lean = Math.round((s / rc) * 3 * Math.sin(a));
      for (let dx = 0; dx < width; dx++) {
        const x = 39 + dx + lean;
        if (px[y * w + x] !== CAGE) set(x, y, BLADE);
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
