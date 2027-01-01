// Display constants: what the view needs to turn the simulated light into screen colour.
// Each has its value, unit and source. They are display values, not simulation parameters;
// changes are logged in docs/params-changelog.md under "Display". Data only, no code.
//
// Bands: 16 of 20 nm from 380 to 700 nm, band b spanning 380 + 20 b to 400 + 20 b nm
// (centres 390 to 690 nm), the bands of the simulation and of the wire.

// CIE 1931 2° standard observer colour matching functions x̄, ȳ, z̄, each averaged over the
// 16 bands (dimensionless; ȳ = 1 at 555 nm). Each value is the trapezoid mean of the 5 nm
// table over its band: (f(a)/2 + f(a+5) + f(a+10) + f(a+15) + f(a+20)/2) / 4 for the band
// from a to a + 20 nm. Source: the CIE 1931 2° table at 5 nm as transcribed from CVRL
// (cvrl.ioo.ucl.ac.uk, "Older CIE Standards") in the Python packages colour-science 0.4.7
// (colour/colorimetry/datasets/cmfs.py, "CIE 1931 2 Degree Standard Observer") and luxpy
// (luxpy/data/cmfs/ciexyz_1931_2.dat); both were read on 2026-12-04 and agree exactly at
// every 5 nm row from 380 to 700 nm. The CIE's own file could not be fetched (no network
// access to cie.co.at or cvrl.org). client-tests/colour.test.mjs holds those 65 rows and
// recomputes these means. Band sums × 20 nm: x̄ 106.69, ȳ 106.80, z̄ 106.84 nm.
export const CMF = {
  x: [
    0.005492, 0.0546688, 0.267125, 0.330625, 0.195445, 0.0387325, 0.0187213, 0.169421,
    0.436912, 0.7596, 1.01271, 0.986231, 0.646719, 0.29235, 0.0945088, 0.0251261,
  ],
  y: [
    0.000154625, 0.001557, 0.01231, 0.039325, 0.0942475, 0.216732, 0.50875, 0.850513,
    0.987438, 0.944625, 0.754675, 0.50425, 0.27025, 0.1112, 0.034695, 0.009101,
  ],
  z: [
    0.02599, 0.261406, 1.31099, 1.75174, 1.27468, 0.494289, 0.164331, 0.0446313,
    0.01, 0.00235625, 0.00118125, 0.00041875, 7.125e-5, 5e-6, 0, 0,
  ],
};

// CIE XYZ (Y = 1 for D65 white) to linear sRGB, rows R, G, B (dimensionless). Source:
// IEC 61966-2-1:1999, the 4-decimal matrix as given in colour-science 0.4.7
// (colour/models/rgb/datasets/srgb.py, MATRIX_XYZ_TO_sRGB, which cites the standard); read
// there on 2026-12-04, the standard itself was not opened. A test checks that it maps D65
// white (x 0.3127, y 0.3290) to 1, 1, 1 within 0.2%.
export const XYZ_TO_SRGB = [
  [3.2406, -1.5372, -0.4986],
  [-0.9689, 1.8758, 0.0415],
  [0.0557, -0.204, 1.057],
];

