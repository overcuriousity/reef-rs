// The look of pulsing xenia at the art grain (pure: no DOM).
//
// The measure is the real animal: pale fleshy stalks, each ending in a bouquet of polyps; every
// polyp a slender tube with eight feathery (pinnate) tentacles that open like a hand and close
// like a fist, rhythmically and not in unison. One art pixel is 1.5 mm; a polyp's open crown is
// about 1 cm, 6 to 7 pixels across.
//
// A stalk is one rounded body along its grown path, in any direction: its centre line is the
// path's steps smoothed and laid out every half pixel (worked out when the shapes change). Each
// frame the line is bent as a whole: every piece of it turns by an angle growing evenly from 0
// at the foot, so the far end moves across the stalk by the bend, the foot stays, and the body
// never tears (the length along the line is kept). The tube is drawn by sweeping a disc along
// the bent line; each pixel keeps the nearest surface (a depth per pixel), so stalks of one
// colony merge into one clump at their feet as in the animal. Its shade is that of a cylinder
// lit from above, with a fine fleshy grain that moves with the stalk.
//
// The module draws through a painter: `put(x, y, z, tone, factor, blend)` with picture pixels
// (x, y), z the height toward the viewer (larger is nearer), `tone` an index along the stalk
// (0 at the foot, 1 at the far end), `factor` on the colour's brightness, and `blend` (0 to 1)
// the share of the colour over what is there. A negative `blend` draws in full, but only over a
// pixel already drawn further back (an outline against what lies behind, never over water).
//
// Many polyps crowd on a crown, often in a colour already as bright as the screen shows. So that
// each reads as one body with its eight arms, a polyp's arms are outlined, darker, where they lie
// over a polyp behind them (a selective outline, as pixel artists draw).

// The light (x right, y down, z toward the viewer) and the share of shade not depending on it.
const LIGHT = (() => {
  const l = [-0.25, -0.75, 0.6];
  const n = Math.hypot(...l);
  return l.map((v) => v / n);
})();
const AMBIENT = 0.3;
const FLESH = 0.07;
// The stalk is thicker at its foot (this many times, fading out over FOOT_SHARE of its length)
// and swells a little under the crown.
const FOOT_THICK = 1.35;
const FOOT_SHARE = 0.3;
const CROWN_SWELL = 1.12;
// How much darker the stalk's far end is, under its crown.
const CROWN_SHADE = 0.6;
// Polyps: their stems' length (pixels, from and to), how far round the end of the stalk the
// dome they stand on reaches (radians from its way), the crown's tentacles at open and closed (their
// angle from the polyp's axis, radians; their length, pixels), how far a closing tentacle curls
// in, and the share of a beat the polyp spends closing and opening again.
const STEM_FROM = 7;
const STEM_TO = 14;
const DOME = 2.0;
const OPEN_ANGLE = 1.15;
const SHUT_ANGLE = 0.3;
const OPEN_LENGTH = 5.6;
const SHUT_LENGTH = 2.2;
const CURL = 1.3;
const CLOSING_SHARE = 0.45;
// Every polyp's axis leans this much toward the viewer, so each crown is seen a little from
// the front and its eight arms spread on the screen instead of lying along a line.
const FACING = 0.6;
// The brightness of an open polyp's mouth against its tentacles.
const MOUTH = 0.12;
// The shade of a polyp turned away from the viewer and the light (one turned toward them has 1),
// of its stem, of a tentacle's root (its outer part has 1), of a tentacle turned away (less by
// this share), of the pinnules.
const BACK_SHADE = 0.25;
const STEM_SHADE = 0.4;
const ARM_ROOT = 0.72;
const ARM_TOWARD = 0.2;
const PINNULE = 0.86;
const PINNULE_GAP = 0.62;
// Half the width of an open arm's feather at its widest, pixels.
const PETAL_HALF = 0.0;
// The open hand's rim: how far the arms' tips stand out and the gaps between them draw in (a
// share of the head's radius), the shade round the mouth against the tips, and of a crease.
const LOBE = 0.28;
const HEAD_CENTRE = 0.4;
const CREASE = 0.5;
// The shade of an arm's outline over a polyp behind it.
const OUTLINE = 0.1;
const NEIGHBOURS = [[1, 0], [-1, 0], [0, 1], [0, -1]];
// The brightness of the inside of a crown's cup, in the shade of its tentacles.
const CUP = 0.5;
export const TENTACLES = 8;

