// The canvas: the whole window in device pixels, and on it, in this order, the room, the lamp
// above the tank, the glass rim and the cabinet below (surround.js), then the tank.
//
// The canvas's backing store is the window in DEVICE pixels (CSS pixels times the device pixel
// ratio, whole or not), so one art pixel is drawn as `scale` × `scale` device pixels with
// `scale` a whole number (fit.js) and smoothing off, and lands on whole device pixels: no
// pixel is ever smoothed or stretched. `image-rendering: pixelated` (style.css) covers the
// case where the browser's own mapping of the canvas to the screen is not one to one.
//
// - The tank: the scene's picture, or once a coral scene is set (coralscene.js) its picture,
//   the scene's with the corals and the front layer over it (one canvas pixel per art pixel,
//   kept off screen), the part from the pan's offsets on. A tank longer than the screen
//   drifts by (fit.js: Pan) and is dragged with a mouse, pen or finger; a shorter one stands
//   in the middle of the room. The mouse wheel zooms in whole steps from the fitted size to
//   ZOOM_MAX times it, about the pointer; zoomed, the picture is dragged along and up and
//   down, and the drift stands still (as it does while placing and while a layer is shown).
//   The picture's frame is the tank's front glass (projection.js): `artAt` gives places in
//   the picture, and whoever needs a cell turns them into one with `unproject` at the depth
//   of the layer meant. Over the picture lies the overlay (`overlay`; ghost.js): the frag
//   being placed and the selected colony's outline.
//   On the tank as drawn, picture only: the viewer's brightness (`setBrightness`), the light
//   shafts swaying from the surface (shafts.js) and the clouds' shadows drifting along
//   (clouds.js), both on the browser's clock and hidden while a layer is shown.
// - The surroundings (surround.js: drawSurround): the lamp's fixture hanging above the tank
//   where there is room for it (fit: `lampH`), its glow in the mix of the channels' colours
//   at the simulation's lamp levels (`setLamp`; dark while the lamp's channels are not yet
//   known), the glass rim, and the cabinet in the height below the tank (fit: `below`). They
//   move with the tank.
//
// The layout as drawn is written to the canvas's `data-` attributes (`scale`, `zoom`, `pan`,
// `panY`, `viewW`, `viewH`, `tankLeft`, `tankTop`, `above`, `below`, `lampH`, `lamp`: 1 when
// the fixture was drawn, else 0; `paintMs`: how long the last redraw took):
// the browser test reads them.
//
// The canvas is painted only when something on it changed (the drift counts), from
// requestAnimationFrame, which a hidden tab does not get. While the tank holds a living
// colony (Corals: `moving`) or motes in the water (CoralScene: `moving`) the coral scene
// draws its picture anew on every animation frame, since its polyps, stalks and motes move
// on the browser's clock; otherwise only when the pictures changed.

import { CLOUD_STEP_PX, cloudRow, cloudStrength } from "./clouds.js";
import { SHAFTS } from "./palette.js";
import { SHAFT_STEP_PX, shaftBands, shaftField, shaftPixels } from "./shafts.js";
import { fit, Pan, wheelSteps, wholeZoom } from "./fit.js";
import { drawSurround } from "./surround.js";