// Diffuse reflectance per band, 0 to 1 (fraction of incident light returned), of the
// surfaces drawn in the tank. No measured spectrum could be read: Hochberg, Atkinson &
// Andréfouët 2003 (Remote Sens. Environ. 85:159) and other measured reef substrate spectra
// were found by search, but neither the papers nor their data files could be opened from
// here (2026-12-04). All three are therefore ASSUMPTIONS, taken from the brief of stage 1's
// plan for the browser view (Task 2; the plan is in git history), to be replaced by measured
// values:
// - rock: bare carbonate rock, linear in wavelength from 0.25 at 400 nm to 0.45 at 700 nm,
//   evaluated at the band centres (0.25 + 0.20 (λ - 400) / 300).
// - sand: carbonate sand, linear from 0.35 at 400 nm to 0.60 at 700 nm, at the band centres
//   (0.35 + 0.25 (λ - 400) / 300).
// - backWall: a black back pane, 0.03 in every band. The view draws it under the unshadowed
//   light of the cell's row times the light's `scatter` share (hello; 0.30 in the reference
//   tank), as a face lit from the side (scene.js), so it shows at 0.009 of that light.
export const REFLECTANCE = {
  rock: [
    0.2433, 0.2567, 0.27, 0.2833, 0.2967, 0.31, 0.3233, 0.3367,
    0.35, 0.3633, 0.3767, 0.39, 0.4033, 0.4167, 0.43, 0.4433,
  ],
  sand: [
    0.3417, 0.3583, 0.375, 0.3917, 0.4083, 0.425, 0.4417, 0.4583,
    0.475, 0.4917, 0.5083, 0.525, 0.5417, 0.5583, 0.575, 0.5917,
  ],
  backWall: [
    0.03, 0.03, 0.03, 0.03, 0.03, 0.03, 0.03, 0.03,
    0.03, 0.03, 0.03, 0.03, 0.03, 0.03, 0.03, 0.03,
  ],
  // copepod: a Tisbe, pale and translucent with an orange tinge (assumption, 2026-12-08, to be
  // checked against photographs: harpacticoids often carry carotenoids), paler than the rock so
  // that one pixel reads as a fleck on it: linear from 0.45 at 400 nm to 0.80 at 700 nm, at the
  // band centres (0.45 + 0.35 (λ - 400) / 300).
  copepod: [
    0.4383, 0.4617, 0.4850, 0.5083, 0.5317, 0.5550, 0.5783, 0.6017,
    0.6250, 0.6483, 0.6717, 0.6950, 0.7183, 0.7417, 0.7650, 0.7883,
  ],  // larva: a drifting egg or larva of a snail, pale cream: flat 0.75 from 400 to 700 nm
  // (display choice, design 2026-12-10-copepod-pools, section 5).
  larva: new Array(16).fill(0.75),
};

// The opacity a copepod's one art pixel is drawn at over what lies beneath: a Tisbe is about
// 0.85 mm long against a 1.5 mm art pixel, about a third of its area (display choice, design
// 2026-12-10-copepod-pools, section 5).
export const COPEPOD_ALPHA = 0.35;

// Exposure (dimensionless): the largest linear sRGB channel, as a fraction of full scale, of
// a perfect white surface (reflectance 1) under the full lamp at the water surface
// (`band_full_umol` in hello: the tank's lamp with every channel full at its GREATEST strength,
// 2000 µmol/m²/s, whatever its strength now), after the eye's adaptation to the lamp
// (ADAPTATION, below). Fixed, so night is dark, and a stronger or weaker lamp (the Lamp
// panel's strength) shows brighter or darker; no exposure follows the light. A perfect white
// under the full lamp clips (colour.js step 8 bends it toward white).
// Source: display choice. 2.2 was exposed for lit sand at the bed's surface under the full
// lamp at noon when the reference was the lamp itself (0.85 of full scale); 4.4 gives that
// picture with the reference at twice the default lamp (1000). The owner found that picture
// too dark (2026-12-08: "raise the exposure as you like"); at 8.0 the tank under the default
// lamp at noon is clearly lit and nothing in it clips (screenshots compared at 4.4, 6 and 8).
// 12 since the highlight shoulder (2026-12-13; screenshots compared at 8, 12 and 16 against
// photographs of reef tanks under blue-white lamps): sand at the bed under the default lamp at
// noon reaches the shoulder and looks bright, the brightest rock and corals near the surface
// wash a little toward white, as in such photographs.
export const EXPOSURE = 12.0;

// Largest relative change of reflectance between the art pixels of one cell (dimensionless),
// the grain of rock and sand. Source: assumption (the plan's value; a display choice).
export const GRAIN = 0.12;

// The texture of bare rock (scene.js: rockFactor), on top of the grain; since stage 2's Task 15
// used for the front layer's rock only (coralscene.js), the scene's rock has its body's surface. All three are
// dimensionless. Source: display choice: bare carbonate rock is not a homogeneous surface; the
// simulation holds one rock material. They scale the rock's reflectance only, so the texture
// darkens with the light like everything else and is black at night; sand keeps its grain only.
// - ROCK_TEXTURE: the largest relative change of reflectance from a variation that is
//   coherent over several art pixels (two value noises, about 6 and 20 art pixels wide, each
//   giving half of it).
// - ROCK_PIT: the further drop of reflectance (as a share) in the pits, the places where the
//   coarse noise (0 to 1) is below ROCK_PIT_BELOW.
// - ROCK_PIT_BELOW: that threshold; about a quarter of the rock's area lies below it.
export const ROCK_TEXTURE = 0.25;
export const ROCK_PIT = 0.35;
export const ROCK_PIT_BELOW = 0.35;

