# Task 18a report: the night lift, the pure module

Status: DONE_WITH_CONCERNS. The concerns are at the end.

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-aca45f03e2077c51c, branch
`worktree-agent-aca45f03e2077c51c`. I fast-forwarded it to 618c171 before reading anything.

Scope, as the controller set it: only `client/js/night.js` and `client-tests/night.test.mjs`. No
existing file is changed. The wiring into scene.js and coralscene.js, the master spec's section 10
sentence and the changelog entry are left for the second half (Task 18b). This report says how to
wire it.

## What was built

`crates/reef/client/js/night.js`, pure functions and constants:

- `NIGHT_BELOW = 0.05`, `NIGHT_FLOOR = 0.10`, `NIGHT_DESATURATE = 0.55`,
  `NIGHT_TINT = [0.62, 0.78, 1.0]`. These are the brief's values, unchanged.
- `nightWeight(lampShare) -> number`. It is 0 from `NIGHT_BELOW` up, 1 at 0 and below, and a
  smoothstep between. A NaN share gives 0.
- `lifted(lit, reflect, shade, weight, out) -> out`. Linear R, G, B in, linear R, G, B out, and
  `out` may be `lit`. At weight 0 (or anything not above 0) it copies `lit` exactly. Otherwise
  each channel is

  `lit_c + (grey(lit) − lit_c)·w·NIGHT_DESATURATE + w·shade·floor_c·(reflect_c + (grey(reflect) − reflect_c)·NIGHT_DESATURATE)`

  where `floor_c = FLOOR_LINEAR · NIGHT_TINT_c / grey(NIGHT_TINT)` (see concern 1). The weight is
  capped at 1. It allocates nothing.
