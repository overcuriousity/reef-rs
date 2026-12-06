// The coral and mote art, base size, as material (pure: no DOM; the browser's image decoding
// is passed in).
//
// A sprite's pixel is not a finished colour: `materialOf` turns it into the 16-band
// reflectance of that spot (colour.js: makeReflectance), which the scene lights with the
// simulated light. Coral bodies and their host colour come from the simulated cells and
// pigments; only the moving polyps, crowns, symbiont swatches and motes use sprite material.

// The delivered files by species and form. Strips are horizontal: a polyp strip is 4 frames of
// 3 x 3 px, a pulse strip 6 frames and a bud 3 frames of 12 x 12 px (frames below).
function pocillopora(form) {
  const piece = (name) => `pocillopora_${form}_${name}_base.png`;
  const lean = (name) => ({
    upright: piece(`${name}_upright`),
    slight: piece(`${name}_slight`),
    strong: piece(`${name}_strong`),
  });
  return {
    polyp: lean("polyp"),
    swatch: `pocillopora_${form}_symbiont_swatch.png`,
  };
}

export const SPRITES = {
  pocillopora: { pink: pocillopora("pink"), green: pocillopora("green") },
  xenia: {
    cream: {
      pulse: {
        upright: "xenia_cream_pulse_upright_base.png",
        slight: "xenia_cream_pulse_slight_base.png",
        strong: "xenia_cream_pulse_strong_base.png",
      },
      bud: "xenia_cream_bud_base.png",
      swatch: "xenia_cream_symbiont_swatch.png",
    },
  },
  motes: {
    snow: [1, 2, 3, 4].map((i) => `mote_snow${i}_base.png`),
    cell: [1, 2, 3, 4].map((i) => `mote_cell${i}_base.png`),
  },
};

// A decoded picture: `rgba` is width x height x 4 bytes, rows from the top, not premultiplied.
export class Sprite {
  constructor(width, height, rgba) {
    if (rgba.length !== width * height * 4) throw new Error(`a ${width} x ${height} sprite needs ${width * height * 4} bytes`);
    this.width = width;
    this.height = height;
    this.rgba = rgba;
  }
}

// A strip of `n` frames side by side as `n` sprites of equal width.
export function frames(sprite, n) {
  if (!Number.isInteger(n) || n < 1 || sprite.width % n !== 0) {
    throw new Error(`a strip ${sprite.width} px wide does not cut into ${n} equal frames`);
  }
  const w = sprite.width / n;
  const out = [];
  for (let f = 0; f < n; f++) {
    const rgba = new Uint8Array(w * sprite.height * 4);
    for (let y = 0; y < sprite.height; y++) {
      const from = (y * sprite.width + f * w) * 4;
      rgba.set(sprite.rgba.subarray(from, from + w * 4), y * w * 4);
    }
    out.push(new Sprite(w, sprite.height, rgba));
  }
  return out;
}

// The material of a sprite: `refl` holds 16 band reflectances per pixel (row by row, from the
// top) from the pixel's colour by `reflectanceOf` (colour.js: makeReflectance(bandNm)), and
// `alpha` the pixel's alpha byte. A transparent pixel keeps its alpha of 0 (its refl is of its
// stored colour and is not to be used).
export function materialOf(sprite, reflectanceOf) {
  const n = sprite.width * sprite.height;
  const refl = new Float32Array(n * 16);
  const alpha = new Uint8Array(n);
  const one = new Array(16);
  const seen = new Map(); // a sprite has few colours
  for (let i = 0; i < n; i++) {
    const r = sprite.rgba[4 * i];
    const g = sprite.rgba[4 * i + 1];
    const b = sprite.rgba[4 * i + 2];
    alpha[i] = sprite.rgba[4 * i + 3];
    const key = (r << 16) | (g << 8) | b;
    let bands = seen.get(key);
    if (!bands) {
      bands = Float32Array.from(reflectanceOf(r, g, b, one));
      seen.set(key, bands);
    }
    refl.set(bands, i * 16);
  }
  return { width: sprite.width, height: sprite.height, refl, alpha };
}

// Every file of SPRITES, loaded with `decode(url) -> Promise<Sprite>`: an object from file
// name to Sprite. `baseUrl` is the folder the files are served from ("sprites/").
export async function loadSprites(baseUrl, decode) {
  const names = new Set();
  const walk = (v) => {
    if (typeof v === "string") names.add(v);
    else if (v) Object.values(v).forEach(walk);
  };
  walk(SPRITES);
  const dir = baseUrl.endsWith("/") ? baseUrl : `${baseUrl}/`;
  const list = [...names];
  const loaded = await Promise.all(list.map((name) => decode(dir + name)));
  return Object.fromEntries(list.map((name, i) => [name, loaded[i]]));
}