// The rock's form and shade (rockform.js; visual overhaul design, 6.1). Source: display choices.
// - ROCK_SHADE_WINDOW: the cells over which the rock's shade averages 1, so the simulated light
//   of its cells survives at their scale and the form only spreads it within a cell or two.
// - ROCK_STEPS: the levels the shade is drawn in, dithered between neighbours (the pixel-art
//   finish); ROCK_DITHER: false draws the shade smooth, to compare.
// - ROCK_KEY: the key light's direction (x right, y down, z toward the viewer; normalised where
//   used): from above, a little from the front and the left.
// - ROCK_AO_RADIUS_CELLS: how far around a pixel the height occludes it.
// - ROCK_WRAP: the share of the key's light a face turned away from it still gets.
// - ROCK_PORES: the share of the rock's surface in pores.
export const ROCK_SHADE_WINDOW = 3;
export const ROCK_STEPS = 6;
export const ROCK_DITHER = true;
export const ROCK_KEY = [-0.35, -0.8, 0.5];
export const ROCK_AO_RADIUS_CELLS = 2;
export const ROCK_WRAP = 0.25;
export const ROCK_PORES = 0.05;

// The rock's cast shadow on the bed (sandform.js; visual overhaul design, 6.2). Source: display
// choices. CAST_SHADOW: the share of the light the bed loses where every ray to the key is
// blocked; CAST_SPREAD: how far the rays spread around the key (the penumbra).
export const CAST_SHADOW = 0.4;
export const CAST_SPREAD = 0.15;

// The bed's top and the sand at the glass (sandform.js; visual overhaul design, 6.3). Source:
// display choices.
// - SAND_RIPPLE_MM: the ripples' crests apart; SAND_RIPPLE: how much lighter or darker their
//   faces are; SAND_STEPS: the levels they are drawn in, dithered.
// - SAND_TINTS: the grains' lightness factors (lighter and darker aragonite; no other hue);
//   SAND_DARK_GRAIN, SAND_FLECK: the shares of dark grains and of light shell flecks.
// - LIP_HIGHLIGHT, LIP_SHADE: the top's edge at the glass, the light caught by the grains there
//   and the thin shade on the top just behind it.
export const SAND_RIPPLE_MM = 18;
export const SAND_RIPPLE = 0.18;
export const SAND_STEPS = 4;
export const SAND_TINTS = [0.86, 0.94, 1, 1, 1.06, 1.12];
export const SAND_DARK_GRAIN = 0.03;
export const SAND_FLECK = 0.004;
export const LIP_HIGHLIGHT = 1.2;
export const LIP_SHADE = 0.8;

// Where the rock meets the sand (scene.js). Source: display choices, after what games do at the
// seam between a placed object and the ground; dimensionless or in art pixels (1.5 mm).
// - CONTACT_SHADOW: the share of the light the sand loses right beside the rock and the rock right
//   above the sand (ambient occlusion: the corner between them sees less of the water), falling
//   off as (1 − distance / CONTACT_PX)² and with the sand's depth from the rock's, to nothing
//   CONTACT_DEPTH away (0 front glass, 1 back wall).
// - SAND_BLEND_PX: the height of the band at the rock's foot where sand lies in the rock's low
//   places: at the foot the sand reaches the rock's relief everywhere, SAND_BLEND_PX above it
//   nowhere; SAND_BLEND_SOFT: how soft the sand's edge is, as a share of the relief's range.
export const CONTACT_SHADOW = 0.35;
export const CONTACT_PX = 4;
export const CONTACT_DEPTH = 0.2;
export const SAND_BLEND_PX = 8;
export const SAND_BLEND_SOFT = 0.12;

