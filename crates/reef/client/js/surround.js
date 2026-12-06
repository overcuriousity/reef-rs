// What surrounds the tank on the canvas: the dark room, the lamp's fixture hanging above the
// water with one glow beneath it in the mixed colour of the channels, the tank's glass rim,
// and the cabinet the tank stands on. The tank's picture itself is view.js's.
//
// Everything is measured in art pixels times the layout's `scale` (device pixels per art
// pixel; fit.js), so it lands on whole device pixels as the tank does, and moves with the
// tank when the view pans along it. The colours are display choices, not simulation values,
// except the glow's, which is made of the lamp channels' screen colours at their levels.

// The room: an almost black blue-grey. Source: display choice, the mock-ups the owner
// accepted (docs/art/ui/mockups-2026-12-06).
export const ROOM = "#05090A";

// The lamp's housing seen from the front: LAMP_HOUSING_ART_PX high, LAMP_GAP_ART_PX above the
// tank's rim, LAMP_LENGTH_SHARE of the tank's length, centred over it, in LAMP_HOUSING.
// Source: display choice (task 19 of the stage 2 completion plan).
export const LAMP_HOUSING_ART_PX = 10;
export const LAMP_GAP_ART_PX = 8;
export const LAMP_LENGTH_SHARE = 0.8;
export const LAMP_HOUSING = "#15191b";

// The glow strip under the housing, art pixels high (within the gap). Source: display choice.
export const LAMP_GLOW_ART_PX = 2;

// The least height above the tank the fixture is drawn in, art pixels: with less, nothing is
// drawn above the tank. Source: display choice (task 19).
export const LAMP_ROOM_ART_PX = 20;

// The glass rim round the tank: RIM_ART_PX wide, in RIM, lighter than the room. Source:
// display choice.
export const RIM_ART_PX = 2;
export const RIM = "#3b4548";

// The cabinet below the tank, the tank's length: a top edge CABINET_TOP_ART_PX high, two doors
// (one half of the length each, parted by a seam CABINET_SEAM_ART_PX wide in the plinth's
// grey), and a plinth CABINET_PLINTH_ART_PX high at the bottom, in three greys. Where there is
// less height the top edge and the plinth take what there is first. Source: display choice.
export const CABINET_TOP_ART_PX = 4;
export const CABINET_PLINTH_ART_PX = 8;
export const CABINET_SEAM_ART_PX = 1;
export const CABINET_TOP = "#2b3033";
export const CABINET_DOOR = "#1c2022";
export const CABINET_PLINTH = "#101315";

// The device pixels the fixture takes above the tank at `scale` with `above` device pixels of
// room there: the housing and the gap, or 0 when `above` is less than LAMP_ROOM_ART_PX.
export function lampHeight(above, scale) {
  return above >= LAMP_ROOM_ART_PX * scale ? (LAMP_HOUSING_ART_PX + LAMP_GAP_ART_PX) * scale : 0;
}

// The colour of the lamp's glow: sRGB bytes `[r, g, b]`, the channels' screen colours
// `colours` (R, G, B per channel, each at the channel's full level) times their `levels` (0 to
// 1, one per channel), added and clipped to 255. Black when every level is 0, and when the
// colours are not known or the levels do not fit them.
export function mixedLampColour(colours, levels) {
  const out = [0, 0, 0];
  if (!colours || !levels || colours.length !== 3 * levels.length) return out;
  for (let c = 0; c < levels.length; c++) {
    const level = Number.isFinite(levels[c]) ? Math.max(0, levels[c]) : 0;
    for (let k = 0; k < 3; k++) out[k] += colours[3 * c + k] * level;
  }
  return out.map((v) => Math.min(255, Math.round(v)));
}

