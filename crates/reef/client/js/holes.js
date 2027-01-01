// The holes in the rock's face (pure: no DOM): where they are drawn, and where an animal in one is.
//
// Hello's `holes` lists them as the simulation has them (reef-core's rock_holes.rs), `[x, y, wide, high]`:
// the environment cell the mouth is centred on and its size, mm. They are part of the rock: drawn dark
// under the upper lip, with some light on the floor behind the lower one, whether an animal is in or not.
// An animal in its hole is drawn in the mouth and only there.

import { HOLE_DARK, HOLE_FLOOR, HOLE_LIP, HOLE_NARROW_MM, HOLE_ROUGH, HOLE_SHALLOW, HOLE_WIDE_MM } from "./palette.js";
import { DEPTH, project, scaleAt } from "./projection.js";

const ART_PX_MM = 1.5;

// How far out the edge of the mouth of hole `k` is at the angle `a`, a share of its plain oval: an edge
// that wanders, of a shape its own.
function edge(k, a) {
  return 1 + HOLE_ROUGH * (Math.sin(2 * a + 1.7 * k) + 0.6 * Math.sin(3 * a + 2.9 * k) + 0.4 * Math.sin(5 * a + 4.1 * k));
}

// Cuts `holes` into the rock's `shade` (rockform.js), a picture of `body` (body.js) with `ppc` pixels a
// cell. Returns per pixel the number of the hole whose mouth it lies in, from 1, 0 for none.
export function carve(shade, body, holes, ppc) {
  const at = new Int16Array(body.w * body.h);
  const px = ppc / 4; // pixels of this picture to an art pixel at the front glass
  holes.forEach(([x, y, wide, high], k) => {
    const cx = (x + 0.5) * ppc, cy = (y + 0.5) * ppc;
    const rx = (wide / 2 / ART_PX_MM) * px, ry = (high / 2 / ART_PX_MM) * px;
    const shallow = HOLE_SHALLOW * Math.min(1, Math.max(0, (HOLE_WIDE_MM - high) / (HOLE_WIDE_MM - HOLE_NARROW_MM)));
    for (let j = Math.max(0, Math.floor(cy - ry - 3)); j <= Math.min(body.h - 1, cy + ry + 3); j++) {
      for (let i = Math.max(0, Math.floor(cx - rx - 3)); i <= Math.min(body.w - 1, cx + rx + 3); i++) {
        const o = j * body.w + i;
        const u = (i + 0.5 - cx) / rx, v = (j + 0.5 - cy) / ry;
        const q = Math.hypot(u, v) / edge(k, Math.atan2(v, u));
        if (!body.inside[o]) continue;
        if (q < 1) {
          at[o] = k + 1;
          const floor = Math.max(0, 0.3 + 0.7 * v) * q;
          const dark = HOLE_DARK + (HOLE_FLOOR - HOLE_DARK) * floor * floor;
          shade[o] *= dark + (1 - dark) * shallow;
        } else if ((q - 1) * Math.min(rx, ry) < 1.2) {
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
  if (!swims) return { px, py: py + 0.75 * ry, depth: DEPTH.rock };
  const back = Math.max(0, long / 2 - 0.75 * rx);
  // the farther back in the hole, the darker
  const shadeAt = (at) => 1 - 0.7 * Math.min(1, Math.max(0, 0.15 + (0.85 * (at - px) * (left ? 1 : -1)) / rx));
  return { px: px + (left ? back : -back), py, depth: DEPTH.rock, shadeAt };
}