export function hash(i, j, seed) {
  let h = (Math.imul(i | 0, 374761393) + Math.imul(j | 0, 668265263) + Math.imul(seed | 0, 2246822519)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

// The centre line of a stalk: `points` [[x, y], ...] in picture pixels from the foot out
// (the steps' centres). Smoothed (the corners of the grid's steps rounded off), then laid out
// every `spacing` pixels. Returns { n, x, y, tx, ty (the way along), length }.
export function stalkLine(points, spacing = 0.5) {
  let p = points.map((q) => [q[0], q[1]]);
  for (let pass = 0; pass < 2 && p.length > 2; pass++) {
    const q = [p[0]];
    for (let i = 1; i < p.length - 1; i++) q.push([(p[i - 1][0] + 2 * p[i][0] + p[i + 1][0]) / 4, (p[i - 1][1] + 2 * p[i][1] + p[i + 1][1]) / 4]);
    q.push(p[p.length - 1]);
    p = q;
  }
  if (p.length === 1) p.push([p[0][0], p[0][1] - spacing]);
  const cum = [0];
  for (let i = 1; i < p.length; i++) cum.push(cum[i - 1] + Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]));
  const length = Math.max(spacing, cum[cum.length - 1]);
  const n = Math.max(2, Math.ceil(length / spacing) + 1);
  const x = new Float32Array(n), y = new Float32Array(n), tx = new Float32Array(n), ty = new Float32Array(n);
  let k = 0;
  for (let i = 0; i < n; i++) {
    const s = (i / (n - 1)) * length;
    while (k < p.length - 2 && cum[k + 1] < s) k++;
    const seg = cum[k + 1] - cum[k] || 1;
    const t = Math.min(1, Math.max(0, (s - cum[k]) / seg));
    x[i] = p[k][0] + (p[k + 1][0] - p[k][0]) * t;
    y[i] = p[k][1] + (p[k + 1][1] - p[k][1]) * t;
    const dx = p[k + 1][0] - p[k][0], dy = p[k + 1][1] - p[k][1], dl = Math.hypot(dx, dy) || 1;
    tx[i] = dx / dl;
    ty[i] = dy / dl;
  }
  return { n, x, y, tx, ty, length };
}

// The stalk's mean way from the foot to the far end (a unit vector).
export function meanWay(line) {
  const dx = line.x[line.n - 1] - line.x[0], dy = line.y[line.n - 1] - line.y[0];
  const l = Math.hypot(dx, dy);
  return l > 0 ? [dx / l, dy / l] : [0, -1];
}

// The bend (radians, turned in full by the far end; positive turns the way clockwise on the
// screen, x right and y down) that moves the far end of `line` about `leanPx` to the right
// (across the stalk: only the part of it across the stalk counts) and lets it droop by
// `droopPx` (polyps in): an upright or level stalk bends over downward, toward its lean or else
// toward `side` (+1 or -1); one hanging down does not droop further.
export function bendOf(line, leanPx, droopPx, side = 1) {
  const [wx, wy] = meanWay(line);
  const L = Math.max(1, line.length);
  // the normal on the right of the way: the far end moves along it for a positive bend
  const nx = -wy;
  let a = (2 * leanPx * nx) / L;
  if (droopPx > 0) {
    const toward = Math.abs(wx) > 0.2 ? Math.sign(wx) : a !== 0 ? Math.sign(a) : side;
    const room = Math.min(1, Math.max(0, 1 - wy));
    a += (toward * 2 * droopPx * room) / L;
  }
  return a;
}

