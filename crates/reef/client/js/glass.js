// The film on the inside of the front glass, drawn over the whole picture (pure: no DOM).
//
// The glass picture (wire.rs, tag 8) gives each tile of the pane its film's transmission in the
// 16 bands. Looking through the pane, everything behind it is seen through the film once: per
// tile, the colour of the full lamp's light after the film against before it, in linear sRGB
// (`tileTints`), multiplies every art pixel of the picture in linear light (`hazePixels`). The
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

// `dst` = the picture `src` (RGBA bytes, `width` × `height`) seen through the glass: each pixel
// in linear light times the tint at its place, blended between the centres of the tiles
// (`tilesW` × `tilesH` tiles of `tilePx` art pixels; `tints` from tileTints). Alpha is copied.
// Returns false, leaving `dst` alone, when every tile is clear.
export function hazePixels(src, dst, width, height, tints, tilesW, tilesH, tilePx) {
  if (tints.every((t) => t >= 1)) return false;
  const tint = (tx, ty, k) => {
    const x = tx < 0 ? 0 : tx >= tilesW ? tilesW - 1 : tx;
    const y = ty < 0 ? 0 : ty >= tilesH ? tilesH - 1 : ty;
    return tints[(y * tilesW + x) * 3 + k];
  };
  const f = [0, 0, 0];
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
        f[k] = top * (1 - wy) + bottom * wy;
      }
      const i = (py * width + px) * 4;
      dst[i] = f[0] >= 1 ? src[i] : srgbByte(LINEAR[src[i]] * f[0]);
      dst[i + 1] = f[1] >= 1 ? src[i + 1] : srgbByte(LINEAR[src[i + 1]] * f[1]);
      dst[i + 2] = f[2] >= 1 ? src[i + 2] : srgbByte(LINEAR[src[i + 2]] * f[2]);
      dst[i + 3] = src[i + 3];
    }
  }
  return true;
}