// The tank's depth in the picture (scene.js; master spec, section 10). All
// dimensionless, display choices, picture only.
// - HAZE: a thing at depth d (0 at the front glass, 1 at the back wall) is drawn mixed toward
//   the back pane's colour of its picture row by HAZE × d. Source: the brief of the plan's
//   Task 15 (the design's "a haze made from the back pane's simulated colour").
// - SHAFTS: the strength of the light rays (shafts.js) in linear screen colour at the full lamp; they
//   follow the lamp's level and are none when it is off. Source: the brief of Task 15 (0.08 for
//   broad bands); 0.12 for the thin flickering rays (2026-12-08), set by eye; 0.05 since the
//   owner found them too prominent (2026-12-08): in clear tank water the streaks are faint.
// - SIDE_GLASS: how many times the back pane's light the side glass shows, so that the box
//   reads. Source: display choice.
// - SURFACE_SHOWS: the share of the top row's unshadowed light, per band, the underside of the
//   water surface shows (the light band at the top). Source: display choice.
// - WATER_VEIL: the water's own light: the lamp's light that the water and its fine particles
//   scatter back toward the eye along the view through the tank, as a reflectance added to the
//   back pane's (scene.js), so the open water and the haze show it. Path radiance over a path D
//   is about b × D of the light around it for b × D small (b the scattering coefficient):
//   filtered tank water taken as b ≈ 0.1 /m (assumption: between the clearest ocean water, about
//   0.03 /m, and clear coastal water; Mobley, "Light and Water", 1994, ch. 3) over D 0.4 m
//   gives about 0.04. Then the colour of that light after the water's absorption over the path
//   to the back and back to the eye (WATER_ABSORPTION). Until 2026-12-13 the water showed only
//   the black back pane, so a lit tank looked like a night scene beside photographs of real
//   tanks.
// - CUT_SHOWS: the share of its row's unshadowed light the sand against the front glass gets:
//   light comes down to it through the water in front of the bed's top and along the pane.
//   Source: display choice, set against photographs of reef tanks, where the sand behind the
//   front glass is about as bright as the bed's top. (Until 2026-12-13 the light's scattered
//   share, 0.30, which drew that band dark slate under a full lamp.)
export const HAZE = 0.25;
export const CUT_SHOWS = 0.7;
export const WATER_VEIL = 0.04;
// The absorption of pure water per band (390 to 690 nm in 20 nm steps), per m: the simulation's
// `light.water_abs` (params/default.toml), band means of Pope & Fry 1997 (Appl. Opt. 36:8710).
export const WATER_ABSORPTION = [
  0.00884, 0.00498, 0.00511, 0.00862, 0.01083, 0.01566, 0.03203, 0.04377,
  0.05554, 0.07184, 0.14166, 0.26074, 0.29349, 0.35055, 0.44031, 0.52694,
];
// Step 8 of colour.js: linear channels up to this share of full scale are shown unchanged;
// above it they bend smoothly toward full scale, each channel on its own, so the brightest
// surfaces wash toward white (as in photographs of reef tanks: lit sand looks almost white
// under a blue lamp). Source: display choice; the shape is the shoulder of a camera's or film's
// response (Reinhard et al. 2002, "Photographic tone reproduction for digital images"). Until
// 2026-12-13 a colour above full scale was divided by its largest channel, which kept it fully
// saturated, so lit sand stayed a deep lilac.
export const HIGHLIGHT_KNEE = 0.6;
export const SHAFTS = 0.05;
export const SIDE_GLASS = 1.5;
export const SURFACE_SHOWS = 0.3;

// The cone matrix of the eye's adaptation (dimensionless): CIE XYZ to the responses of the
// long, middle and short cones (L, M, S), the Hunt-Pointer-Estevez cones normalised to the
// equal-energy white, in which the adaptation to a light's colour is a gain per cone (von
// Kries). Source: CIECAM02's Hunt-Pointer-Estevez matrix (Moroney et al., 2002; Fairchild,
// "Color Appearance Models"), quoted from memory, not opened; its rows sum to 1, so the
// equal-energy white gives equal responses. (Until 2026-12-07 the Bradford matrix, whose
// "sharpened" middle cone answers deep blue light with a strongly negative response: adapted
// to the blue reef lamp it doubled the green, and daylight showed green.)
export const CONES = [
  [0.38971, 0.68898, -0.07868],
  [-0.22981, 1.1834, 0.04641],
  [0, 0, 1],
];
// D65 white, CIE XYZ with Y = 1 (x = 0.3127, y = 0.3290; IEC 61966-2-1): the white the eye
// is adapted toward, the white of the sRGB screen.
export const D65_WHITE = [0.3127 / 0.329, 1, (1 - 0.3127 - 0.329) / 0.329];

