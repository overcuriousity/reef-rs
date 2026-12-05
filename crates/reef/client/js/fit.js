// Fitting the tank to a screen, and moving along a tank that is wider than the screen
// (pure: no DOM).
//
// One art pixel is always a whole number of device pixels, the same number across and down;
// nothing is ever stretched. The tank's height decides the scale; what does not fit sideways
// is reached by panning.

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

// Where the tank goes on a screen of `screenW` × `screenH` CSS pixels at device pixel ratio
// `dpr`, for a tank `tankW` art pixels long (and `tankH` high). Everything returned is a
// whole number; all but `viewW` and `maxPan` (art pixels) are device pixels:
// - `scale`: device pixels per art pixel, the largest whole number at which the tank's height
//   fits the screen's; at least 1.
// - `above`, `below`: the height left over, one third above the tank (the lamp) and the rest
//   below (the cabinet). Both 0 when the tank is taller than the screen.
// - `lampH`: the height of the lamp's bar, which lies directly on the tank: LAMP_BAR_ART_PX
//   art pixels, or all of `above` when that is less. The rest of `above` is room.
// - `tankTop`: the tank's top edge from the screen's top: `above`, or, on a screen lower than
//   the tank at scale 1, negative so that the tank's middle is shown.
// - `viewW`: how many art pixels of the tank's length are shown, whole ones only.
// - `maxPan`: the largest offset of the view along the tank, `tankW - viewW`.
// - `tankLeft`: the left edge of what is shown of the tank: a tank shorter than the screen is
//   wide stands in the middle of the room. When the tank is cut off, the at most `scale - 1`
//   device pixels that hold no whole art pixel are split left and right.
export function fit(screenW, screenH, tankW, dpr, tankH = TANK_H) {
  const ratio = dpr > 0 ? dpr : 1;
  const w = Math.max(1, Math.round(screenW * ratio));
  const h = Math.max(1, Math.round(screenH * ratio));
  const scale = Math.max(1, Math.floor(h / tankH));
  const leftover = h - tankH * scale;
  const above = leftover > 0 ? Math.floor(leftover / 3) : 0;
  const below = leftover > 0 ? leftover - above : 0;
  const tankTop = leftover >= 0 ? above : Math.floor(leftover / 2);
  const viewW = Math.max(1, Math.min(tankW, Math.floor(w / scale)));
  const maxPan = tankW - viewW;
  const tankLeft = Math.max(0, Math.floor((w - viewW * scale) / 2));
  const lampH = Math.min(above, LAMP_BAR_ART_PX * scale);
  return { scale, tankTop, above, below, lampH, viewW, maxPan, tankLeft };
}

// Where along the tank the view is: `offset`, the tank's art pixel at the view's left edge,
// always whole, 0 to `maxPan`. It starts in the tank's middle and, left alone, drifts toward
// the right end, turning round at each end; where `maxPan` is below MIN_DRIFT_ART_PX it does
// not drift.
export class Pan {
  constructor(maxPan) {
    this.maxPan = Math.max(0, maxPan);
    // the place before rounding
    this.at = Math.floor(this.maxPan / 2);
    // +1 toward the tank's right end, -1 toward its left
    this.direction = 1;
    // seconds of pause left
    this.pause = 0;
    // a pointer is down on the tank
    this.held = false;
    this.offset = this.at;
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

  // The picture was dragged `dxArtPx` art pixels to the right (negative: to the left), so the
  // view moves that far the other way, stopping at the tank's ends. Holds the drift still for
  // DRAG_PAUSE_S from now; `drag(0)` only does that.
  drag(dxArtPx) {
    this.pause = DRAG_PAUSE_S;
    this.place(this.at - dxArtPx);
  }

  // `dtSeconds` have passed: the pause runs down, and what is left of the time is drift.
  // Nothing happens while the tank is held, or for a time that is no positive finite number.
  tick(dtSeconds) {
    if (this.held || !Number.isFinite(dtSeconds) || dtSeconds <= 0) return;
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
    this.place(next < this.maxPan ? next : round - next);
  }

  // The screen changed: the view stays where it is, as far as the tank now allows; with less
  // than MIN_DRIFT_ART_PX to pan over it stands in the middle.
  resize(maxPan) {
    this.maxPan = Math.max(0, maxPan);
    this.place(this.maxPan < MIN_DRIFT_ART_PX ? Math.floor(this.maxPan / 2) : this.at);
  }

  place(at) {
    this.at = at < 0 ? 0 : at > this.maxPan ? this.maxPan : at;
    this.offset = Math.round(this.at);
  }
}
