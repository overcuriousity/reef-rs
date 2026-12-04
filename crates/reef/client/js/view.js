// The canvas: the scene drawn at the largest whole number of screen pixels per art pixel that
// fits the window's height, centred, on a black page. The canvas holds the scene at one canvas
// pixel per art pixel; the browser enlarges it (`image-rendering: pixelated`, style.css) by a
// whole number of device pixels, and the canvas is placed on whole device pixels, so no pixel
// is ever smoothed. (Task 4 replaces the fitting.)

export class View {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.scene = null;
    this.image = null;
    window.addEventListener("resize", () => this.fit());
  }

  setScene(scene) {
    this.scene = scene;
    this.canvas.width = scene.width;
    this.canvas.height = scene.height;
    // shares the scene's pixels: no copy is made when the scene changes
    this.image = new ImageData(scene.pixels, scene.width, scene.height);
    this.fit();
  }

  // Size and place the canvas for the window as it is now.
  fit() {
    if (!this.scene) return;
    const dpr = window.devicePixelRatio || 1;
    const screenH = Math.round(window.innerHeight * dpr);
    const screenW = Math.round(window.innerWidth * dpr);
    // device pixels per art pixel
    const k = Math.max(1, Math.floor(screenH / this.scene.height));
    const w = this.scene.width * k;
    const h = this.scene.height * k;
    const s = this.canvas.style;
    s.width = w / dpr + "px";
    s.height = h / dpr + "px";
    s.left = Math.floor((screenW - w) / 2) / dpr + "px";
    s.top = Math.floor((screenH - h) / 2) / dpr + "px";
  }

  draw() {
    if (this.image) this.ctx.putImageData(this.image, 0, 0);
  }
}