// Degree of adaptation (share, 0 to 1) of the eye to the full lamp: 0 shows the lamp's light
// as a colorimeter would (the full lamp on white as blue as it is), 1 makes the full lamp on
// white neutral. Per cone (CONES), gain = D · white_D65 / white_lamp + (1 − D), fixed to the
// FULL lamp, so dawn, dusk and moonlight still shift the colour. Source: decided by the owner
// 2026-12-08 ("color value 0.7 it is now"): at 0.5 rock, sand and corals shared one lilac cast
// and the corals did not stand out; the keeper is rewarded with the corals' own colours while
// the water stays blue. (History: 0.7 first, an assumption from CIECAM02's degree of
// adaptation, 0.8 to 0.9 for an average surround, lowered for nearly monochromatic blue light;
// then 0.5, set against a photograph of a real tank under blue-heavy lamps.)
export const ADAPTATION = 0.7;

// The largest gain (dimensionless) the adaptation may give one cone, for a lamp whose white
// has almost no response in that cone (a lamp of one narrow channel). Source: a display
// choice, a guard only; the reef lamp's gains lie far below it.
export const ADAPTATION_GAIN_CAP = 8;

// The cabinet's front below the tank: sRGB bytes R, G, B (0 to 255), a flat, almost black
// neutral grey. With the room's black, the only colour on the page that is not computed from
// the simulation's light: no lamp of the simulation lights the cabinet. Dark enough to stay
// below the tank's own picture at night, light enough to be told from the room on a good
// screen. Source: display choice.
export const CABINET_FRONT = [12, 12, 13];

// Corals: how the page moves them. Display choices, not simulation values.

// Time over which a value from the stream is eased to the next one, ms: one step of tank time
// (10 s) on live pace of real time.
export const EASE_MS = 10000;

// A colony's current (m/s, the sign dropped) from which it leans slightly, and strongly.
// Source: display choice; the stream's colony currents run from 0 to a few cm/s in a calm
// tank and to 0.3 m/s or more in a strong one.
export const LEAN_SLIGHT_M_S = 0.05;
export const LEAN_STRONG_M_S = 0.2;

// The share of the time a polyp shows the next weaker lean strip than the current gives
// (0 to 1): its flutter. Source: display choice.
export const FLUTTER_SHARE = 0.25;

// How fast flutter goes: cycles a second for each m/s of current. Source: display choice.
export const FLUTTER_HZ_PER_M_S = 4;

// Beats a minute of a pulsing xenia whose pulse is 1; fewer in proportion to its pulse.
// Source: Kremien et al. 2013 (PNAS 110:8978, read 2026-12-07): one beat every 1.6 s in
// Heteroxenia fuscescens, about 37 a minute; Tilstra et al. 2023 (PLoS ONE 18:e0294470, read
// 2026-12-07): 37 to 41 beats a minute in control Xenia umbellata.
export const XENIA_BEATS_PER_MIN = 36;

// How a xenia's polyps beat as its pulse (0 to 1) varies; the mean beats a minute stay
// XENIA_BEATS_PER_MIN × pulse throughout. Display choices, set to show the simulated pulse:
// - XENIA_REST_MOST: the share of a polyp's beats it rests through, held open, as the pulse
//   goes to 0 (none at pulse 1, in proportion between): a colony pulsing weakly pauses more,
//   each polyp on its own.
// - XENIA_RATE_SPREAD: each polyp beats this share faster or slower than the colony's rate
//   (seeded per polyp), so the polyps of a crown drift in and out of step and the crown never
//   shows the same picture twice.
// How far a polyp closes in a beat is the square root of the pulse (motion.js closeDepth): a
// full fist at pulse 1, a shallow flutter at a weak pulse, open and still at 0.
export const XENIA_REST_MOST = 0.6;
export const XENIA_RATE_SPREAD = 0.06;

