// The canvas: the whole window in device pixels, and on it, in this order, the room (black),
// the lamp above the tank, the tank, the cabinet below.
//
// The canvas's backing store is the window in DEVICE pixels (CSS pixels times the device pixel
// ratio, whole or not), so one art pixel is drawn as `scale` × `scale` device pixels with
// `scale` a whole number (fit.js) and smoothing off, and lands on whole device pixels: no
// pixel is ever smoothed or stretched. `image-rendering: pixelated` (style.css) covers the
// case where the browser's own mapping of the canvas to the screen is not one to one.
//
// - The tank: the scene's picture, or once a coral scene is set (coralscene.js) its picture,
//   the scene's with the corals and the front layer over it (one canvas pixel per art pixel,
//   kept off screen), the part from the pan's offset on. A tank longer than the screen
//   drifts by (fit.js: Pan) and is dragged with a mouse, pen or finger; a shorter one stands
//   in the middle of the room.
// - The lamp: a bar the length of the tank lying directly on it, at most LAMP_BAR_ART_PX art
//   pixels high (fit: `lampH`; the rest of the height above the tank is room), one
//   segment per lamp channel in the order of hello's `lamp_channels`, each in the colour
//   `setLamp` was given (scene.js: lampColours, from the simulation's lamp levels). It moves
//   with the tank. Without colours (the lamp's channels not yet known) nothing is drawn.
// - The cabinet: the height below the tank (fit: `below`), a flat front in CABINET_FRONT
//   (palette.js), the only colour on the page that is not computed from the simulation.
//
// The layout as drawn is written to the canvas's `data-` attributes (`scale`, `pan`,
// `viewW`, `tankLeft`, `tankTop`, `above`, `below`, `lampH`, `lamp`: the number of segments
// drawn; `paintMs`: how long the last redraw took):
// the browser test reads them.
//
// The canvas is painted only when something on it changed (the drift counts), from
// requestAnimationFrame, which a hidden tab does not get. While the tank holds a living
// colony (Corals: `moving`) or motes in the water (CoralScene: `moving`) the coral scene
// draws its picture anew on every animation frame, since its polyps, stalks and motes move
// on the browser's clock; otherwise only when the pictures changed.

import { fit, Pan } from "./fit.js";
import { CABINET_FRONT } from "./palette.js";

// The longest time one animation frame may stand for, seconds: a tab that was hidden does
// not jump along the tank when it is shown again.
const LONGEST_TICK_S = 1;

