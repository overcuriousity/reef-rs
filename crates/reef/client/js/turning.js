// Turning an animal's sprite to what it stands on (pure: no DOM). A sprite is `{ w, h, px, ax, ay }`:
// palette indices (0 clear) row by row, and the anchor, which is drawn at the animal's place.

export function mirrored(s) {
  const px = new Uint8Array(s.w * s.h);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) px[y * s.w + x] = s.px[y * s.w + (s.w - 1 - x)];
  return { ...s, px, ax: s.w - 1 - s.ax };
}

// `s` turned `k` quarter turns clockwise on the screen (y down): one turn brings its bottom
// row to its left edge.
export function quarterTurned(s, k) {
  let out = s;
  for (let t = 0; t < ((k % 4) + 4) % 4; t++) {
    const { w, h } = out;
    const px = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[x * h + (h - 1 - y)] = out.px[y * w + x];
    out = { ...out, w: h, h: w, px, ax: h - 1 - out.ay, ay: out.ax };
  }
  return out;
}

// The quarter turns that bring a side view's feet (its bottom) toward `foot`.
const TURNS = { "0,1": 0, "-1,0": 1, "0,-1": 2, "1,0": 3 };
// Where the side view's forward (+x) points on the screen after each number of turns.
const FORWARD = [[1, 0], [0, 1], [-1, 0], [0, -1]];

// `right`, a side view facing right (+x) with its feet below, turned to put its feet toward `foot`
// (`[0, 1]` below, `[-1, 0]` a wall to its left, `[1, 0]` to its right, `[0, -1]` an overhang above;
// animalplace.js footOf) and facing the way it goes along it, by its heading in radians.
export function standing(right, headingRad, foot = [0, 1]) {
  const k = TURNS[`${foot[0]},${foot[1]}`] ?? 0;
  const [fx, fy] = FORWARD[k];
  const back = Math.cos(headingRad) * fx + Math.sin(headingRad) * fy < -1e-9;
  return quarterTurned(back ? mirrored(right) : right, k);
}