// Paints the room, the lamp's fixture, the glass rim and the cabinet on `ctx`, round where the
// tank is drawn. `place`: the layout (fit.js: `scale`, `tankLeft`, `tankTop`, `viewW`,
// `viewH`, `above`, `below`) with `width` and `height` (the canvas's, device pixels),
// `offset` and `offsetY` (the pan's) and `tankW`, `tankH` (the picture's size, art pixels).
// `lamp`: `{ colours, levels }` for mixedLampColour, or null while the channels are not
// known (the glow is then dark). Returns whether the fixture was drawn.
export function drawSurround(ctx, place, lamp) {
  const { scale, tankLeft, tankTop, viewW, viewH, above, below, width, height, offset, offsetY, tankW, tankH } = place;
  const fill = (colour, x, y, w, h) => {
    if (w <= 0 || h <= 0) return;
    ctx.fillStyle = colour;
    ctx.fillRect(x, y, w, h);
  };
  // the screen's x of the tank's art pixel `ax` along its length
  const xOf = (ax) => tankLeft + (ax - offset) * scale;
  // a span of the tank's length (art pixels), cut to what is shown: [from, to] or null
  const shown = (from, to) => {
    const a = Math.max(from, offset);
    const b = Math.min(to, offset + viewW);
    return b > a ? [a, b] : null;
  };
  const tankBottom = tankTop + viewH * scale;
  const rim = RIM_ART_PX * scale;
  const topShown = offsetY === 0;
  const bottomShown = offsetY + viewH >= tankH;

  fill(ROOM, 0, 0, width, height);

  // the fixture
  const lampH = lampHeight(above, scale);
  const span = shown(Math.round(((1 - LAMP_LENGTH_SHARE) / 2) * tankW), Math.round(((1 + LAMP_LENGTH_SHARE) / 2) * tankW));
  const drawn = lampH > 0 && topShown && span !== null;
  if (drawn) {
    const [from, to] = span;
    const underside = tankTop - LAMP_GAP_ART_PX * scale;
    fill(LAMP_HOUSING, xOf(from), underside - LAMP_HOUSING_ART_PX * scale, (to - from) * scale, LAMP_HOUSING_ART_PX * scale);
    const [r, g, b] = lamp ? mixedLampColour(lamp.colours, lamp.levels) : [0, 0, 0];
    fill(`rgb(${r}, ${g}, ${b})`, xOf(from), underside, (to - from) * scale, LAMP_GLOW_ART_PX * scale);
  }

  // the glass rim, at the tank's edges that are in view
  const shownW = viewW * scale;
  const rimTop = topShown ? tankTop - rim : tankTop;
  const rimBottom = bottomShown ? tankBottom + rim : tankBottom;
  if (topShown) fill(RIM, tankLeft, tankTop - rim, shownW, rim);
  if (bottomShown) fill(RIM, tankLeft, tankBottom, shownW, rim);
  if (offset === 0) fill(RIM, tankLeft - rim, rimTop, rim, rimBottom - rimTop);
  if (offset + viewW >= tankW) fill(RIM, tankLeft + shownW, rimTop, rim, rimBottom - rimTop);

  // the cabinet, under the rim to the screen's bottom
  const cabinetTop = tankBottom + rim;
  const cabinetH = height - cabinetTop;
  if (below > 0 && bottomShown && cabinetH > 0) {
    const x = tankLeft;
    const top = Math.min(CABINET_TOP_ART_PX * scale, cabinetH);
    const plinth = Math.min(CABINET_PLINTH_ART_PX * scale, cabinetH - top);
    const doors = cabinetH - top - plinth;
    fill(CABINET_TOP, x, cabinetTop, shownW, top);
    fill(CABINET_DOOR, x, cabinetTop + top, shownW, doors);
    fill(CABINET_PLINTH, x, height - plinth, shownW, plinth);
    const seamFrom = Math.floor(tankW / 2) - Math.floor(CABINET_SEAM_ART_PX / 2);
    const seam = shown(seamFrom, seamFrom + CABINET_SEAM_ART_PX);
    if (seam) fill(CABINET_PLINTH, xOf(seam[0]), cabinetTop + top, (seam[1] - seam[0]) * scale, doors);
  }
  return drawn;
}
