// The holes in the rock's face (pure: no DOM): where they are drawn, and where an animal in one is.
//
// Hello's `holes` lists them as the simulation has them (reef-core's rock_holes.rs), `[x, y, wide, high, lean]`:
// the environment cell the mouth is centred on, its size, mm, and how far its long way leans from level, radians.
// They are part of the rock: a deep one is drawn dark under the upper lip, with some light on the floor behind
// the lower one, a shallow one as a pit with a shaded upper wall, whether an animal is in or not. A mouth much
// wider than high is a crack: it winds and runs out to both sides.
// An animal in its hole is drawn in the mouth and only there.

import { HOLE_CRACK, HOLE_CRACK_BEND, HOLE_DARK, HOLE_FLOOR, HOLE_LIP, HOLE_NARROW_MM, HOLE_PIT, HOLE_RAGGED_PX, HOLE_ROUGH, HOLE_WIDE_MM } from "./palette.js";
import { DEPTH, project, scaleAt } from "./projection.js";

const ART_PX_MM = 1.5;

// A smooth seeded wave over the points of the picture, about -1 to 1, its bumps some `size` pixels wide.
function bumps(x, y, size, k) {
  const a = x / size, b = y / size;
  return (Math.sin(2.1 * a + 1.3 * b + 1.7 * k) + Math.sin(-1.2 * a + 2.3 * b + 2.9 * k) + Math.sin(2.9 * a - 0.7 * b + 4.1 * k)) / 2.2;
}

// How far out of the mouth of hole `k` the point (u, v) is, its long way along u and its size 1 each way:
// below 1 inside. The edge wanders, in a shape of the hole's own; a `crack` (0 to 1) winds.
function outOf(k, u, v, crack) {
  const bent = v - crack * HOLE_CRACK_BEND * (Math.sin(1.3 * k + 1) * (1 - Math.cos(3.1 * u)) + 0.7 * Math.sin(6.2 * u));
  const a = Math.atan2(bent, u);
  const edge = Math.sin(2 * a + 1.7 * k) + 0.6 * Math.sin(3 * a + 2.9 * k) + 0.4 * Math.sin(5 * a + 4.1 * k);
  return Math.hypot(u, bent) / (1 + HOLE_ROUGH * edge);
}

// Cuts `holes` into the rock's `shade` (rockform.js), a picture of `body` (body.js) with `ppc` pixels a
// cell. Returns per pixel the number of the hole whose mouth it lies in, from 1, 0 for none.
export function carve(shade, body, holes, ppc) {
  const at = new Int16Array(body.w * body.h);
  const px = ppc / 4; // pixels of this picture to an art pixel at the front glass
  holes.forEach(([x, y, wide, high, lean = 0], k) => {
    const cx = (x + 0.5) * ppc, cy = (y + 0.5) * ppc;
    const rx = (wide / 2 / ART_PX_MM) * px, ry = (high / 2 / ART_PX_MM) * px;
    // how little deep it is, 0 to 1, and how much of a crack
    const shallow = Math.min(1, Math.max(0, (HOLE_WIDE_MM - high) / (HOLE_WIDE_MM - HOLE_NARROW_MM)));
    const crack = Math.min(1, Math.max(0, (wide / high - HOLE_CRACK[0]) / (HOLE_CRACK[1] - HOLE_CRACK[0])));
    const cos = Math.cos(lean), sin = Math.sin(lean), r = Math.max(rx, ry) * 1.3 + 3;
    for (let j = Math.max(0, Math.floor(cy - r)); j <= Math.min(body.h - 1, cy + r); j++) {
      for (let i = Math.max(0, Math.floor(cx - r)); i <= Math.min(body.w - 1, cx + r); i++) {
        const o = j * body.w + i;
        if (!body.inside[o]) continue;
        const dx = i + 0.5 - cx, dy = j + 0.5 - cy;
        const u = (dx * cos + dy * sin) / rx, v = (dy * cos - dx * sin) / ry;
        const ragged = bumps(i, j, 5, k) + 0.6 * bumps(i, j, 2.4, k + 7);
        const q = outOf(k, u, v, crack) + (crack * HOLE_RAGGED_PX * ragged) / ry;
        if (q < 1) {
          at[o] = k + 1;
          const floor = Math.max(0, 0.4 + 0.6 * v) * q;
          const deep = HOLE_DARK + (HOLE_FLOOR - HOLE_DARK) * floor * floor;
          const down = Math.min(1, Math.max(0, (v + 1) / 2));
          const pit = HOLE_PIT[0] + (HOLE_PIT[1] - HOLE_PIT[0]) * down * down;
          shade[o] *= deep + (pit - deep) * shallow;
        } else if ((q - 1) * ry < 1.2) {
          // the lip: its lower edge catches the light, its upper one turns from it
          shade[o] *= 1 + HOLE_LIP * Math.sin(Math.atan2(v, u));
        }
      }
    }
  });
  return at;
}

// The number of the hole at the fine cell (fx, fy), from 1, or 0: an animal in a hole is in its middle cell.
export function holeAtCell(holes, fx, fy) {
  const x = Math.floor(fx / 2), y = Math.floor(fy / 2);
  return holes.findIndex((h) => h[0] === x && h[1] === y) + 1;
}

// Where an animal is drawn in `hole`: `{ px, py, depth }`, a fish with the share of its light
// each column keeps (`shadeAt`). A fish (`swims`) lies with its head
// in the mouth, looking out to the side it faces (`left`), its sprite `long` art pixels; what walks sits on the
// floor.
export function placeInHole(hole, long, { tankW, cellPx, swims, left }) {
  const [x, y, wide, high] = hole;
  const [px, py] = project(tankW, (x + 0.5) * cellPx, (y + 0.5) * cellPx, DEPTH.rock);
  const k = scaleAt(DEPTH.rock) / ART_PX_MM / 2;
  const rx = wide * k, ry = high * k;
  if (!swims) return { px, py: py + 0.6 * ry, depth: DEPTH.rock };
  const back = Math.max(0, long / 2 - 0.75 * rx);
  // the farther back in the hole, the darker
  const shadeAt = (at) => 1 - 0.5 * Math.min(1, Math.max(0, 0.15 + (0.85 * (at - px) * (left ? 1 : -1)) / rx));
  return { px: px + (left ? back : -back), py, depth: DEPTH.rock, shadeAt };
}
