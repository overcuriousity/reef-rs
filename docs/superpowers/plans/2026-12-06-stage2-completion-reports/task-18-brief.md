### Task 18: The night lift

**Files:**
- Create: `crates/reef/client/js/night.js`, `night.test.mjs`
- Modify: `scene.js`, `coralscene.js` (both light through one function), `palette.js`

**Interfaces:**
- Produces:
  ```js
  export const NIGHT_BELOW = 0.05;   // lamp light (share of full, luminance) below which the lift begins
  export const NIGHT_FLOOR = 0.10;   // lit sand's brightness at no light, share of full scale
  export const NIGHT_DESATURATE = 0.55;
  export const NIGHT_TINT = [0.62, 0.78, 1.0];   // the floor's colour, linear RGB
  // weight 0 by day, 1 at no light, smooth between
  export function nightWeight(lampShare);
  // linear RGB of a surface: `lit` from the converter, `reflect` its reflectance in linear RGB under white, `shade` its body's factor
  export function lifted(lit, reflect, shade, weight, out);
  ```
  `lifted` = `lit` + weight × `NIGHT_FLOOR` × `NIGHT_TINT` × grey(`reflect`) mixed `NIGHT_DESATURATE` toward grey × `shade`, and `lit` itself is mixed toward its grey by weight × `NIGHT_DESATURATE`. `lampShare` comes from the frame's lamp levels; the light picture's `light_gain` is divided out before the converter.

- [ ] **Step 1: Failing tests**: `by_day_nothing_changes` (weight 0: `lifted` returns `lit` bit for bit); `at_no_light_lit_sand_is_a_tenth` (within 0.02); `a_full_moon_is_lighter_than_a_new_moon`; `the_change_is_gradual` (`nightWeight` continuous and monotone from `NIGHT_BELOW` to 0); `shapes_stay_readable_at_new_moon` (a shaded rock's brightest and darkest pixel differ by at least 3 of 255); `nothing_is_bright_at_new_moon` (no channel above 80 of 255); `a_dim_light_picture_shows_no_bands` (moonlight bytes with `light_gain` 50: at least 20 distinct brightness levels down a lit column); `all_zero_and_all_one_pictures_do_not_divide_by_zero`.
- [ ] **Step 2: Run, implement, run**; expect PASS. Update the master spec's section 10 sentence "no automatic exposure, so night is dark". Commit.

