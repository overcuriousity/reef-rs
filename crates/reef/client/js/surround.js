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
// The housing's form: its lit top edge, the cooling fins along it (one every LAMP_FIN_ART_PX art
// pixels, the gap between two darker), the end caps, and the two wires it hangs from. Source:
// display choice.
const LAMP_EDGE = "#39434a";
const LAMP_FIN = "#20272a";
const LAMP_GAP = "#0c0f10";
const LAMP_CAP = "#242c30";
const LAMP_WIRE = "#1b2224";
const LAMP_FIN_ART_PX = 6;
const LAMP_CAP_ART_PX = 5;
const LAMP_WIRE_SHARE = 0.18;

// The glow strip under the housing, art pixels high (within the gap). Source: display choice.
export const LAMP_GLOW_ART_PX = 2;

// The least height above the tank the fixture is drawn in, art pixels: with less, nothing is
// drawn above the tank. Source: display choice (task 19).
export const LAMP_ROOM_ART_PX = 20;

// The glass rim round the tank: RIM_ART_PX wide, in RIM, lighter than the room. Source:
// display choice.
export const RIM_ART_PX = 2;
export const RIM = "#3b4548";
// The rim's outer edge catches the room's light. Source: display choice.
const RIM_EDGE = "#566468";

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
// The doors' form: the shade the top edge throws on them, each door's frame lit above and on its
// left and shaded below and on its right, the panel let into it, and a bar handle beside the seam.
// Source: display choice.
const CABINET_EDGE = "#3d4549";
const CABINET_SHADE = "#131618";
const CABINET_LIT = "#262b2e";
const CABINET_PANEL = "#191d1f";
const HANDLE = "#4a5458";
const HANDLE_SHADE = "#0c0e0f";
const DOOR_FRAME_ART_PX = 7;
const HANDLE_ART_PX = 16;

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
    const top = underside - LAMP_HOUSING_ART_PX * scale;
    // a part of the fixture, art pixels along the tank and down from the housing's top
    const part = (colour, x, y, w, h) => {
      const cut = shown(Math.max(x, from), Math.min(x + w, to));
      if (cut) fill(colour, xOf(cut[0]), top + y * scale, (cut[1] - cut[0]) * scale, h * scale);
    };
    const [left, right] = [Math.round(((1 - LAMP_LENGTH_SHARE) / 2) * tankW), Math.round(((1 + LAMP_LENGTH_SHARE) / 2) * tankW)];
    for (const x of [LAMP_WIRE_SHARE, 1 - LAMP_WIRE_SHARE]) {
      const at = shown(Math.round(left + x * (right - left)), Math.round(left + x * (right - left)) + 1);
      if (at) fill(LAMP_WIRE, xOf(at[0]), 0, scale, top);
    }
    fill(LAMP_HOUSING, xOf(from), top, (to - from) * scale, LAMP_HOUSING_ART_PX * scale);
    for (let x = left + LAMP_CAP_ART_PX + 2; x + 4 < right - LAMP_CAP_ART_PX; x += LAMP_FIN_ART_PX) {
      part(LAMP_FIN, x, 2, 4, 4);
      part(LAMP_GAP, x + 4, 2, 1, 4);
    }
    part(LAMP_CAP, left, 0, LAMP_CAP_ART_PX, LAMP_HOUSING_ART_PX);
    part(LAMP_CAP, right - LAMP_CAP_ART_PX, 0, LAMP_CAP_ART_PX, LAMP_HOUSING_ART_PX);
    part(LAMP_EDGE, left, 0, right - left, 1);
    part(LAMP_GAP, left + LAMP_CAP_ART_PX, LAMP_HOUSING_ART_PX - 1, right - left - 2 * LAMP_CAP_ART_PX, 1);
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

  // the outer edge of the rim, one art pixel, where the room's light falls: above and on the left
  if (topShown) fill(RIM_EDGE, tankLeft, tankTop - rim, shownW, scale);
  if (offset === 0) fill(RIM_EDGE, tankLeft - rim, rimTop, scale, rimBottom - rimTop);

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
    fill(CABINET_EDGE, x, cabinetTop, shownW, Math.min(scale, top));
    const middle = Math.floor(tankW / 2);
    const doorTop = cabinetTop + top;
    // a part of a door, art pixels along the tank and down from the doors' top, cut to the doors
    const part = (colour, x0, y0, w, h) => {
      const cut = shown(x0, x0 + w);
      const y1 = Math.min(doors, (y0 + h) * scale);
      if (cut) fill(colour, xOf(cut[0]), doorTop + y0 * scale, (cut[1] - cut[0]) * scale, y1 - y0 * scale);
    };
    const doorH = Math.floor(doors / scale);
    const F = DOOR_FRAME_ART_PX;
    // with less height the doors stay plain
    if (doorH >= 4 * F) {
      for (const [a, b] of [[0, middle], [middle + 1, tankW]]) {
        part(CABINET_LIT, a, 2, b - a, 1);
        part(CABINET_LIT, a, 2, 1, doorH - 2);
        part(CABINET_SHADE, a, doorH - 1, b - a, 1);
        // the panel let in: shaded where the frame stands over it, lit on its far edges
        part(CABINET_PANEL, a + F, F + 2, b - a - 2 * F, doorH - 2 * F - 2);
        part(CABINET_SHADE, a + F, F + 2, b - a - 2 * F, 1);
        part(CABINET_SHADE, a + F, F + 2, 1, doorH - 2 * F - 2);
        part(CABINET_LIT, a + F, doorH - F - 1, b - a - 2 * F, 1);
        part(CABINET_LIT, b - F - 1, F + 2, 1, doorH - 2 * F - 2);
      }
      const y = F + 4;
      const long = Math.min(HANDLE_ART_PX, doorH - 2 * F - 6);
      for (const a of [middle - 5, middle + 4]) {
        part(HANDLE_SHADE, a + 1, y + 1, 2, long);
        part(HANDLE, a, y, 2, long);
      }
    }
    part(CABINET_SHADE, 0, 0, tankW, 2); // the shade under the top edge
    fill(CABINET_LIT, x, height - plinth, shownW, Math.min(scale, plinth));
    const seamFrom = Math.floor(tankW / 2) - Math.floor(CABINET_SEAM_ART_PX / 2);
    const seam = shown(seamFrom, seamFrom + CABINET_SEAM_ART_PX);
    if (seam) fill(CABINET_PLINTH, xOf(seam[0]), cabinetTop + top, (seam[1] - seam[0]) * scale, doors);
  }
  return drawn;
}
