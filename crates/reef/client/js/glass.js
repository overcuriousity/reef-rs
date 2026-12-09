// The film on the inside of the front glass, drawn over the whole picture (pure: no DOM).
//
// The glass picture (wire.rs, tag 8) gives each tile of the pane its film's transmission in the
// 16 bands. Looking through the pane, everything behind it is seen through the film once: per
// tile, the colour of the full lamp's light after the film against before it, in linear sRGB
// (`tileTints`), multiplies every art pixel of the picture in linear light (`glassHaze`). The
// picture's frame is the front glass (projection.js), so a tile covers its cells' art pixels
// at their own size; between tile centres the tint is blended, so that no tile edge shows.
// This is picture only: what grows on the glass is the server's.

import { srgbByte } from "./colour.js";

const N_BANDS = 16;

// Linear light of each sRGB byte.
const LINEAR = Float32Array.from({ length: 256 }, (_, v) => {
  const c = v / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
});

// Per tile, the linear R, G, B factor its film puts on what is seen through it: three numbers
// per tile, 1 for clear glass. `glass`: 16 bytes per tile; `converter`: colour.js's.
export function tileTints(glass, converter) {
  const tiles = Math.floor(glass.length / N_BANDS);
  const out = new Float32Array(tiles * 3);
  const full = new Float64Array(N_BANDS).fill(255);
  const one = new Float64Array(N_BANDS).fill(1);
  const through = new Float64Array(N_BANDS);
  const clear = new Float64Array(4);
  const seen = new Float64Array(4);
  converter.linear(full, one, clear, 0);
  for (let t = 0; t < tiles; t++) {
    for (let b = 0; b < N_BANDS; b++) through[b] = glass[t * N_BANDS + b] / 255;
    converter.linear(full, through, seen, 0);
    for (let k = 0; k < 3; k++) {
      const f = clear[k] > 0 ? seen[k] / clear[k] : 1;
      out[t * 3 + k] = f < 0 ? 0 : f > 1 ? 1 : f;
    }
  }
  return out;
}

// sRGB byte of each linear value, in OUT_STEPS steps from 0 to 1.
const OUT_STEPS = 65535;
const SRGB = Uint8Array.from({ length: OUT_STEPS + 1 }, (_, i) => srgbByte(i / OUT_STEPS));

// The glass over a picture of `width` × `height` art pixels: `apply(src, dst)` writes into `dst`
// the picture `src` (RGBA bytes) seen through it, each pixel in linear light times the tint at
// its place, blended between the centres of the tiles (`tilesW` × `tilesH` tiles of `tilePx`
// art pixels; `tints` from tileTints). Alpha is copied. Null when every tile is clear. The
// blend is worked out here, once per glass picture; `apply` runs on every frame and only looks
// up.
export function glassHaze(width, height, tints, tilesW, tilesH, tilePx) {
  if (tints.every((t) => t >= 1)) return null;
  const tint = (tx, ty, k) => {
    const x = tx < 0 ? 0 : tx >= tilesW ? tilesW - 1 : tx;
    const y = ty < 0 ? 0 : ty >= tilesH ? tilesH - 1 : ty;
    return tints[(y * tilesW + x) * 3 + k];
  };
  // per pixel and channel, the factor times OUT_STEPS on a linear value
  const factor = new Float32Array(width * height * 3);
  for (let py = 0; py < height; py++) {
    const gy = (py + 0.5) / tilePx - 0.5;
    const ty = Math.floor(gy);
    const wy = gy - ty;
    for (let px = 0; px < width; px++) {
      const gx = (px + 0.5) / tilePx - 0.5;
      const tx = Math.floor(gx);
      const wx = gx - tx;
      for (let k = 0; k < 3; k++) {
        const top = tint(tx, ty, k) * (1 - wx) + tint(tx + 1, ty, k) * wx;
        const bottom = tint(tx, ty + 1, k) * (1 - wx) + tint(tx + 1, ty + 1, k) * wx;
        factor[(py * width + px) * 3 + k] = Math.min(1, top * (1 - wy) + bottom * wy) * OUT_STEPS;
      }
    }
  }
  return {
    width,
    height,
    apply(src, dst) {
      for (let p = 0, i = 0, j = 0; p < width * height; p++, i += 4, j += 3) {
        dst[i] = SRGB[(LINEAR[src[i]] * factor[j] + 0.5) | 0];
        dst[i + 1] = SRGB[(LINEAR[src[i + 1]] * factor[j + 1] + 0.5) | 0];
        dst[i + 2] = SRGB[(LINEAR[src[i + 2]] * factor[j + 2] + 0.5) | 0];
        dst[i + 3] = src[i + 3];
      }
    },
  };
}