- Helpers for the wiring:
  - `greyOf(rgb) -> number`: the Rec. 709 luminance of linear R, G, B.
  - `channelLuminances(converter, lights) -> Float64Array`: the luminance of each lamp channel at
    level 1. `lights[c]` is the channel's light at level 1 in light bytes per band, which is what
    scene.js's `channelLight(channel, 1, bandFullUmol, out)` gives. It allocates, so call it once
    per lamp.
  - `lampShare(levels, luminances = null) -> 0..1`: the lamp's light as a share of the full lamp's
    luminance, from a frame's `lamp` levels. Without luminances, or when they are all zero, it is
    the mean level.
  - `nightReflect(converter, reflectance, out?) -> out`: a surface's linear colour under the full
    lamp (every band 255), divided by the luminance of lit sand (`REFLECTANCE.sand`) under the full
    lamp, so lit sand's is 1. With `out` given it allocates nothing after the first call per
    converter (lit sand's scale is cached in a WeakMap). That means a coral pixel can call it.
  - `ungained(bytes, gain, out) -> out`: the light picture as sent, divided by its gain into a
    Float32Array, not rounded. A gain that is not a positive finite number counts as 1.

Numbers with the test converter (flat full lamp, the scene test's bands):

| lamp | lamp share | weight | sand (bytes R,G,B) | rock |
|---|---|---|---|---|
| new moon | 0 | 1 | 23, 26, 29 | 21, 23, 26 |
| full moon (blues at 2 %) | 0.0009 | 0.999 | 25, 27, 37 | 22, 24, 32 |
| all channels at 4 % | 0.040 | 0.104 | 61, 56, 53 | 52, 47, 44 |
| all channels at 5 % | 0.050 | 0 | 68, 62, 58 (as simulated) | 58, 52, 49 |

## How to wire it (for Task 18b)

### Where the lamp share comes from
It comes from the frame's lamp levels (`tank.frame.lamp`), weighted by each channel's luminance.
main.js already holds the channels once `api/equipment` has answered (`shown.lampChannels`), so
compute the luminances when they arrive:

```js
// main.js, once the lamp's channels are known (next to the lamp's glow)
const full = shown.hello.band_full_umol;
const lights = shown.lampChannels.map((ch) => { const a = new Float64Array(16); channelLight(ch, 1, full, a); return a; });
shown.lampLuminances = channelLuminances(shown.scene.converter, lights);
// per frame
const weight = nightWeight(lampShare(tank.frame?.lamp || [], shown.lampLuminances || null));
shown.scene.update(tank.lightSent, tank.films, tank.lightGain, weight);
```

Until the channels are known, `lampShare` falls back to the mean level. With the default moonlight
(blues at 2 %) that is 0.015, so the weight is still 0.78 and the night still lifts.

### scene.js
- **Gain.** It is already divided out as floats: `cellLight[i] = light[i] / gain` in `update`.
  That line may become `ungained(light, gain, this.cellLight)` (the same result plus the guard).
  There is nothing else to do there, and no rounding may come in between.
- **`update(light, films, lightGain = 1, weight = 0)`.** Keep `this.weight` and add it to the
  "nothing changed" check (`seenWeight`).
- **Constructor.** Once per converter, compute the `reflect` of each fixed surface into
  Float64Array(3):
  `this.nightRefl = { back: nightReflect(conv, this.backPane), side: nightReflect(conv, this.sideGlass), surface: nightReflect(conv, this.surface), sand: nightReflect(conv, REFLECTANCE.sand), rock: nightReflect(conv, REFLECTANCE.rock) }`.
  The first three are the scene's own reflectance arrays of those names.
- **`paint()`.** Do it after `lin` is set for the face and before the shafts and
  `linearToBytes(lin, g, …)`:

  ```js
  if (w > 0) {
    const r = f === FACE.back ? nr.back : f === FACE.side ? nr.side : f === FACE.surface ? nr.surface
            : f === FACE.rock ? nr.rock : nr.sand;      // bed and cut are sand
    lifted(lin, r, 1, w, lin);                          // shade 1: g (shade × grain) is applied by linearToBytes
  }
  ```

  At the call site:
  - `lit` is `lin`, the converter's output, or the blend from rowMix/columnMix.
  - `reflect` is the face's material.
  - `shade` is 1, because `g = factor[p]` (shade × grain) multiplies the whole sum afterwards in
    `linearToBytes`. Passing the shade here as well would apply it twice.
  - `weight` is the frame's.

  For rock, this ignores the film's tint on the floor. At night the floor's colour is mostly taken
  out anyway. If the film should show, compute a per-cell `nightReflect(conv, rock×film)` in
  `update` when `w > 0`: 19 k converter calls, about 2 ms.
- **The haze's target must be lifted too.** `update` turns the back pane into `paneBytes` per
  picture row (`rowMix(rowPane…)`, then `linearToBytes`). Add `if (w > 0) lifted(lin, nr.back, 1, w, lin)`
  before that `linearToBytes`. Without it the haze pulls lifted rock and bed toward a black pane.
- The shafts are `SHAFTS × lampLevel` and are near 0 at night. Leave them after the lift.

### coralscene.js
- **`lit(light, refl, shade, glow)`.** This is the one place every coral pixel passes:

  ```js
  lit(light, refl, shade, glow) {
    const conv = this.scene.converter;
    conv.shown(light, refl, this.lin, 0, glow);
    const w = this.scene.weight;
    if (w > 0) lifted(this.lin, nightReflect(conv, refl, this.nightRefl), 1, w, this.lin);   // this.nightRefl = new Float64Array(3)
    linearToBytes(this.lin, shade, this.rgb, 0);         // shade applied here, so 1 above
  }
  ```

  `refl` changes per pixel (tissue, pigments, skeleton), so `nightReflect` runs per pixel at
  night: one more converter pass. The glow (fluorescence) stays in `lit` and is not part of
  `reflect`.
- The front layer's rock and sand (`frontRgb`, made from `scene.rowLight` with
  `REFLECTANCE.rock` and `REFLECTANCE.sand` around line 712) need the same call, with
  `nightReflect` of those two materials.
- **Gain.** `placeLight` divides `scene.seenLight` by `seenGain` as floats, which is right. But
  when `this.lightPicture = tank.light`, the picture is protocol.js's `withoutGain`, which is
  rounded back to bytes 0 to 5 at night and shows as bands. The motes use it too (`moteRgb`,
  `tank.light`). Use `scene.cellLight` (already ungained floats), or
  `ungained(tank.lightSent, tank.lightGain, buf)`, instead of `tank.light`.
- The coral state's own light bytes (picture 4) carry no gain (Task 12, concern 5). At night they
  are 0 to 5, so coral tissue will still band under moonlight until that picture gets a gain. The
  floor itself does not band, because it does not depend on the light.

### Cost per frame
- By day the weight is 0 and `if (w > 0)` skips everything. The cost is one `lampShare` (4
  multiplications) per frame.
- At night `lifted` costs about 2.3 ms for all 864 × 360 = 311 k pixels of the reference picture
  in node after warm-up (7.8 ms on the first call). That is about 8 % on top of today's 28 ms
  `update`.
- Corals add one converter pass per coral pixel at night, through `nightReflect`. That is about as
  much again as their present `shown` call, on coral pixels only.
- The scene redraws only when the light, films, gain or weight change, as before.

## Tests (client-tests/night.test.mjs, 10 tests)

These are the brief's tests that can be written against the pure module. All go through the real
converter (`makeConverter`) with the scene test's bands and a four-channel test lamp (three blues
and a white):
- `the_constants_are_the_briefs`
- `by_day_nothing_changes`: weight 0 returns `lit` bit for bit (`Object.is`), also in place. The
  full lamp gives share 1 and weight 0.
- `at_no_light_lit_sand_is_a_tenth`: the screen brightness (luminance through the sRGB curve) of
  lifted lit sand at new moon is within 0.02 of 0.10. It is blue-grey.