// Corals: how the page colours their tissue (coralscene.js). Display choices, not simulation
// values; both dimensionless. Per art pixel, with s = sym / 255 (the patch's symbionts as a
// share of the species' full density) and p = pigment / 255 (their chlorophyll share), the
// tissue's reflectance is
// lerp(skeleton, host, HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) × s), then, band by band,
// times swatch^(SYMBIONT_OPTICAL_DEPTH × s × p): `host` is the transmission through the form's
// pigments, `skeleton` bare carbonate (plain white for xenia), `swatch` the symbiont swatch.
// - HOST_OVER_SKELETON: how much of the host's colour a patch without symbionts still shows
//   over its skeleton (a bleached patch is mostly the white skeleton seen through the tissue).
// - SYMBIONT_OPTICAL_DEPTH: the swatch's optical depth at full density and chlorophyll. Unlike
//   a linear blend with white, attenuation keeps the swatch's spectral identity as chlorophyll
//   falls. Calibrated against the brown portrait and the day-79 tank's noon spectra.
// Source: display choice, set by eye against the sprite brief's "healthy is brownish over its
// own colour, pale shows the host colour, bleached is white over the skeleton".
// - SYMBIONT_DEPTH_MAX: the most that optical depth reaches: 1 shows the swatch itself (the
//   brown portrait it was taken from) at full density and chlorophyll. Until 2026-12-13 it went
//   up to 2, the swatch squared, and shaded colonies full of chlorophyll were drawn at 1 to 12%
//   reflectance, near black: orange and purple Montipora came out dark brown.
// - HOST_PASSES: how often the light passes the host's pigments on its way to the eye: into the
//   tissue to the skeleton and back out. The simulation counts one pass, the light reaching the
//   symbionts (body.rs). Until 2026-12-13 one pass, so the pink form barely differed from the
//   brown one.
export const HOST_OVER_SKELETON = 0.35;
export const SYMBIONT_OPTICAL_DEPTH = 2.0;
export const SYMBIONT_DEPTH_MAX = 1.0;
export const HOST_PASSES = 2;

// Corals: how the page draws their moving parts (coralscene.js). Display choices, not
// simulation values.
// - BUD_BELOW: a xenia stalk's crown shows closed buds (the bud strip) in place of pulsing
//   polyps while its polyps are out less than this (0 to 1, the mean `ext` of the stalk's top
//   row of patches).
// - STALK_LEAN_SLIGHT, STALK_LEAN_STRONG: how far a xenia stalk leans with the current, art
//   pixels sideways per pixel of its height, at its top (rows below in proportion, coral
//   rows shifted by whole pixels), where the polyps show the slight and the strong lean strip.
// Source: display choice, not yet checked in a browser; BUD_BELOW from the brief.
export const BUD_BELOW = 0.3;
export const STALK_LEAN_SLIGHT = 0.1;
export const STALK_LEAN_STRONG = 0.25;

// Motes: the small things drifting in the water (motes.js). Display choices, not simulation
// values.
// - MOTES_PER_MOL_C_M3: motes per mol C per m3 of open water, for flakes (the `pom_c`
//   reading) and for drifting cells (`drift_c`) alike: floor(reading x this), no floor above
//   zero, so clear water has none (0.01 mol C/m3 of particles shows 40 flakes in the whole
//   tank).
// - MOTES_MOST: the most motes of each kind, however much the water holds.
// - MOTE_PX_PER_M: art pixels a mote moves per metre the water moves (one art pixel is
//   1.5 mm); a mote is carried by the flow picture's vector of its cell and has no motion of
//   its own.
// Source: display choice, set by eye for a tank that reads clear to cloudy.
export const MOTES_PER_MOL_C_M3 = 4000;
export const MOTES_MOST = 400;
// Larva motes: motes per drifting egg or larva per m3 of open water (the `larvae_n` reading):
// one female's fertilised spawning, about 75,000 larvae in 0.2 m3, shows 75; at most
// LARVA_MOTES_MOST. Display choices (design 2026-12-10-copepod-pools, section 5).
export const MOTES_PER_LARVA_M3 = 2e-4;
export const LARVA_MOTES_MOST = 200;
export const MOTE_PX_PER_M = 1 / 0.0015;

// The sand face against the front glass (sandform.js faceGrain): grains FACE_GRAIN_PX art pixels
// across (the glass is the nearest surface, so they are larger than on the top), a linear loss of
// FACE_DARKEN from the lip to the bottom (less light reaches down through the sand at the glass),
// and faint vertical streaks of FACE_STREAK. Display choices; they only darken.
export const FACE_GRAIN_PX = 2;
export const FACE_DARKEN = 0.25;
export const FACE_STREAK = 0.06;

