// Fitting the tank to a screen, zooming, and moving along a tank that is wider than the
// screen (pure: no DOM).
//
// One art pixel is always a whole number of device pixels, the same number across and down;
// nothing is ever stretched. The tank's height decides the fitted scale; the zoom multiplies it
// by a whole number from 1 to ZOOM_MAX. What does not fit sideways, and when zoomed up and
// down, is reached by panning.

// The tank's height in art pixels: 54 cm at 1.5 mm per art pixel (90 cells of 4 art pixels).
export const TANK_H = 360;

// How fast the view drifts along the tank without input, art pixels per second. Source: the
// implementation plan (a display choice): slow enough to watch, the reference tank's 864 art
// pixels pass in 3.6 minutes.
export const DRIFT_ART_PX_PER_S = 4;

// How long a drag holds the drift still, seconds. Source: the implementation plan (a display
// choice).
export const DRAG_PAUSE_S = 20;

// The least pan range worth drifting over, art pixels: on a screen that cuts off fewer than
// this many art pixels of the tank the view stands still in the middle (a drift would turn
// round every few seconds); it can still be dragged. Source: display choice.
export const MIN_DRIFT_ART_PX = 16;

// The most the lamp's bar is high, art pixels (times the scale, in device pixels). Source:
// display choice: a slim fixture lying on the tank, whatever height is left above it.
export const LAMP_BAR_ART_PX = 6;

// The largest zoom: six times the fitted size. Source: the owner (stage 2 completion design,
// 5.8: "1 to 6 times the fitted size").
export const ZOOM_MAX = 6;

// How far the wheel turns for one step of zoom, CSS pixels of a wheel event's `deltaY`; a
// wheel that counts in lines or pages gives one step per event. Source: display choice, the
// value of the mock-up the owner accepted.
export const WHEEL_STEP_PX = 60;

// The zoom `zoom` as it can be: the nearest whole number from 1 to ZOOM_MAX; 1 for anything
// that is no finite number.
export function wholeZoom(zoom) {
  if (!Number.isFinite(zoom)) return 1;
  return Math.min(ZOOM_MAX, Math.max(1, Math.round(zoom)));
}

// The wheel turned `deltaY` in `deltaMode` (a wheel event's: 0 pixels, 1 lines, 2 pages), with
// `rest` CSS pixels of turn left over from before: `[steps, rest]`, the whole steps of zoom
// (+1 in, for a wheel turned away from the user, `deltaY` below 0; -1 out; 0 none) and the
// turn left over for the next event.
export function wheelSteps(rest, deltaY, deltaMode) {
  if (!Number.isFinite(deltaY) || deltaY === 0) return [0, rest];
  if (deltaMode !== 0) return [deltaY < 0 ? 1 : -1, 0];
  const turned = rest + deltaY;
  if (Math.abs(turned) < WHEEL_STEP_PX) return [0, turned];
  return [turned < 0 ? 1 : -1, 0];
}

// Where the tank goes on a screen of `screenW` × `screenH` CSS pixels at device pixel ratio
// `dpr`, for a tank `tankW` art pixels long (and `tankH` high), at zoom `zoom` (made whole, 1
// to ZOOM_MAX, by wholeZoom). The picture's frame is the tank's front glass (projection.js),
// so its art pixels count as the tank's do. Everything returned is a whole number; `viewW`,
// `viewH`, `maxPan` and `maxPanY` are art pixels, `zoom` is a factor, all others are device
// pixels:
// - `base`: device pixels per art pixel at zoom 1, the largest whole number at which the
//   tank's height fits the screen's; at least 1.
// - `zoom`: the zoom as used; `scale`: device pixels per art pixel, `base × zoom`.
// - `above`, `below`: at zoom 1 the height left over, one third above the tank (the lamp) and
//   the rest below (the cabinet). Both 0 when the tank is taller than the screen, and when
//   zoomed.
// - `lampH`: the height of the lamp's bar, which lies directly on the tank: LAMP_BAR_ART_PX
//   art pixels, or all of `above` when that is less. The rest of `above` is room.
// - `viewW`, `viewH`: how many art pixels of the picture's length and height are shown, whole
//   ones only; at zoom 1 `viewH` is the tank's whole height, also on a screen lower than it.
// - `maxPan`, `maxPanY`: the largest offsets of the view along the tank and down from its top,
//   `tankW - viewW` and `tankH - viewH`; at zoom 1 `maxPanY` is 0.
// - `tankTop`: the top edge of what is shown of the tank from the screen's top. At zoom 1
//   `above`, or, on a screen lower than the tank, negative so that the tank's middle is shown;
//   when zoomed, the at most `scale - 1` device pixels that hold no whole art pixel are split
//   above and below.
// - `tankLeft`: the left edge of what is shown of the tank: a tank shorter than the screen is
//   wide stands in the middle of the room. When the tank is cut off, the at most `scale - 1`
//   device pixels that hold no whole art pixel are split left and right.
export function fit(screenW, screenH, tankW, dpr, tankH = TANK_H, zoom = 1) {
  const ratio = dpr > 0 ? dpr : 1;
  const w = Math.max(1, Math.round(screenW * ratio));
  const h = Math.max(1, Math.round(screenH * ratio));
  const z = wholeZoom(zoom);
  const base = Math.max(1, Math.floor(h / tankH));
  const scale = base * z;
  const viewW = Math.max(1, Math.min(tankW, Math.floor(w / scale)));
  const maxPan = tankW - viewW;
  const tankLeft = Math.max(0, Math.floor((w - viewW * scale) / 2));
  if (z > 1) {
    const viewH = Math.max(1, Math.min(tankH, Math.floor(h / scale)));
    const tankTop = Math.max(0, Math.floor((h - viewH * scale) / 2));
    const maxPanY = tankH - viewH;
    return { base, zoom: z, scale, tankTop, above: 0, below: 0, lampH: 0, viewW, viewH, maxPan, maxPanY, tankLeft };
  }
  const leftover = h - tankH * scale;
  const above = leftover > 0 ? Math.floor(leftover / 3) : 0;
  const below = leftover > 0 ? leftover - above : 0;
  const tankTop = leftover >= 0 ? above : Math.floor(leftover / 2);
  const lampH = Math.min(above, LAMP_BAR_ART_PX * scale);
  return { base, zoom: 1, scale, tankTop, above, below, lampH, viewW, viewH: tankH, maxPan, maxPanY: 0, tankLeft };
}

