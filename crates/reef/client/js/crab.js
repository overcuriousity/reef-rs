// The rubble crab, a small xanthid, drawn as pixel art (pure: no DOM). A grown one is 12 mm
// across (animals/crab/species.toml), 8 art pixels of 1.5 mm without its legs, a young one 4.
// On rock and sand it is seen from the front, facing the viewer, as crabs sit; it walks
// sideways, so its body stays level and only its legs tell the way. On the rock's front face it
// is seen from above, its long side along its way. While it hunts or nips its claws are raised;
// a crab soft after a moult is pale; a brooding female shows her eggs under her shell.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the other animals' are (coralscene.js) and hazed by its depth. The look follows
// photographs of small Leptodius; a display choice, to be judged by the owner in a browser
// (framework design, section 10).

// Reflectance linear in wavelength from `a` at 400 nm to `b` at 700 nm, at the 16 band centres.
const ramp = (a, b) => Array.from({ length: 16 }, (_, k) => a + ((b - a) * (k + 0.5)) / 16);

// The palette: index 0 is clear.
export const SHELL = 1;
export const MARK = 2;
export const LEG = 3;
export const CLAW = 4;
export const EYE = 5;
export const EGGS = 6;
export const PALE = 7;
export const CRAB_REFLECTANCE = [
  null,
  ramp(0.1, 0.46), // the shell, ochre brown
  ramp(0.05, 0.2), // its darker marks
  ramp(0.12, 0.36), // the legs, banded brown
  ramp(0.05, 0.1), // the claws, their fingers nearly black as in most xanthids
  ramp(0.5, 0.6), // the eyes, a pale glint
  ramp(0.06, 0.62), // the eggs, orange
  ramp(0.5, 0.74), // a soft crab's shell, pale cream
];

const INDEX = { ".": 0, S: SHELL, M: MARK, L: LEG, C: CLAW, E: EYE, O: EGGS };

// Rows of the pictures: walking to the right (+x). `O` is drawn as eggs under a brooding female
// and as `S` otherwise.
const SIDE = {
  grown: [
    "....E..E....",
    "..SSSSSSSS..",
    ".LSMSSSSMSL.",
    "LCCSOOOOSCCL",
    "L.L.L..L.LL.",
  ],
  raised: [
    "CC..E..E..CC",
    ".CSSSSSSSSC.",
    ".LSMSSSSMSL.",
    "L..SOOOOS..L",
    "L.L.L..L.LL.",
  ],
  young: [".E..E.", "CSSSSC", "L.LLL."],
  youngRaised: ["CE..EC", ".SSSS.", "L.LLL."],
};
const ABOVE = {
  grown: [
    "..CC.EE.CC..",
    ".LCSSSSSSCL.",
    "L.SSMSSMSS.L",
    ".LSSSSSSSSL.",
    "L..SOOOOS..L",
  ],
  raised: [
    "CC...EE...CC",
    ".CSSSSSSSSC.",
    "L.SSMSSMSS.L",
    ".LSSSSSSSSL.",
    "L..SOOOOS..L",
  ],
  young: ["C.EE.C", "LSSSSL", "L.SS.L"],
  youngRaised: ["C.EE.C", "CSSSSC", "LLSSLL"],
};

function pixels(rows, soft, brood) {
  const w = rows[0].length, h = rows.length;
  const px = Uint8Array.from(rows.join(""), (ch) => {
    const p = ch === "O" && !brood ? SHELL : INDEX[ch];
    return soft && (p === SHELL || p === LEG) ? (p === SHELL ? PALE : LEG) : p;
  });
  return { w, h, px, ax: w >> 1, ay: h - 1 };
}

const mirrored = (s) => {
  const px = new Uint8Array(s.px.length);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) px[y * s.w + s.w - 1 - x] = s.px[y * s.w + x];
  return { ...s, px, ax: s.w - 1 - s.ax };
};

// A quarter turn clockwise on the screen.
const turned = (s) => {
  const px = new Uint8Array(s.px.length);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) px[x * s.h + s.h - 1 - y] = s.px[y * s.w + x];
  return { w: s.h, h: s.w, px, ax: s.h - 1 - s.ay, ay: s.ax };
};

const made = new Map();

// The crab's sprite: `view` "side" or "above"; its heading in radians (0 along +x, y down);
// whether it is `young`, `soft`, carries a `brood`; what it is `doing` (animals.js DOING).
// `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row, and the anchor, which is drawn at
// the crab's place: its feet from the side, its middle from above.
export function crabSprite({ headingRad = 0, young = false, doing = "", soft = false, brood = false, view = "side" } = {}) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  const raised = doing === "hunt" || doing === "nip";
  const above = view === "above";
  const left = Math.cos(h) < -1e-9;
  const upright = above && Math.abs(Math.sin(h)) > Math.abs(Math.cos(h));
  const key = `${above}${young}${raised}${soft}${brood}${left}${upright}`;
  let s = made.get(key);
  if (!s) {
    const rows = (above ? ABOVE : SIDE)[young ? (raised ? "youngRaised" : "young") : raised ? "raised" : "grown"];
    s = pixels(rows, soft, brood && !young);
    if (above) s.ay = s.h >> 1;
    if (upright) s = turned(s);
    else if (left) s = mirrored(s);
    made.set(key, s);
  }
  return s;
}
