// The tank's depth (pure: no DOM). This module alone maps between the tank and the picture,
// both ways; everything that draws a thing at its depth, or turns a place in the picture into
// a cell, goes through it.
//
// The tank is a box seen from the front. Its front glass is the picture's frame: a thing at
// the front glass is drawn at its own size and place. Behind it everything is drawn smaller
// toward one point, the eye's, which lies across the middle of the tank and a third of the
// height down from its top; the back wall is drawn at BACK_SCALE of the frame's size. The
// depth share `d` is 0 at the front glass and 1 at the back glass. Places are art pixels of
// 1.5 mm, `x` from the tank's left end and `y` from its top; the picture's art pixels count
// the same way from the frame's left and top edges. Nothing moves with the pointer.

// The back wall's size against the frame. Source: the owner (master spec, section 10; the stage 2 design said
// "about 0.86 of the frame"; the mock-up the owner accepted draws 1 − 0.14 d).
export const BACK_SCALE = 0.86;

// The eye's height, art pixels from the tank's top: a third of the tank's 360. Source: the
// owner (master spec, section 10).
export const EYE_Y = 120;

// The depth share at which each layer is drawn: the front layer in front of the rock, the
// rock layer at the middle of its 30 to 80 % of the depth (spec 5.1), the back wall.
export const DEPTH = Object.freeze({ front: 0.15, rock: 0.55, back: 1 });

// Where the front layer ends and the rock layer begins, as a share of the depth from the front
// glass (reef-core config: FRONT_SHARE 0.30): the bed drawn nearer than this is the front
// layer's sand, the bed behind it the rock layer's.
export const FRONT_TO = 0.3;

// How large a thing at depth `d` is drawn against the same thing at the front glass.
export function scaleAt(d) {
  return 1 - (1 - BACK_SCALE) * d;
}

// Where the tank's art pixel (`x`, `y`) at depth `d` lies in the picture, for a tank `tankW`
// art pixels long: `[px, py]`, picture art pixels, not rounded.
export function project(tankW, x, y, d) {
  const k = scaleAt(d);
  const cx = tankW / 2;
  return [cx + (x - cx) * k, EYE_Y + (y - EYE_Y) * k];
}

// The other way: which of the tank's art pixels at depth `d` is drawn at the picture's art
// pixel (`px`, `py`): `[x, y]`, not rounded.
export function unproject(tankW, px, py, d) {
  const k = scaleAt(d);
  const cx = tankW / 2;
  return [cx + (px - cx) / k, EYE_Y + (py - EYE_Y) / k];
}

// Where a layer's picture of `tankW` × `tankH` art pixels goes in the picture when it is drawn
// at depth `d`: `{ w, h, left, top }`, whole picture art pixels; `left` and `top` are its top
// left corner as projected, rounded.
export function layerSize(tankW, tankH, d) {
  const k = scaleAt(d);
  const [left, top] = project(tankW, 0, 0, d);
  return { w: Math.round(tankW * k), h: Math.round(tankH * k), left: Math.round(left), top: Math.round(top) };
}