// The rock's form in detail (rockform.js). Source: display choices.
// How far toward the viewer a height of 1 stands, in cells: with the height reaching 1 at
// ROCK_EASE_CELLS from the outline, the outline's faces turn about 60° from the viewer. Display choice.
export const ROCK_RELIEF_CELLS = 2.5;
// The distance from the outline at which the eased height reaches 1, cells. Display choice.
export const ROCK_EASE_CELLS = 2.5;
// The noise: lumps of about ROCK_LUMP_CELLS cells (amplitude ROCK_LUMP), fine relief of about ROCK_FINE_CELLS
// (amplitude ROCK_FINE), the lumps' coordinates warped by up to ROCK_WARP_CELLS. Display choices.
export const ROCK_LUMP_CELLS = 3;
export const ROCK_LUMP = 0.35;
export const ROCK_FINE_CELLS = 0.6;
export const ROCK_FINE = 0.035;
export const ROCK_WARP_CELLS = 1.2;
// The thickness term: the mask blurred twice over ROCK_THICK_CELLS; a thin part's height is
// 1 − ROCK_THICK of a thick part's. Display choices.
export const ROCK_THICK_CELLS = 2;
export const ROCK_THICK = 0.6;
// No pixel's shade is below ROCK_SHADE_FLOOR, before the finish: an underside stays readable.
export const ROCK_SHADE_FLOOR = 0.35;
// Pores: on a lattice of ROCK_PORE_PX art pixels, a share ROCK_PORES of the places hold a pit up to
// ROCK_PORE_MAX_PX across, ROCK_PORE_DEPTH deep, none within ROCK_PORE_EDGE_PX of the outline. Display choices.
export const ROCK_PORE_PX = 4;
export const ROCK_PORE_MAX_PX = 2;
export const ROCK_PORE_DEPTH = 0.12;
export const ROCK_PORE_EDGE_PX = 1.5;
// How strongly the surroundings' horizon darkens a pixel (0 to 1). Display choice.
export const ROCK_AO_STRENGTH = 1;
// The self-shadow: looked for up to ROCK_SHADOW_CELLS toward the key; a pixel fully in it keeps
// 1 − ROCK_SHADOW of its light; the shadow's edge is ROCK_SHADOW_SOFT height units soft. Display choices.
export const ROCK_SHADOW_CELLS = 2;
export const ROCK_SHADOW = 0.45;
export const ROCK_SHADOW_SOFT = 0.12;
// The rim: the last ROCK_RIM_PX art pixels at the outline lose up to ROCK_RIM of their light, and up to
// ROCK_RIM_AWAY more on the side facing away from the key. Display choices.
export const ROCK_RIM_PX = 1.5;
export const ROCK_RIM = 0.3;
export const ROCK_RIM_AWAY = 0.25;

// The bed (sandform.js, scene.js). Source: display choices.
// - CAST_SOFT_PX: the cast shadow's softening radius, art pixels (applied twice).
// - SAND_MOUND_PX, SAND_MOUND: the bed's low mounds, about SAND_MOUND_PX art pixels across, their
//   slope worth SAND_MOUND of the ripples' shade.
// - SAND_DARK, SAND_FLECK_LIGHT: the lightness of a dark grain and of a shell fleck.
// - BED_BACK_FROM, BED_BACK_FADE: behind the rock layer (from BED_BACK_FROM of the depth to the
//   back wall) the bed passes back, BED_BACK_FADE of the way, to the widely smoothed light: the
//   back layer's floor is bare in the simulation, and the slice's sand light swept back through
//   the depth drew wedges toward the eye's point.
export const CAST_SOFT_PX = 3;
export const SAND_MOUND_PX = 70;
export const SAND_MOUND = 0.35;
export const SAND_DARK = 0.6;
export const SAND_FLECK_LIGHT = 1.3;
export const BED_BACK_FROM = 0.7;
export const BED_BACK_FADE = 0.6;