// The bent line: each piece of `line` turned by bend × (its length along / the whole), laid
// out again from the foot. Writes x, y, tx, ty into `out` (arrays of line.n) and returns it.
export function bent(line, bend, out) {
  const { n } = line;
  out.x[0] = line.x[0];
  out.y[0] = line.y[0];
  for (let i = 0; i < n; i++) {
    const a = (bend * i) / (n - 1);
    const c = Math.cos(a), s = Math.sin(a);
    out.tx[i] = line.tx[i] * c - line.ty[i] * s;
    out.ty[i] = line.tx[i] * s + line.ty[i] * c;
    if (i > 0) {
      const sx = line.x[i] - line.x[i - 1], sy = line.y[i] - line.y[i - 1];
      const am = (bend * (i - 0.5)) / (n - 1);
      const cm = Math.cos(am), sm = Math.sin(am);
      out.x[i] = out.x[i - 1] + sx * cm - sy * sm;
      out.y[i] = out.y[i - 1] + sx * sm + sy * cm;
    }
  }
  return out;
}

export function lineBuffers(n) {
  return { x: new Float32Array(n), y: new Float32Array(n), tx: new Float32Array(n), ty: new Float32Array(n) };
}

// The stalk's radius at share `u` (0 foot, 1 far end) of its length, for a stalk of radius r.
export function radiusAt(u, r) {
  const foot = u < FOOT_SHARE ? 1 + (FOOT_THICK - 1) * (1 - u / FOOT_SHARE) ** 2 : 1;
  const swell = u > 0.8 ? 1 + (CROWN_SWELL - 1) * ((u - 0.8) / 0.2) : 1;
  return r * foot * swell;
}

// Sweeps the tube of radius profile radiusAt(·, r) along the bent line `b` (n points), z lifted
// by `zBase`. The fleshy grain is seeded by `seed` and fixed to the stalk.
export function drawTube(painter, b, n, r, zBase, seed) {
  for (let i = 0; i < n; i++) {
    const u = i / (n - 1);
    const ri = radiusAt(u, r);
    const nx = -b.ty[i], ny = b.tx[i];
    const along = Math.floor(i / 2);
    for (let t = -ri; t <= ri + 1e-6; t += 0.5) {
      const q = t / ri;
      const nz = Math.sqrt(Math.max(0, 1 - q * q));
      const lit = q * nx * LIGHT[0] + q * ny * LIGHT[1] + nz * LIGHT[2];
      const flesh = 1 + FLESH * (hash(along, Math.round(t * 2), seed) - 0.5) * 2;
      // the far end stands in the shade of its own crown
      const shaded = 1 - CROWN_SHADE * Math.min(1, Math.max(0, (u - 0.6) / 0.3));
      const f = (AMBIENT + (1 - AMBIENT) * Math.max(0, lit)) * flesh * shaded;
      painter.put(b.x[i] + nx * t, b.y[i] + ny * t, zBase + nz * ri, u, f, 1);
    }
  }
}

// (A xenia's shading is all below one: its simulated colour is often the brightest the screen
// shows, so form can only be shown by shade below it. Its drawn mean is therefore below the
// simulated colour's, about 0.5 on a stalk and 0.6 on a crown. Scaled to a mean of one, as the
// stony coral's is, the stalk was a flat slab (tried 2026-12-07, seen in the browser, undone).)
// A sphere-like knob of radius r at (x, y), for the clump at the feet and closed polyps.
export function drawKnob(painter, x, y, r, z, tone, factor = 1) {
  for (let j = Math.floor(y - r); j <= Math.ceil(y + r); j++) for (let i = Math.floor(x - r); i <= Math.ceil(x + r); i++) {
    const dx = (i + 0.5 - x) / r, dy = (j + 0.5 - y) / r, q = dx * dx + dy * dy;
    if (q > 1) continue;
    const nz = Math.sqrt(1 - q);
    const lit = dx * LIGHT[0] + dy * LIGHT[1] + nz * LIGHT[2];
    painter.put(i + 0.5, j + 0.5, z + nz * r, tone, (AMBIENT + (1 - AMBIENT) * Math.max(0, lit)) * factor, 1);
  }
}

