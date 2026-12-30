// The bristle worm, Capitella, drawn as pixel art (pure: no DOM). An adult is 15 to 40 mm long
// and under a millimetre thick (docs/tasks/2026-12-11-capitella-sources.md): 13 art pixels of
// 1.5 mm, one thick, a thread-like body of red-brown segments (red with its blood) with a
// redder, pointed head end and a paler tail, in a slack S along the way it crawls. Seen from any side the
// same, so one view serves rock, sand and the panes.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the copepod's are (coralscene.js) and hazed by its depth. The look follows
// photographs of Capitella; a display choice, to be judged by the owner in a browser
// (framework design, section 10).

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// Reflectance of blood red: from half of `a` at 400 nm to `a` at 570 nm, rising to `b` at 630 nm
// and beyond.
const red = (a, b) => Array.from({ length: 16 }, (_, k) => {
  const nm = 400 + 18.75 * (k + 0.5);
  return nm < 570 ? a * (0.5 + (nm - 400) / 340) : a + (b - a) * Math.min(1, (nm - 570) / 60);
});

// The palette: index 0 is clear.
export const BODY = 1;
export const SEGMENT = 2;
export const HEAD = 3;
export const TAIL = 4;
export const CAPITELLA_REFLECTANCE = [
  null,
  red(0.12, 0.42), // the body, red-brown
  red(0.07, 0.27), // the darker rings between segments
  red(0.1, 0.55), // the head end, redder
  ramp(0.16, 0.42), // the tail end, thinner and paler
];

const LENGTH = 13;
// How far the body swings to either side of the straight line, art pixels.
const SWING = 1.1;

// The worm turned to `step` sixteenths of a turn: a line from tail to head that swings once to
// each side, put on the pixels it falls in, one after the other and no corner filled twice.
function wormAt(step) {
  const a = (step * 2 * Math.PI) / 16;
  const cos = Math.cos(a), sin = Math.sin(a);
  const half = (LENGTH - 1) / 2;
  let way = [];
  for (let i = 0; i <= 8 * (LENGTH - 1); i++) {
    const t = i / 8 - half;
    const swing = SWING * Math.sin((Math.PI * t) / half);
    const x = Math.round(t * cos - swing * sin), y = Math.round(t * sin + swing * cos);
    const last = way[way.length - 1];
    if (!last || last[0] !== x || last[1] !== y) way.push([x, y]);
  }
  // a pixel whose neighbours along the worm touch at their corners only makes it look thick
  way = way.reduce((kept, p, i) => {
    const before = kept[kept.length - 1], after = way[i + 1];
    const corner = before && after && Math.abs(before[0] - after[0]) === 1 && Math.abs(before[1] - after[1]) === 1;
    if (!corner) kept.push(p);
    return kept;
  }, []);
  const n = way.length;
  const points = way.map(([x, y], i) => [x, y, i >= n - 2 ? HEAD : i < 2 ? TAIL : i % 3 === 1 ? SEGMENT : BODY]);
  const x0 = Math.min(...points.map((p) => p[0])), y0 = Math.min(...points.map((p) => p[1]));
  const w = Math.max(...points.map((p) => p[0])) - x0 + 1;
  const h = Math.max(...points.map((p) => p[1])) - y0 + 1;
  const px = new Uint8Array(w * h);
  for (const [x, y, p] of points) px[(y - y0) * w + (x - x0)] = p;
  // the anchor, drawn at the worm's place: the middle of its body
  const [mx, my] = points[Math.floor(n / 2)];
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