// Where in the tank the view is and how near: `offset`, the picture's art pixel at the view's
// left edge, always whole, 0 to `maxPan`; `offsetY`, the art pixel at its top edge, always
// whole, 0 to `maxPanY` (which fit gives as 0 at zoom 1); and `zoom`, a whole number from 1
// to ZOOM_MAX. It starts in the tank's middle at zoom 1 and, left alone at zoom 1, drifts
// toward the right end, turning round at each end; where `maxPan` is below MIN_DRIFT_ART_PX,
// or while zoomed, it does not drift.
export class Pan {
  constructor(maxPan, maxPanY = 0) {
    this.maxPan = Math.max(0, maxPan);
    this.maxPanY = Math.max(0, maxPanY);
    this.zoom = 1;
    // the place before rounding
    this.at = Math.floor(this.maxPan / 2);
    this.y = 0;
    // +1 toward the tank's right end, -1 toward its left
    this.direction = 1;
    // seconds of pause left
    this.pause = 0;
    // a pointer is down on the tank
    this.held = false;
    this.offset = this.at;
    this.offsetY = 0;
  }

  // A pointer went down on the tank: the drift stands still until `release`.
  hold() {
    this.held = true;
  }

  // The pointer let go: the drift stays still for DRAG_PAUSE_S from now.
  release() {
    if (!this.held) return;
    this.held = false;
    this.pause = DRAG_PAUSE_S;
  }

  // The picture was dragged `dxArtPx` art pixels to the right (negative: to the left) and
  // `dyArtPx` down (negative: up), so the view moves that far the other way, stopping at the
  // tank's ends; up and down only while there is room for it (`maxPanY`, when zoomed). Holds
  // the drift still for DRAG_PAUSE_S from now; `drag(0)` only does that.
  drag(dxArtPx, dyArtPx = 0) {
    this.pause = DRAG_PAUSE_S;
    this.place(this.at - dxArtPx, this.y - dyArtPx);
  }

  // The zoom became `zoom` (made whole, 1 to ZOOM_MAX) about the picture's art pixel (`artX`,
  // `artY`), which is to stay under the pointer: the pointer lies `fromLeft` and `fromTop` art
  // pixels of the new zoom from the new view's left and top edges, and the new pan ranges are
  // `maxPan` and `maxPanY` (fit's at the new zoom). At the tank's ends the view stops at the
  // end and the pixel moves. Holds the drift still for DRAG_PAUSE_S from now.
  zoomAt(zoom, artX, artY, fromLeft, fromTop, maxPan = this.maxPan, maxPanY = this.maxPanY) {
    this.zoom = wholeZoom(zoom);
    this.maxPan = Math.max(0, maxPan);
    this.maxPanY = Math.max(0, maxPanY);
    this.pause = DRAG_PAUSE_S;
    this.place(artX - fromLeft, artY - fromTop);
  }

  // `dtSeconds` have passed: the pause runs down, and what is left of the time is drift.
  // Nothing happens while the tank is held, while zoomed, or for a time that is no positive
  // finite number.
  tick(dtSeconds) {
    if (this.held || this.zoom !== 1 || !Number.isFinite(dtSeconds) || dtSeconds <= 0) return;
    let dt = dtSeconds;
    if (this.pause > 0) {
      const waited = Math.min(this.pause, dt);
      this.pause -= waited;
      dt -= waited;
    }
    if (dt === 0 || this.maxPan < MIN_DRIFT_ART_PX) return;
    // along the path there and back (length 2 maxPan), then folded onto the tank
    const round = 2 * this.maxPan;
    const along = this.direction > 0 ? this.at : round - this.at;
    const next = (along + DRIFT_ART_PX_PER_S * dt) % round;
    this.direction = next < this.maxPan ? 1 : -1;
    this.place(next < this.maxPan ? next : round - next, this.y);
  }

  // The screen changed: the view stays where it is, as far as the tank now allows; at zoom 1
  // with less than MIN_DRIFT_ART_PX to pan over it stands in the middle.
  resize(maxPan, maxPanY = 0) {
    this.maxPan = Math.max(0, maxPan);
    this.maxPanY = Math.max(0, maxPanY);
    const middle = this.zoom === 1 && this.maxPan < MIN_DRIFT_ART_PX;
    this.place(middle ? Math.floor(this.maxPan / 2) : this.at, this.y);
  }

  place(at, y) {
    this.at = at < 0 ? 0 : at > this.maxPan ? this.maxPan : at;
    this.y = y < 0 ? 0 : y > this.maxPanY ? this.maxPanY : y;
    this.offset = Math.round(this.at);
    this.offsetY = Math.round(this.y);
  }
}