// The polyps of a stalk's crown: `count` of them, seeded by `seed`, spread over a dome on the
// end of the stalk. Each: its place on the dome (`around`, radians from the stalk's way, and
// `turn`, radians round the way, 0 across on the screen, π/2 toward the viewer), its stem's
// length, the turn of its tentacles about its own axis, its phase in the beat, its size, its
// beat rate against the colony's and the seed of its rests (polypOpenness).
export function crownLayout(count, seed, rateSpread = 0) {
  const polyps = [];
  const golden = Math.PI * (3 - Math.sqrt(5));
  for (let q = 0; q < count; q++) {
    // evenly over the dome's area, nearest the way first, then outward
    const share = count > 1 ? (q + 0.5) / count : 0;
    polyps.push({
      around: DOME * Math.sqrt(share) + 0.15 * (hash(q, 1, seed) - 0.5),
      turn: q * golden + 2 * Math.PI * hash(0, 9, seed),
      // the outer polyps stand out further
      stem: STEM_FROM + (STEM_TO - STEM_FROM) * (0.5 * Math.sqrt(share) + 0.5 * hash(q, 2, seed)),
      spin: hash(q, 3, seed) * (Math.PI / 4),
      phase: hash(q, 4, seed),
      size: 0.85 + 0.3 * hash(q, 6, seed),
      // its own beat rate against the colony's (1 ± spread: `rateSpread` of the call), and the
      // seed of the beats it rests through
      rate: 1 + rateSpread * (2 * hash(q, 7, seed) - 1),
      rests: Math.floor(hash(q, 8, seed) * 2147483647),
    });
  }
  return polyps;
}

// The polyp's axis in three dimensions (x right, y down, z toward the viewer) for a stalk whose
// far end points along (wx, wy) on the screen.
export function polypAxis(p, wx, wy) {
  const ca = Math.cos(p.around), sa = Math.sin(p.around);
  const ct = Math.cos(p.turn), st = Math.sin(p.turn);
  // across the way on the screen, and toward the viewer
  const x = wx * ca + sa * ct * -wy;
  const y = wy * ca + sa * ct * wx;
  const z = sa * st + FACING;
  const l = Math.hypot(x, y, z);
  return [x / l, y / l, z / l];
}

// How open a polyp is (0 a fist, 1 a hand) at `turn` (0 to 1) of its beat: it closes by
// `depth` (1 to a fist, 0 not at all) and opens again in CLOSING_SHARE of the beat and stays
// open the rest.
export function openness(turn, depth = 1) {
  const t = ((turn % 1) + 1) % 1;
  return t < CLOSING_SHARE ? 1 - depth * Math.sin((Math.PI * t) / CLOSING_SHARE) : 1;
}

// How open polyp `p` of a crownLayout is when the colony's beat has run `beats` beats: the
// polyp runs at its own rate from its own phase, rests through the share `rest` of its beats
// (held open; which ones is seeded per polyp, a fresh draw each beat) and closes by `depth` in
// the others.
export function polypOpenness(p, beats, rest, depth) {
  const t = p.phase + beats * p.rate;
  if (rest > 0 && hash(Math.floor(t), p.rests, 0x5eed) < rest) return 1;
  return openness(t, depth);
}

// (kept between polyps: the pixels of the head being drawn)
const DRAWN_AT = [];
const MINE = new Set();