// How much higher the bed's top is drawn at the back wall than at the front glass, art pixels
// (1.5 mm): the sand rises toward the back, as a keeper banks it (the owner, 2026-12-08: "the
// sand should slope towards the back visually, all layers also following it"). Picture only:
// the simulation's bed is as high at every depth, and the cut at the front glass shows its
// height; behind the glass the top rises with the depth share, BED_RISE_PX × d. A display
// choice: 24 mm over the reference tank's 65 cm.
export const BED_RISE_PX = 16;

// Animals spread in depth (animalplace.js). The owner, 2026-12-09: "copepods within the same
// z-layer could (visually) just be dispersed evenly among this z-layer"; every moving animal is
// drawn at a depth of its own inside its layer's share. Display choices, not simulation values.
// - ANIMAL_BANDS: the depth shares an animal of the rock, front and back layer is spread over,
//   inside the layers' shares of the depth (reef-core config: front 0 to 0.30, rock 0.30 to
//   0.80, back 0.80 to 1) and kept off their borders, so that an animal never looks to stand in
//   the wrong layer.
// - ANIMAL_RIM_IN_PX: how far onto the rock's rounded shoulder an animal on the rock layer's
//   outline is drawn, art pixels (1.5 mm): the simulation puts it in the water cell beside the
//   rock, the picture puts it on the rock's edge, up to this far in.
export const ANIMAL_BANDS = [[0.32, 0.78], [0.02, 0.28], [0.82, 0.98]];
export const ANIMAL_RIM_IN_PX = 3;

// Animals moving between two animals pictures (animalmotion.js). The owner, 2026-12-09: "the
// movement should ... look like in a real reef tank". The simulation moves an animal once a
// step (10 s of tank time); the picture spreads that way over the step by the species' gait.
// Display choices, not simulation values.
// - ANIMAL_GAIT: per species. Harpacticoid copepods such as Tisbe move in short darts with
//   pauses between and flick away in one jump when disturbed ("dart": `darts` the fewest and
//   most darts a step, each `dart_ms` long; a way longer than `flick_fine` fine cells is one
//   jump); a snail such as the trochus glides at an even pace ("glide").
// - ANIMAL_GAIT_DEFAULT: a species without its own gait glides.
// - ANIMAL_SNAP_STEPS: a picture more steps after the last than this (fast forward), or not
//   after it (rollback), shows every animal at its new place at once: its path over many steps
//   is not known well enough to draw.
// - ANIMAL_STEP_MS: the first guess of the wall time between two steps, ms (a step at normal
//   speed is 10 s); the guess then follows the pictures as they come.
export const ANIMAL_GAIT = { tisbe: { kind: "dart", darts: [2, 5], dart_ms: 140, flick_fine: 3 }, trochus: { kind: "glide" } };
export const ANIMAL_GAIT_DEFAULT = { kind: "glide" };
export const ANIMAL_SNAP_STEPS = 3;
export const ANIMAL_STEP_MS = 10000;

// The holes in the rock (holes.js), as factors on the rock's light. Display choices.
// - HOLE_DARK: inside, under the upper lip; HOLE_FLOOR: on its floor at the lower lip; a
//   hole of HOLE_NARROW_MM is a pit instead, lit as HOLE_PIT says at its upper and its lower edge; the two blend
//   up to HOLE_WIDE_MM.
// - HOLE_LIP: how much lighter the lower lip and darker the upper one is.
// - HOLE_ROUGH: how far the mouth's edge wanders from an oval, a share of its size.
// - HOLE_CRACK: how many times wider than high a hole is where it begins to look like a crack and where it is one;
//   HOLE_CRACK_BEND: how far a crack winds up and down, a share of half its height; HOLE_RAGGED_PX: how far
//   its edge is broken in and out, pixels.
// - HOLE_ANIMAL: the light on a fish in its hole; a crab on the floor has the light that falls in there.
export const HOLE_DARK = 0.1;
export const HOLE_FLOOR = 0.65;
export const HOLE_PIT = [0.28, 0.95];
export const HOLE_NARROW_MM = 6;
export const HOLE_WIDE_MM = 16;
export const HOLE_LIP = 0.3;
export const HOLE_ROUGH = 0.13;
export const HOLE_CRACK = [1.35, 1.9];
export const HOLE_CRACK_BEND = 0.45;
export const HOLE_RAGGED_PX = 1.3;
export const HOLE_ANIMAL = 0.95;
