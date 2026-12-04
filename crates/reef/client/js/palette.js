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
// here (2026-12-04). All three are therefore ASSUMPTIONS, taken from the brief of the
// implementation plan (docs/superpowers/plans/2026-12-04-stage1-plan3-browser-view.md,
// Task 2), to be replaced by measured values:
// - rock: bare carbonate rock, linear in wavelength from 0.25 at 400 nm to 0.45 at 700 nm,
//   evaluated at the band centres (0.25 + 0.20 (λ - 400) / 300).
// - sand: carbonate sand, linear from 0.35 at 400 nm to 0.60 at 700 nm, at the band centres
//   (0.35 + 0.25 (λ - 400) / 300).
// - backWall: a black back pane, 0.06 in every band.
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
    0.06, 0.06, 0.06, 0.06, 0.06, 0.06, 0.06, 0.06,
    0.06, 0.06, 0.06, 0.06, 0.06, 0.06, 0.06, 0.06,
  ],
};

// Exposure (dimensionless): the largest linear sRGB channel, as a fraction of full scale, of
// a perfect white surface (reflectance 1) under the full lamp at the water surface
// (`band_full_umol` in hello): at 1 the full lamp on white just reaches full scale in its
// brightest channel. No white balance, so the picture is as blue as the lamp. Fixed, so
// night is dark. Source: the controller's ruling of 2026-12-04 on plan 3 Task 2 (a design
// choice, not a measurement); it replaced "luminance Y = 1", under which the blue reef lamp
// was 7.9 times full scale in blue and rock, sand and white came out nearly alike.
export const EXPOSURE = 1.0;

// Largest relative change of reflectance between the art pixels of one cell (dimensionless),
// the grain of rock and sand. Source: assumption (the plan's value; a display choice).
export const GRAIN = 0.12;
