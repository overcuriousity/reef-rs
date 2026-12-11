// The bristle worm, Capitella, drawn as pixel art (pure: no DOM). An adult is 15 to 40 mm long
// and under a millimetre thick (docs/tasks/2026-12-11-capitella-sources.md): 13 art pixels of
// 1.5 mm, one thick, a thread-like body of red-brown segments (red with its blood) with a
// redder, pointed head end, in a gentle curve along the way it crawls. Seen from any side the
// same, so one view serves rock, sand and the panes.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the copepod's are (coralscene.js) and hazed by its depth. The look follows
// photographs of Capitella; a display choice, to be judged by the owner in a browser
// (framework design, section 10).

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// The palette: index 0 is clear.
export const BODY = 1;
export const SEGMENT = 2;
export const HEAD = 3;
export const CAPITELLA_REFLECTANCE = [
  null,
  ramp(0.08, 0.42), // the body, red-brown
  ramp(0.05, 0.26), // the darker rings between segments
  ramp(0.07, 0.5), // the head end, redder
];

const LENGTH = 13;
// How far the middle of the body bows out of the straight line, art pixels.
const BOW = 0.9;

// The worm turned to `step` sixteenths of a turn: points along its length from tail to head,
// bowed in a gentle curve, put on the pixels they fall in.
function wormAt(step) {
  const a = (step * 2 * Math.PI) / 16;
  const cos = Math.cos(a), sin = Math.sin(a);
  const half = (LENGTH - 1) / 2;
  const points = [];
  for (let i = 0; i < LENGTH; i++) {
    const t = i - half;
    const bow = BOW * Math.sin((Math.PI * i) / (LENGTH - 1));
    // along the heading (t) and across it (bow)
    const x = Math.round(t * cos - bow * sin);
    const y = Math.round(t * sin + bow * cos);
    const p = i >= LENGTH - 2 ? HEAD : i % 2 === 1 ? SEGMENT : BODY;
    points.push([x, y, p]);
  }
  const x0 = Math.min(...points.map((p) => p[0])), y0 = Math.min(...points.map((p) => p[1]));
  const w = Math.max(...points.map((p) => p[0])) - x0 + 1;
  const h = Math.max(...points.map((p) => p[1])) - y0 + 1;
  const px = new Uint8Array(w * h);
  for (const [x, y, p] of points) px[(y - y0) * w + (x - x0)] = p;
  // the anchor, drawn at the worm's place: the middle of its body
  const [mx, my] = points[Math.floor(LENGTH / 2)];
  return { w, h, px, ax: mx - x0, ay: my - y0 };
}

const SPRITES = Array.from({ length: 16 }, (_, k) => wormAt(k));

// The worm's sprite for a heading in radians (0 along +x, y down), in 16 steps:
// `{ w, h, px, ax, ay }`, palette indices (0 clear) row by row and the anchor.
export function capitellaSprite(headingRad) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  const step = ((Math.round((h / (2 * Math.PI)) * 16) % 16) + 16) % 16;
  return SPRITES[step];
}