// One polyp at the end of a stalk whose far end is (ex, ey) with way (wx, wy) and radius r: its
// stem and its crown of eight pinnate tentacles, `open` (0 to 1) and `out` (the polyps'
// extension, 0 to 1; below `budBelow` the polyp is drawn withdrawn, a small knob). Polyps
// facing the light are a little brighter, those turned away a little darker, so the polyps of
// a bouquet stand apart.
// `stemPx` and `size` stand for the layout's own where given (a short stalk's shorter stems, a
// far layer's smaller polyps).
export function drawPolyp(painter, ex, ey, wx, wy, r, p, open, out, budBelow, zBase, stemPx = p.stem, size = p.size) {
  const A = polypAxis(p, wx, wy);
  const lit = A[0] * LIGHT[0] + A[1] * LIGHT[1] + A[2] * LIGHT[2];
  // turned toward the viewer and the light: lighter; turned away: darker (behind the others).
  // The simulated colour is often already the brightest shown, so the polyps are told apart by
  // shade below it, not by highlights above it.
  const front = Math.max(0, Math.min(1, 0.5 * (A[2] + 1) + 0.25 * lit));
  const shade = BACK_SHADE + (1 - BACK_SHADE) * front;
  const z = zBase + 2 * r + 3 * A[2];
  const bx = ex + A[0] * r * 0.6, by = ey + A[1] * r * 0.6;
  if (out < budBelow) {
    const k = out / budBelow;
    const stem = stemPx * 0.4 * k;
    drawKnob(painter, bx + A[0] * stem, by + A[1] * stem, 0.9 + 0.5 * k, z, 1, shade);
    return;
  }
  const stem = stemPx * (0.5 + 0.5 * out) * size;
  for (let t = 0; t <= stem; t += 0.4) painter.put(bx + A[0] * t, by + A[1] * t, z, 1, STEM_SHADE * shade, 1);
  const mx = bx + A[0] * stem, my = by + A[1] * stem;
  // The open hand: eight feathered arms round the mouth. At this grain (an arm is three to four
  // pixels long and a pixel wide) separate arms merge, so the hand is drawn as what it looks
  // like from a step back: a head of eight lobes, each arm a lobe of the rim, a crease between
  // neighbours, lighter toward the tips and darker round the mouth in the middle. The head is
  // seen as the polyp faces: round when it faces the viewer, an ellipse when it is turned.
  // Closing, the arms fold in over the mouth: the head shrinks to a fist and the lobes go.
  const length = (SHUT_LENGTH + (OPEN_LENGTH - SHUT_LENGTH) * open) * size * (0.7 + 0.3 * out);
  const fold = Math.max(0.5, Math.abs(A[2]) + 0.25 * (1 - open));
  const al = Math.hypot(A[0], A[1]);
  // across the axis on the screen (full length) and along it (foreshortened)
  const ux = al > 1e-3 ? -A[1] / al : 1, uy = al > 1e-3 ? A[0] / al : 0;
  const vx = -uy, vy = ux;
  const ra = length, rb = length * Math.min(1, fold);
  // the head sits a little beyond the stem's end, the way the polyp points
  const hx = mx + A[0] * rb * 0.35, hy = my + A[1] * rb * 0.35;
  const lobes = LOBE * Math.max(0, (open - 0.3) / 0.7);
  const drawnAt = DRAWN_AT;
  drawnAt.length = 0;
  const reach = Math.ceil(ra * (1 + LOBE)) + 1;
  for (let j = Math.floor(hy - reach); j <= Math.ceil(hy + reach); j++) for (let i = Math.floor(hx - reach); i <= Math.ceil(hx + reach); i++) {
    const px = i + 0.5 - hx, py = j + 0.5 - hy;
    const a = (px * ux + py * uy) / ra, c = (px * vx + py * vy) / rb;
    const rr = Math.hypot(a, c);
    const phi = Math.atan2(c, a) + p.spin;
    const wave = Math.cos(TENTACLES * phi);
    const edge = 1 + lobes * wave;
    if (rr > edge) continue;
    // lighter toward the tips, darker round the mouth; the crease between two arms
    let f = HEAD_CENTRE + (1 - HEAD_CENTRE) * Math.min(1, rr / 0.85);
    if (lobes > 0 && wave < -0.55 && rr > 0.4) f *= CREASE;
    if (rr < 0.9 / ra && open > 0.4) f = MOUTH;
    painter.put(i + 0.5, j + 0.5, z + 1 + A[2] * (1 - rr), 1, f * shade, 1);
    drawnAt.push(i, j);
  }
  // the outline over the polyps behind
  const mine = MINE;
  mine.clear();
  for (let k = 0; k < drawnAt.length; k += 2) mine.add(drawnAt[k] * 4096 + drawnAt[k + 1]);
  for (let k = 0; k < drawnAt.length; k += 2) {
    const x = drawnAt[k], y = drawnAt[k + 1];
    for (let q = 0; q < NEIGHBOURS.length; q++) {
      const i = NEIGHBOURS[q][0], j = NEIGHBOURS[q][1];
      if (mine.has((x + i) * 4096 + y + j)) continue;
      painter.put(x + i + 0.5, y + j + 0.5, z - 0.5, 1, OUTLINE * shade, -1);
    }
  }
}
