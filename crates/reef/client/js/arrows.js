// The current as arrows (pure: no DOM). The server sends the current as eight slabs from the
// front glass to the back (corals.js: parseCurrent); the page draws it as arrows in three
// depth layers, each the mean of its slabs, at the depth the page draws that layer, through
// projection.js. An arrow points the way the water goes and is the longer the faster it goes;
// one that points toward the back glass is drawn short, as the picture sees it end on.

import { project } from "./projection.js";

// The slabs of each depth layer (reef-core current.rs: FRONT_SLABS, ROCK_SLABS, BACK_SLABS).
export const LAYER_SLABS = Object.freeze({ front: [0, 1, 2], rock: [3, 4, 5], back: [6, 7] });

// The depth share each layer's arrows are drawn at: the front and rock layers where the page
// draws them (projection.js DEPTH, reef-core DRAW_DEPTH), the back layer at the middle of its
// 80 to 100 % of the depth.
export const LAYER_DEPTH = Object.freeze({ front: 0.15, rock: 0.55, back: 0.9 });

// Below this speed, m/s, the water counts as still and has no arrow. A display choice: the
// least a byte of the current can tell at hello's full speed of 1 m/s is 0.008.
export const STILL_M_S = 0.002;

// The speed, m/s, at which an arrow is as long as the gap between two arrows; faster water's
// arrows are no longer. A display choice: the tank's water moves at a few centimetres a
// second, the turbine's jet at up to a metre (2026-12-09 probe: rock layer 0.04 m/s on mean,
// 0.08 at 90 %); at hello's `flow_full_m_s` (1 m/s) every arrow but the jet's would be a dot.
export const ARROW_FULL_M_S = 0.2;

const FULL_BYTE = 127; // a current byte of this is hello's `flow_full_m_s`

// The arrows of `current` (parseCurrent) for the tank of `hello`: one per `spacing` cells
// along and down (default 6), at the middle of its block, for each of `layers` (default all
// three): `{ x, y, depth, vx, vy, vz, speed }`, x and y in cells from the tank's left and top
// (the middle of the block's middle cell), `depth` the share the arrow is drawn at, the
// velocity m/s (x to the right, y down, z toward the back glass). None where the water is still
// or where the layer is rock or sand (the current is 0 there).
export function arrowsOf(current, hello, { spacing = 6, layers = ["front", "rock", "back"] } = {}) {
  const { w, h, v } = current;
  const full = hello.flow_full_m_s > 0 ? hello.flow_full_m_s : 1;
  const out = [];
  const first = Math.floor(spacing / 2);
  for (const layer of layers) {
    const slabs = LAYER_SLABS[layer];
    if (!slabs) continue;
    for (let y = first; y < h; y += spacing) {
      for (let x = first; x < w; x += spacing) {
        let vx = 0;
        let vy = 0;
        let vz = 0;
        for (const s of slabs) {
          const o = 3 * ((s * h + y) * w + x);
          vx += v[o];
          vy += v[o + 1];
          vz += v[o + 2];
        }
        const k = full / FULL_BYTE / slabs.length;
        vx *= k;
        vy *= k;
        vz *= k;
        const speed = Math.hypot(vx, vy, vz);
        if (speed < STILL_M_S) continue;
        out.push({ x: x + 0.5, y: y + 0.5, depth: LAYER_DEPTH[layer], vx, vy, vz, speed });
      }
    }
  }
  return out;
}

// Where `arrow` is drawn in the picture of `scene` (scene.js: `width` art pixels long, `cellPx`
// art pixels a cell, `depthPx` art pixels front to back) when arrows stand `spacing` cells
// apart: `{ from, to }`, picture art pixels, the tail at the arrow's place and depth, the head
// where the water there goes within its length (the gap at ARROW_FULL_M_S and faster).
export function arrowLine(arrow, scene, spacing) {
  const len = Math.min(arrow.speed / ARROW_FULL_M_S, 1) * spacing * scene.cellPx;
  const u = arrow.speed > 0 ? len / arrow.speed : 0;
  const x = arrow.x * scene.cellPx;
  const y = arrow.y * scene.cellPx;
  const from = project(scene.width, x, y, arrow.depth);
  const depth = Math.min(1, Math.max(0, arrow.depth + (arrow.vz * u) / scene.depthPx));
  const to = project(scene.width, x + arrow.vx * u, y + arrow.vy * u, depth);
  return { from, to };
}

// Draws `line` (arrowLine) into `rgba` (`width` × `height` art pixels) in colour `rgb`, with a
// small head of two strokes at its end.
export function drawArrow(rgba, width, height, line, rgb) {
  const put = (px, py) => {
    const x = Math.round(px);
    const y = Math.round(py);
    if (x < 0 || y < 0 || x >= width || y >= height) return;
    const p = 4 * (y * width + x);
    rgba[p] = rgb[0];
    rgba[p + 1] = rgb[1];
    rgba[p + 2] = rgb[2];
    rgba[p + 3] = 255;
  };
  const stroke = (a, b) => {
    const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1])));
    for (let i = 0; i <= n; i++) put(a[0] + ((b[0] - a[0]) * i) / n, a[1] + ((b[1] - a[1]) * i) / n);
  };
  const { from, to } = line;
  stroke(from, to);
  const dx = to[0] - from[0];
  const dy = to[1] - from[1];
  const len = Math.hypot(dx, dy);
  if (len < 2) return;
  // the head: two strokes of a third of the arrow, at 30° to it, at most three art pixels
  const head = Math.min(3, len / 3);
  const [ux, uy] = [dx / len, dy / len];
  const c = Math.cos(Math.PI / 6);
  const s = Math.sin(Math.PI / 6);
  for (const sign of [1, -1]) {
    const hx = -(ux * c - sign * uy * s) * head;
    const hy = -(uy * c + sign * ux * s) * head;
    stroke(to, [to[0] + hx, to[1] + hy]);
  }
}