- `a_full_moon_is_lighter_than_a_new_moon`: for sand and rock, by more than 5 % in luminance. Also,
  more lamp light is never darker anywhere from 0 to 1.2 × `NIGHT_BELOW`.
- `the_change_is_gradual`: `nightWeight` is monotone, with no step above 0.001 over 5000 samples,
  1 at 0, 0 at `NIGHT_BELOW`, and continuous at both ends.
- `shapes_stay_readable_at_new_moon`: a rock body from `bodyOf` and `shadeOf` (as the scene shades
  it), lifted at new moon. Its brightest and darkest pixel differ by at least 3 of 255.
- `nothing_is_bright_at_new_moon`: sand, rock, the back wall and a perfect white, at the brightest
  rock shade, under new and full moon. No channel is above 80 of 255.
- `colours_lose_most_of_their_strength_at_night` (extra): the lit part keeps its luminance and is
  mixed exactly `NIGHT_DESATURATE` toward grey at weight 1.
- `a_dim_light_picture_shows_no_bands`, the part that concerns the helpers. It uses a column of 60
  cells of full-moon light (largest band 5 on the old scale) falling with depth, sent with gain
  50:
  - `ungained` gives the bytes over 50 exactly.
  - Through the converter on sand it gives at least 20 distinct brightness levels.
  - The old rounded path (`withoutGain`) gives fewer than 20, which shows that the test can tell
    the two apart.
- `all_zero_and_all_one_pictures_do_not_divide_by_zero`:
  - `ungained` with gains 1, 64, 0, −3, NaN and ∞.
  - `lampShare` with real, all-zero and missing luminances, and with no channels at all.
  - `channelLuminances`, `nightReflect` and `lifted` on all-0 and all-1 inputs.
  - `nightWeight(NaN)`.

### TDD evidence
- RED: `node --test client-tests/night.test.mjs` before night.js existed failed with
  `Error [ERR_MODULE_NOT_FOUND]: Cannot find module '.../client/js/night.js'`. That was expected:
  the module did not exist yet.
- First GREEN run: 9 passed and 1 failed. In `a_dim_light_picture_shows_no_bands`, my column's
  moon was 3 bytes, so ×50 did not use the byte range. I scaled the column so that its largest
  band is 5 on the old scale, as the design says moonlight is.
- GREEN: `node --test client-tests/night.test.mjs` gives `# pass 10 # fail 0`. Every client test
  passes: `node --test client-tests/*.test.mjs` gives `# tests 281 # pass 281 # fail 0`.
- No cargo run was needed (no Rust changed), and no ignored or multi-day test was run.

## Files
- crates/reef/client/js/night.js (new)
- crates/reef/client-tests/night.test.mjs (new)
- this report

## Concerns
1. **The brief's formula and its tests cannot both hold literally. I followed the tests and the
   constants' comments.**
   - Read as a linear multiplier, `NIGHT_FLOOR × NIGHT_TINT × grey(reflect)` puts lit sand at a
     blue channel of about 0.1 linear, which is 89 of 255. That breaks `nothing_is_bright_at_new_moon`
     (≤ 80).
   - "Lit sand at about a tenth of full brightness" also can't be linear luminance 0.1: the tint's
     blue would then reach about 100 of 255.
   - The accepted mock-up multiplies the sRGB bytes by about [24, 32, 52]/255 at new moon, which
     puts lit sand at about 25 of 255.
   - So `NIGHT_FLOOR` is taken as the on-screen brightness (luminance through the sRGB curve) of
     lit sand at no light: 0.10, about 26 of 255. In linear terms that is 0.0100.
   - The tint is scaled to luminance 1 so that the floor's brightness does not depend on its hue.
   - `reflect` is relative to lit sand, so "lit sand" is defined independently of the exposure.
   - The constants' values are the brief's, unchanged. Only how `NIGHT_FLOOR` is turned into
     linear light is my call.
2. **The full `a_dim_light_picture_shows_no_bands` through the scene may not reach 20 distinct
   display bytes.**
   - With the floor at about 25 of 255 and full moonlight adding at most about 10 on sand, a lit
     column spans only about 10 to 15 output bytes after the lift, whatever the precision of the
     light.
   - Before the lift (as simulated), moonlit sand runs from 0 to about 30, which does give 20
     levels.
   - Task 18b should either test the bands on the linear values, as here, or test with the lift
     off. Otherwise the brief's test has to change.
3. Moonlight makes the floor bluer: full-moon sand is 25, 27, 37. That is the simulated blue moon
   showing through, which seems right.
4. Not done here, as the scope excludes them: the master spec's section 10 sentence, and a
   changelog entry for the four display constants. palette.js's header asks for one per changed
   display value, and the brief puts these constants in night.js, not palette.js.
5. The commit carries the "Claude Fable 5.2" attribution from implementer-rules.md, as asked.