export class View {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    // the scene's picture, one canvas pixel per art pixel
    this.picture = document.createElement("canvas");
    this.pictureCtx = this.picture.getContext("2d", { alpha: false });
    this.scene = null;
    this.image = null;
    // the coral scene with the tank and the corals it draws from, or null
    this.coralScene = null;
    this.tank = null;
    this.corals = null;
    // the pictures changed since they were last put on the off-screen canvas
    this.pictureChanged = false;
    // R, G, B per lamp channel, or null
    this.lamp = null;
    this.layout = null;
    this.dpr = 1;
    this.pan = new Pan(0);
    // something other than the pan's offset changed since the last paint
    this.dirty = false;
    this.paintedOffset = -1;
    this.lastMs = null;
    // told where the tank lies after every fit: `{ left, top, width, height }` of what is
    // shown of it, in CSS pixels (the page's text over the tank is placed by it)
    this.onPlace = null;
    // the drift stands still while this is set (lens.js); a drag still pans
    this.driftHeld = false;
    // the shop holds the drift too, while a frag is being placed (the lens sets `driftHeld`)
    this.placing = false;
    window.addEventListener("resize", () => this.fit());
    this.watchRatio();
    this.listenForDrags();
    // the next frame is asked for first: a throw in one frame does not end the drawing
    const frame = (ms) => {
      requestAnimationFrame(frame);
      this.tick(ms);
    };
    requestAnimationFrame(frame);
  }

  setScene(scene) {
    this.scene = scene;
    this.picture.width = scene.width;
    this.picture.height = scene.height;
    // shares the scene's pixels: no copy is made when the scene changes
    this.image = new ImageData(scene.pixels, scene.width, scene.height);
    this.coralScene = null;
    this.tank = null;
    this.corals = null;
    this.lamp = null;
    this.pan = new Pan(0);
    this.layout = null;
    this.fit();
  }
  // (main.js calls setScene for another tank only; a reconnect to the same tank keeps the
  // scene, and with it the view's place and the lamp.)

  // Refits when the device pixel ratio changes without the window's size changing (the
  // window moved to another screen): a media query on the current ratio stops matching.
  watchRatio() {
    const query = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
    const changed = () => {
      this.fit();
      this.watchRatio();
    };
    query.addEventListener("change", changed, { once: true });
  }

  // The colour of each lamp channel (R, G, B per channel, as scene.js's lampColours gives
  // them), or null for no lamp.
  setLamp(colours) {
    if (same(colours, this.lamp)) return;
    this.lamp = colours;
    this.dirty = true;
  }

  // Draws the coral scene's picture (of the scene set last) in place of the scene's, from
  // `tank` and `corals` (corals.js: Corals). Null goes back to the scene's own picture.
  setCoralScene(coralScene, tank, corals) {
    if (!this.scene) return;
    this.coralScene = coralScene;
    this.tank = coralScene ? tank : null;
    this.corals = coralScene ? corals : null;
    const pixels = coralScene ? coralScene.pixels : this.scene.pixels;
    this.image = new ImageData(pixels, this.scene.width, this.scene.height);
    this.draw();
  }

  // The pictures changed: they are on the screen with the next animation frame.
  draw() {
    if (!this.image) return;
    this.pictureChanged = true;
  }

  // Puts the picture on the off-screen canvas when it changed, or on every frame while the
  // corals move; `ms` is the animation frame's time (the clock of performance.now).
  putPicture(ms) {
    if (!this.image) return;
    const moving = this.coralScene !== null && (this.corals.moving || this.coralScene.moving);
    if (!this.pictureChanged && !moving) return;
    if (this.coralScene) this.coralScene.draw(this.tank, this.corals, ms);
    this.pictureCtx.putImageData(this.image, 0, 0);
    this.pictureChanged = false;
    this.dirty = true;
  }

  // Size the canvas and place the tank for the window as it is now.
  fit() {
    if (!this.scene) return;
    // (at a ratio that is not whole the rounding below can be one device pixel off the
    // window's true size; a ResizeObserver's devicePixelContentBoxSize would give it exactly)
    const dpr = window.devicePixelRatio || 1;
    const first = this.layout === null;
    const w = Math.max(1, Math.round(window.innerWidth * dpr));
    const h = Math.max(1, Math.round(window.innerHeight * dpr));
    this.dpr = dpr;
    this.layout = fit(window.innerWidth, window.innerHeight, this.scene.width, dpr, this.scene.height);
    if (first) this.pan = new Pan(this.layout.maxPan);
    else this.pan.resize(this.layout.maxPan);
    // setting a canvas's size clears it, also to the same size
    if (this.canvas.width !== w) this.canvas.width = w;
    if (this.canvas.height !== h) this.canvas.height = h;
    this.canvas.style.width = w / dpr + "px";
    this.canvas.style.height = h / dpr + "px";
    this.canvas.classList.toggle("pannable", this.layout.maxPan > 0);
    this.dirty = true;
    if (this.onPlace) this.onPlace(this.place());
  }

  // Where the shown part of the tank lies in the window, CSS pixels; null before the first fit.
  place() {
    if (!this.layout) return null;
    const { tankLeft, tankTop, viewW, scale } = this.layout;
    return {
      left: tankLeft / this.dpr,
      top: tankTop / this.dpr,
      width: (viewW * scale) / this.dpr,
      height: (this.scene.height * scale) / this.dpr,
    };
  }

  // The tank's art pixel under a point of the window (CSS pixels): `{ x, y }` from the tank's
  // left end and its top, or null outside the tank.
  artAt(clientX, clientY) {
    if (!this.layout) return null;
    const { scale, tankLeft, tankTop, viewW } = this.layout;
    const ax = Math.floor((clientX * this.dpr - tankLeft) / scale);
    const ay = Math.floor((clientY * this.dpr - tankTop) / scale);
    if (ax < 0 || ax >= viewW || ay < 0 || ay >= this.scene.height) return null;
    return { x: ax + this.pan.offset, y: ay };
  }

  // The tank's cell under a point of the window (CSS pixels): `{ x, y, tankW }` in cells, or
  // null outside the tank.
  cellAt(clientX, clientY) {
    const art = this.artAt(clientX, clientY);
    if (!art) return null;
    const cp = this.scene.cellPx;
    return { x: Math.floor(art.x / cp), y: Math.floor(art.y / cp), tankW: this.scene.cellsWide };
  }

  // One animation frame at `ms` (milliseconds, as requestAnimationFrame gives them): the
  // drift moves on, and the canvas is painted if anything on it changed.
  tick(ms) {
    const dt = this.lastMs === null ? 0 : Math.min((ms - this.lastMs) / 1000, LONGEST_TICK_S);
    this.lastMs = ms;
    if (!this.layout) return;
    this.putPicture(ms);
    // (the lens holds the drift: what it shows stays under the pointer)
    if (!this.driftHeld && !this.placing) this.pan.tick(dt);
    if (this.dirty || this.pan.offset !== this.paintedOffset) this.paint();
  }

  paint() {
    const { scale, tankTop, above, below, lampH, viewW, tankLeft } = this.layout;
    const ctx = this.ctx;
    const offset = this.pan.offset;
    const began = performance.now();
    const shownW = viewW * scale;
    const tankH = this.scene.height * scale;
    // the room
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, this.canvas.width, this.canvas.height);
    // the lamp
    let segments = 0;
    if (lampH > 0 && this.lamp) {
      segments = this.lamp.length / 3;
      const tankW = this.scene.width;
      for (let c = 0; c < segments; c++) {
        // the segment's art pixels along the tank, cut to what is shown
        const from = Math.max(Math.round((c * tankW) / segments), offset);
        const to = Math.min(Math.round(((c + 1) * tankW) / segments), offset + viewW);
        if (to <= from) continue;
        ctx.fillStyle = rgb(this.lamp, 3 * c);
        ctx.fillRect(tankLeft + (from - offset) * scale, tankTop - lampH, (to - from) * scale, lampH);
      }
    }
    // the tank; the context forgets this setting whenever the canvas is resized
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(this.picture, offset, 0, viewW, this.scene.height, tankLeft, tankTop, shownW, tankH);
    // the cabinet
    if (below > 0) {
      ctx.fillStyle = rgb(CABINET_FRONT, 0);
      ctx.fillRect(tankLeft, tankTop + tankH, shownW, below);
    }
    this.dirty = false;
    this.paintedOffset = offset;
    Object.assign(this.canvas.dataset, {
      scale, pan: offset, viewW, tankLeft, tankTop, above, below, lampH, lamp: segments,
      // how long this redraw took, milliseconds
      paintMs: (performance.now() - began).toFixed(2),
    });
  }

  // A drag with a mouse, a pen or a finger moves the view along the tank (pointer events
  // cover all three; `touch-action: none` in style.css keeps the browser from scrolling).
  listenForDrags() {
    const c = this.canvas;
    let pointer = null;
    let lastX = 0;
    c.addEventListener("pointerdown", (e) => {
      if (pointer !== null || !e.isPrimary || e.button !== 0 || !this.layout) return;
      pointer = e.pointerId;
      lastX = e.clientX;
      c.setPointerCapture(pointer);
      c.classList.add("dragging");
      // the drift stands still from the moment the tank is touched until it is let go, and
      // for DRAG_PAUSE_S after (fit.js)
      this.pan.hold();
    });
    c.addEventListener("pointermove", (e) => {
      if (e.pointerId !== pointer) return;
      // CSS pixels to art pixels
      this.pan.drag(((e.clientX - lastX) * this.dpr) / this.layout.scale);
      lastX = e.clientX;
    });
    const end = (e) => {
      if (e.pointerId !== pointer) return;
      pointer = null;
      c.classList.remove("dragging");
      this.pan.release();
    };
    c.addEventListener("pointerup", end);
    c.addEventListener("pointercancel", end);
    // the capture can end without either (the browser takes the pointer away)
    c.addEventListener("lostpointercapture", end);
  }
}

function rgb(bytes, at) {
  return `rgb(${bytes[at]}, ${bytes[at + 1]}, ${bytes[at + 2]})`;
}

function same(a, b) {
  if (a === b) return true;
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