// The longest time one animation frame may stand for, seconds: a tab that was hidden does
// not jump along the tank when it is shown again.
const LONGEST_TICK_S = 1;
// While clouds pass (clouds.js) or the light shafts sway (shafts.js) the canvas is painted
// anew this often, milliseconds: they move about an art pixel in that time.
const CLOUD_EVERY_MS = 100;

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
    // the lamp channels' colours at full level and their levels (surround.js: `{ colours,
    // levels }`), or null
    this.lamp = null;
    this.layout = null;
    this.dpr = 1;
    this.pan = new Pan(0);
    // something other than the pan's offset changed since the last paint
    this.dirty = false;
    this.paintedOffset = -1;
    this.paintedOffsetY = -1;
    this.lastMs = null;
    // told where the tank lies after every fit: `{ left, top, width, height }` of what is
    // shown of it, in CSS pixels (the page's text over the tank is placed by it)
    this.onPlace = null;
    // the drift stands still while this is set (a layer is shown); a drag still pans
    this.driftHeld = false;
    // the shop holds the drift too, while a frag is being placed (a layer shown sets `driftHeld`)
    this.placing = false;
    // the wheel's turn not yet made into a step of zoom, CSS pixels (fit.js: wheelSteps)
    this.wheelRest = 0;
    // What is drawn over the tank's picture and is not part of it (ghost.js: the frag being
    // placed, the selected colony's outline): a function giving a list of images `{ left,
    // top, w, h, rgba }` in the picture's art pixels (nulls are skipped), asked whenever the
    // picture is put on the off-screen canvas; whoever changes what it gives calls `draw`.
    this.overlay = null;
    this.overCanvas = document.createElement("canvas");
    this.overCtx = this.overCanvas.getContext("2d");
    // the clouds passing the sun (clouds.js): one row of samples along the tank, laid over
    // the tank multiplying; none for whoever asks the browser for reduced motion
    this.cloudCanvas = document.createElement("canvas");
    this.cloudCtx = this.cloudCanvas.getContext("2d");
    this.cloudImage = null;
    this.cloudMs = -Infinity;
    // the light shafts (shafts.js): a coarse grid over the tank, laid over it with `screen`
    this.shaftCanvas = document.createElement("canvas");
    this.shaftCtx = this.shaftCanvas.getContext("2d");
    this.shaftImage = null;
    this.shaftField = null;
    this.shaftBands = null;
    // how much brighter than simulated this viewer wants the tank drawn (1 to 3): picture only
    this.brightness = 1;
    this.cloudsOn = !(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    window.addEventListener("resize", () => this.fit());
    this.watchRatio();
    this.listenForDrags();
    this.listenForWheel();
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
    const samples = Math.ceil(scene.width / CLOUD_STEP_PX);
    this.cloudCanvas.width = samples;
    this.cloudCanvas.height = 1;
    this.cloudImage = new ImageData(samples, 1);
    const sw = Math.ceil(scene.width / SHAFT_STEP_PX);
    const sh = Math.ceil(scene.height / SHAFT_STEP_PX);
    this.shaftCanvas.width = sw;
    this.shaftCanvas.height = sh;
    this.shaftImage = new ImageData(sw, sh);
    this.shaftField = new Float32Array(sw * sh);
    this.shaftBands = shaftBands(scene.seed | 0, scene.width);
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

  // The colour of each lamp channel at its full level (R, G, B per channel, as scene.js's
  // lampColours gives them for levels of 1) and the channels' `levels` now (0 to 1, a frame's
  // `lamp`); null colours for a lamp not yet known.
  setLamp(colours, levels) {
    const was = this.lamp;
    if (was ? same(colours, was.colours) && same(levels, was.levels) : !colours) return;
    this.lamp = colours ? { colours, levels } : null;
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
    if (this.overlay) for (const over of this.overlay()) if (over) this.drawOver(over);
    this.pictureChanged = false;
    this.dirty = true;
  }

  // One image of the overlay over the picture, by its alpha (putImageData would replace the
  // picture's pixels; drawImage lays it over them).
  drawOver({ left, top, w, h, rgba }) {
    if (!(w > 0 && h > 0)) return;
    // (setting the size clears the canvas)
    this.overCanvas.width = w;
    this.overCanvas.height = h;
    this.overCtx.putImageData(new ImageData(rgba, w, h), 0, 0);
    this.pictureCtx.drawImage(this.overCanvas, left, top);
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
    const zoom = first ? 1 : this.pan.zoom;
    this.layout = fit(window.innerWidth, window.innerHeight, this.scene.width, dpr, this.scene.height, zoom);
    if (first) this.pan = new Pan(this.layout.maxPan);
    else this.pan.resize(this.layout.maxPan, this.layout.maxPanY);
    // setting a canvas's size clears it, also to the same size
    if (this.canvas.width !== w) this.canvas.width = w;
    if (this.canvas.height !== h) this.canvas.height = h;
    this.canvas.style.width = w / dpr + "px";
    this.canvas.style.height = h / dpr + "px";
    this.placed();
  }

  // The layout or the zoom changed: the canvas is painted anew and the page's text over the
  // tank is placed again.
  placed() {
    this.canvas.classList.toggle("pannable", this.layout.maxPan > 0 || this.layout.maxPanY > 0);
    this.dirty = true;
    if (this.onPlace) this.onPlace(this.place());
  }

  // Zooms to `zoom` (made whole, 1 to ZOOM_MAX) about the point of the window (CSS pixels)
  // `clientX`, `clientY`: the picture's art pixel under it stays there as far as the tank's
  // ends allow. A point outside the tank zooms about the middle of what is shown.
  zoomTo(zoom, clientX, clientY) {
    if (!this.layout) return;
    const z = wholeZoom(zoom);
    if (z === this.pan.zoom) return;
    const was = this.layout;
    let [sx, sy] = [clientX * this.dpr, clientY * this.dpr];
    if (!this.artAt(clientX, clientY)) {
      sx = was.tankLeft + (was.viewW * was.scale) / 2;
      sy = Math.max(0, was.tankTop) + (Math.min(was.viewH * was.scale, this.canvas.height) / 2);
    }
    const ax = (sx - was.tankLeft) / was.scale + this.pan.offset;
    const ay = (sy - was.tankTop) / was.scale + this.pan.offsetY;
    const next = fit(window.innerWidth, window.innerHeight, this.scene.width, this.dpr, this.scene.height, z);
    this.layout = next;
    const fromLeft = (sx - next.tankLeft) / next.scale;
    const fromTop = (sy - next.tankTop) / next.scale;
    this.pan.zoomAt(z, ax, ay, fromLeft, fromTop, next.maxPan, next.maxPanY);
    this.placed();
  }

  // Where the shown part of the tank lies in the window, CSS pixels; null before the first fit.
  place() {
    if (!this.layout) return null;
    const { tankLeft, tankTop, viewW, viewH, scale } = this.layout;
    return {
      left: tankLeft / this.dpr,
      top: tankTop / this.dpr,
      width: (viewW * scale) / this.dpr,
      height: (viewH * scale) / this.dpr,
    };
  }

  // The picture's art pixel under a point of the window (CSS pixels): `{ x, y }` from the
  // frame's left and top edges (the front glass's: at depth 0 these are the tank's own art
  // pixels; projection.js: `unproject` gives them at another depth), not rounded, or null
  // outside what is shown of the tank.
  artAt(clientX, clientY) {
    if (!this.layout) return null;
    const { scale, tankLeft, tankTop, viewW, viewH } = this.layout;
    const ax = (clientX * this.dpr - tankLeft) / scale;
    const ay = (clientY * this.dpr - tankTop) / scale;
    if (!(ax >= 0 && ax < viewW && ay >= 0 && ay < viewH)) return null;
    return { x: ax + this.pan.offset, y: ay + this.pan.offsetY };
  }

  // The tank's cell at the front glass under a point of the window (CSS pixels): `{ x, y,
  // tankW }` in cells, or null outside the tank.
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
    // passing clouds and swaying shafts move on
    if (this.cloudsOn && (this.cloudStrength() > 0 || this.shaftAmount() > 0) && ms - this.cloudMs >= CLOUD_EVERY_MS) {
      this.cloudMs = ms;
      this.dirty = true;
    }
    // (a layer shown holds the drift: what is read stays in place)
    if (!this.driftHeld && !this.placing) this.pan.tick(dt);
    if (this.dirty || this.pan.offset !== this.paintedOffset || this.pan.offsetY !== this.paintedOffsetY) this.paint();
  }

  paint() {
    const { scale, zoom, tankTop, above, below, lampH, viewW, viewH, tankLeft } = this.layout;
    const { width, height } = this.canvas;
    const ctx = this.ctx;
    const offset = this.pan.offset;
    const offsetY = this.pan.offsetY;
    const began = performance.now();
    const shownW = viewW * scale;
    const tankH = viewH * scale;
    // the room, the lamp, the rim, the cabinet
    const tank = { tankW: this.scene.width, tankH: this.scene.height };
    const lamp = drawSurround(ctx, { ...this.layout, ...tank, width, height, offset, offsetY }, this.lamp) ? 1 : 0;
    // the tank; the context forgets this setting whenever the canvas is resized
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(this.picture, offset, offsetY, viewW, viewH, tankLeft, tankTop, shownW, tankH);
    this.paintBrighter(offset, offsetY, viewW, viewH, tankLeft, tankTop, shownW, tankH);
    this.paintShafts(offset, offsetY, viewW, viewH, tankLeft, tankTop, shownW, tankH);
    this.paintClouds(offset, viewW, tankLeft, tankTop, shownW, tankH);
    this.dirty = false;
    this.paintedOffset = offset;
    this.paintedOffsetY = offsetY;
    Object.assign(this.canvas.dataset, {
      scale, zoom, pan: offset, panY: offsetY, viewW, viewH, tankLeft, tankTop, above, below, lampH, lamp,
      // how long this redraw took, milliseconds
      paintMs: (performance.now() - began).toFixed(2),
    });
  }

  // The viewer's own brightness (1 to 3): what this browser shows, never sent to the tank.
  setBrightness(b) {
    const v = Math.min(3, Math.max(1, Number(b) || 1));
    if (v === this.brightness) return;
    this.brightness = v;
    this.dirty = true;
  }

  // Brightens the tank as drawn by the viewer's brightness: the picture added onto itself
  // (`lighter`) at the strength the brightness asks beyond 1, so every colour is scaled by it
  // and clips at white.
  paintBrighter(offset, offsetY, viewW, viewH, left, top, w, h) {
    let more = this.brightness - 1;
    if (more <= 0) return;
    const ctx = this.ctx;
    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    ctx.imageSmoothingEnabled = false;
    while (more > 1e-6) {
      ctx.globalAlpha = Math.min(1, more);
      ctx.drawImage(this.picture, offset, offsetY, viewW, viewH, left, top, w, h);
      more -= 1;
    }
    ctx.restore();
  }

  // How strongly clouds show now (clouds.js: cloudStrength of the lamp's brightest channel),
  // 0 while they are off, the lamp unknown, or a layer is shown.
  cloudStrength() {
    if (!this.cloudsOn || !this.cloudImage || !this.lamp || !this.lamp.levels || this.driftHeld) return 0;
    return cloudStrength(Math.max(0, ...this.lamp.levels));
  }

  // How strong the light shafts are now in linear colour (SHAFTS × the lamp's level), 0 while
  // the lamp is off, no scene is set, or a layer is shown.
  shaftAmount() {
    if (!this.shaftImage || this.driftHeld) return 0;
    return SHAFTS * (this.scene.lampLevel || 0);
  }

  // Lays the light shafts over the tank as drawn, at the browser's time (standing still for
  // whoever asks for reduced motion), stretched smoothly, with `screen`.
  paintShafts(offset, offsetY, viewW, viewH, left, top, w, h) {
    const amount = this.shaftAmount();
    if (amount <= 0) return;
    const t = this.cloudsOn && Number.isFinite(this.cloudMs) ? this.cloudMs / 1000 : 0;
    const sw = this.shaftCanvas.width;
    const sh = this.shaftCanvas.height;
    shaftField(this.shaftField, sw, sh, this.scene.height, this.shaftBands, t, this.scene.seed | 0);
    shaftPixels(this.shaftImage.data, this.shaftField, amount, this.scene.lampLin || [1, 1, 1]);
    this.shaftCtx.putImageData(this.shaftImage, 0, 0);
    const ctx = this.ctx;
    ctx.save();
    ctx.globalCompositeOperation = "screen";
    ctx.imageSmoothingEnabled = true;
    const st = SHAFT_STEP_PX;
    ctx.drawImage(this.shaftCanvas, offset / st, offsetY / st, viewW / st, viewH / st, left, top, w, h);
    ctx.restore();
  }

  // Lays the clouds over the tank as drawn: the row of samples for now, stretched smoothly over
  // the part of the tank shown, multiplying its colours.
  paintClouds(offset, viewW, left, top, w, h) {
    const strength = this.cloudStrength();
    if (strength <= 0) return;
    const samples = this.cloudCanvas.width;
    cloudRow(this.cloudImage.data, samples, this.cloudMs / 1000, this.scene.seed | 0, strength);
    this.cloudCtx.putImageData(this.cloudImage, 0, 0);
    const ctx = this.ctx;
    ctx.save();
    ctx.globalCompositeOperation = "multiply";
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(this.cloudCanvas, offset / CLOUD_STEP_PX, 0, viewW / CLOUD_STEP_PX, 1, left, top, w, h);
    ctx.restore();
  }

  // A turn of the mouse wheel over the tank zooms in or out by whole steps about the pointer
  // (fit.js: wheelSteps); the page does not scroll.
  listenForWheel() {
    this.canvas.addEventListener("wheel", (e) => {
      if (!this.layout) return;
      e.preventDefault();
      let steps;
      [steps, this.wheelRest] = wheelSteps(this.wheelRest, e.deltaY, e.deltaMode);
      if (steps !== 0) this.zoomTo(this.pan.zoom + steps, e.clientX, e.clientY);
    }, { passive: false });
  }

  // A drag with a mouse, a pen or a finger moves the view along the tank, and when zoomed up
  // and down (pointer events cover all three; `touch-action: none` in style.css keeps the
  // browser from scrolling).
  listenForDrags() {
    const c = this.canvas;
    let pointer = null;
    let lastX = 0;
    let lastY = 0;
    c.addEventListener("pointerdown", (e) => {
      if (pointer !== null || !e.isPrimary || e.button !== 0 || !this.layout) return;
      pointer = e.pointerId;
      lastX = e.clientX;
      lastY = e.clientY;
      c.setPointerCapture(pointer);
      c.classList.add("dragging");
      // the drift stands still from the moment the tank is touched until it is let go, and
      // for DRAG_PAUSE_S after (fit.js)
      this.pan.hold();
    });
    c.addEventListener("pointermove", (e) => {
      if (e.pointerId !== pointer) return;
      // CSS pixels to art pixels
      const perArtPx = this.dpr / this.layout.scale;
      this.pan.drag((e.clientX - lastX) * perArtPx, (e.clientY - lastY) * perArtPx);
      lastX = e.clientX;
      lastY = e.clientY;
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

function same(a, b) {
  if (a === b) return true;
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
