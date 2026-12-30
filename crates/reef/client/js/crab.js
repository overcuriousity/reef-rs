// The rubble crab, a small xanthid (Chlorodiella nigra), drawn as pixel art (pure: no DOM). A
// grown one is 12 mm across (animals/crab/species.toml), 8 art pixels of 1.5 mm without its legs
// and claws, a young one 4. On rock and sand it is seen from the front, facing the viewer, as crabs
// sit, turned to the pane or ledge it holds on to; it walks sideways, so its body stays level with
// the ground and only its legs tell the way. On the rock's
// front face it is seen from above, its long side along its way. While it hunts or nips its claws
// are raised and open; a crab soft after a moult is pale; a brooding female shows her eggs under
// her shell.
//
// Its colours are reflectances in the 16 bands of the light picture, lit by the light at its
// place as the other animals' are (coralscene.js) and hazed by its depth. The shell is smooth and
// about 5 to 8 in its sides, the claws' fingers black (Bishop Museum, Cook Islands Biodiversity,
// read 2026-12-29), the legs hairy; that its shell is dark brown is an assumption after its name. A
// display choice, to be judged by the owner in a browser (framework design, section 10).

import { mirrored, quarterTurned, standing } from "./turning.js";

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
export const LIT = 8;
export const PALE_LIT = 9;
export const FINGER = 10;
export const FOOT = 11;
export const CRAB_REFLECTANCE = [
  null,
  ramp(0.05, 0.18), // the shell, dark brown
  ramp(0.02, 0.07), // its grooves and the shade under its brow
  ramp(0.07, 0.24), // the legs, brown
  ramp(0.05, 0.28), // the claws' palms, a warmer brown
  ramp(0.6, 0.7), // the eyes, a pale glint
  ramp(0.06, 0.62), // the eggs, orange
  ramp(0.42, 0.66), // a soft crab's shell, pale cream
  ramp(0.08, 0.3), // the shell's crown, where the light falls
  ramp(0.6, 0.82), // the same of a soft crab
  ramp(0.02, 0.04), // the claws' fingers, black
  ramp(0.18, 0.4), // the legs' last joints, pale with hairs
];

const INDEX = {
  ".": 0, S: SHELL, M: MARK, L: LEG, C: CLAW, E: EYE, O: EGGS, H: LIT, F: FINGER, l: FOOT,
};

// Rows of the pictures: walking to the right (+x). `O` is drawn as eggs under a brooding female
// and as `S` otherwise.
const SIDE = {
  grown: [
    "....E....E....",
    "....HHHHHH....",
    ".LLSHHHHHHSLL.",
    "L.CCMSMMSMCC.L",
    "L.CFFOOOOFFC.L",
    "l..l.L..L.l.l.",
  ],
  raised: [
    "FF..E....E..FF",
    "FCC.HHHHHH.CCF",
    ".CCSHHHHHHSCC.",
    ".LLSMSMMSMSLL.",
    "L..LSOOOOSL..L",
    "l..l.L..L.l.l.",
  ],
  young: [
    "..E..E..",
    ".LSHHSL.",
    "FCMSSMCF",
    "l.L..Ll.",
  ],
  youngRaised: [
    "F.E..E.F",
    "CLSHHSLC",
    ".LMSSML.",
    "l.L..Ll.",
  ],
};
const ABOVE = {
  grown: [
    "...FF....FF...",
    "..CCFE..EFCC..",
    "..CCSHHHHSCC..",
    "l.LSHHSSHHSL.l",
    ".LLSHSMMSHSLL.",
    "..LSSHMMHSSL..",
    ".LL.SOOOOS.LL.",
    "l..l......l.l.",
  ],
  raised: [
    "FF..........FF",
    "FCC..E..E..CCF",
    ".CCCSHHHHSCCC.",
    "l.LSHHSSHHSL.l",
    ".LLSHSMMSHSLL.",
    "..LSSHMMHSSL..",
    ".LL.SOOOOS.LL.",
    "l..l......l.l.",
  ],
  young: [
    ".F.EE.F.",
    "LCSHHSCL",
    ".LSMMSL.",
    "l.L..Ll.",
  ],
  youngRaised: [
    "F..EE..F",
    "CCSHHSCC",
    "LLSMMSLL",
    "l.L..Ll.",
  ],
};

const SOFT = { [SHELL]: PALE, [LIT]: PALE_LIT, [MARK]: LEG };

function pixels(rows, soft, brood) {
  const w = rows[0].length, h = rows.length;
  const px = Uint8Array.from(rows.join(""), (ch) => {
    const p = ch === "O" && !brood ? SHELL : INDEX[ch];
    return soft ? SOFT[p] ?? p : p;
  });
  return { w, h, px, ax: w >> 1, ay: h - 1 };
}

const made = new Map();

// The crab's sprite: `view` "side" or "above"; its heading in radians (0 along +x, y down);
// whether it is `young`, `soft`, carries a `brood`; what it is `doing` (animals.js DOING).
// `foot` the way to what it stands on in the side view (turning.js standing): on a wall or under a
// ledge it is turned to hold on to it.
// `{ w, h, px, ax, ay }`: palette indices (0 clear) row by row, and the anchor, which is drawn at
// the crab's place: its feet from the side, its middle from above.
export function crabSprite({ headingRad = 0, young = false, doing = "", soft = false, brood = false, view = "side", foot = [0, 1] } = {}) {
  const h = Number.isFinite(headingRad) ? headingRad : 0;
  const raised = doing === "hunt" || doing === "nip";
  const above = view === "above";
  const left = Math.cos(h) < -1e-9;
  const upright = above && Math.abs(Math.sin(h)) > Math.abs(Math.cos(h));
  const key = `${above}${young}${raised}${soft}${brood}${left}${upright}${above || foot}${above || Math.sin(h) < -1e-9}`;
  let s = made.get(key);
  if (!s) {
    const rows = (above ? ABOVE : SIDE)[young ? (raised ? "youngRaised" : "young") : raised ? "raised" : "grown"];
    s = pixels(rows, soft, brood && !young);
    if (above) s.ay = s.h >> 1;
    if (!above) s = standing(s, h, foot);
    else if (upright) s = quarterTurned(s, 1);
    else if (left) s = mirrored(s);
    made.set(key, s);
  }
  return s;
}
