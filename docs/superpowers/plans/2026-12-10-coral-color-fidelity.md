# Coral Color Fidelity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep healthy corals visibly pink, green, or brown under reef lighting by transmitting symbiont density separately from chlorophyll pigment and using only density to reveal skeleton during bleaching.

**Architecture:** Protocol 12 adds one `pigment` byte to each coral-state patch while `sym` becomes density alone. The client carries both values unchanged through `Corals`, and `tissueReflectance` uses density for host/skeleton coverage but `density × pigment` for symbiont brownness. Biological state and save formats remain untouched; controlled rendering and browser screenshots verify the visual result.

**Tech Stack:** Rust 2024, vanilla JavaScript ES modules, Node.js `node:test`, existing Playwright/Chromium browser test.

**Spec:** `docs/superpowers/specs/2026-12-10-coral-color-fidelity-design.md`

## Global Constraints

- Build and run Rust tests in release mode.
- Do not change photoacclimation, symbiont loss, host growth, light absorption, biological parameters, or the save format for the pipeline correction.
- Do not add a saturation multiplier or a display-only colour boost.
- Use the existing client/server modules and tests; add no dependency or scaffolding.
- Serve only scratch copies of tanks, never the live service. The day-79 export is `/home/user01/Downloads/reef-2026-12-10-day79.reef`.
- If Chromium or Playwright is unavailable, complete all other checks and report the browser verification as blocked; do not claim visual acceptance.
- If the corrected renderer is still pale, return to root-cause investigation before any calibration. A value shared with photosynthesis requires its biological effect to be stated and must not be treated as a display-only tweak.

---

### Task 1: Protocol 12 carries density and pigment independently

**Files:**
- Modify: `crates/reef/src/serve/corals.rs:148-157,233-280,431-454`
- Modify: `crates/reef/src/serve/wire.rs:148-157,614,844-849`
- Modify: `crates/reef/client/js/corals.js:8-10,84-109,183-203,238-263,310-317`
- Modify: `crates/reef/client/js/protocol.js:1-7`
- Modify: `crates/reef/client/diag.html:35-36`
- Modify: `crates/reef/tests/serve.rs:114-119`
- Test: `crates/reef/client-tests/corals.test.mjs:28-37,83-98,138-159`
- Test: `crates/reef/client-tests/protocol.test.mjs:9-24`
- Test: other client fixtures containing literal `protocol: 11` or `protocol = 11`

**Interfaces:**
- Produces wire patch layout `[ext, pulse, sym_density, host, pigment, light[16]]`, 21 bytes per patch plus the final gain byte.
- Produces `parseState(bytes, shapes)` with `Uint8Array` fields `ext`, `pulse`, `sym`, `host`, `pigment` and `Float32Array light`.
- `Corals.at(nowMs)` exposes the latest `sym`, `host`, and `pigment` byte arrays; only `ext` and `pulse` are eased.

- [ ] **Step 1: Make the server test distinguish states that previously both encoded as 59**

Extend `the_state_follows_the_patches` rather than testing only the old product. Its essential assertions become:

```rust
assert_eq!(state(&w, &full).len(), 21 * n_patches + 1);
// Half symbiont density, full host and pigment.
assert!((127..=129).contains(&s[2]), "sym density {}", s[2]);
assert_eq!(s[3], 127);
assert_eq!(s[4], 255);

w.corals.colonies[0].cells[k].pigment = 0.5;
let adapted = state(&w, &full);
assert!((127..=129).contains(&adapted[2]), "density is unchanged");
assert_eq!(adapted[4], 128, "chlorophyll is separate");

w.corals.colonies[0].cells[k].sym_c = sp.body.sym_c_m2_max * area;
w.corals.colonies[0].cells[k].pigment = 0.23;
let healthy = state(&w, &full);
assert_eq!(healthy[2], 255);
assert_eq!(healthy[4], 59);

w.corals.colonies[0].cells[k].sym_c = 0.23 * sp.body.sym_c_m2_max * area;
w.corals.colonies[0].cells[k].pigment = 1.0;
let bleached = state(&w, &full);
assert_eq!(bleached[2], 59);
assert_eq!(bleached[4], 255);
```

- [ ] **Step 2: Make the client parser test require the new field and reject protocol-11 state lengths**

Change the handmade fixture to 21-byte patches, defaulting `pigment` to 255:

```js
function stateBytes(n, ext, pulse = 0) {
  const b = new Uint8Array(21 * n + (n ? 1 : 0));
  for (let i = 0; i < n; i++) {
    b[21 * i] = ext;
    b[21 * i + 1] = pulse;
    b[21 * i + 4] = 255;
    b[21 * i + 5 + 3] = 7;
  }
  return b;
}
```

In the parser test, write `[9, 8, 7, 6, 5, 1, 2, 3]` at `21 * 5`, then assert:

```js
assert.deepEqual([st.ext[5], st.pulse[5], st.sym[5], st.host[5], st.pigment[5]], [9, 8, 7, 6, 5]);
assert.deepEqual([...st.light.subarray(16 * 5, 16 * 5 + 3)], [1, 2, 3]);
assert.equal(parseState(new Uint8Array(20 * 12 + 1), s), null, "old state is not guessed at");
b[21 * 12] = 3;
assert.deepEqual([...parseState(b, s).light.subarray(16 * 5, 16 * 5 + 3)], [0.125, 0.25, 0.375]);
```

Add to `values_ease_from_the_last_state` a state with distinct density/host/pigment bytes and assert all three survive `Corals.at` unchanged. Change the test hello protocol to 12.

- [ ] **Step 3: Run the focused tests and confirm the old implementation fails**

Run:

```bash
cargo test -p reef --release serve::corals::tests::the_state_follows_the_patches -- --exact
node --test crates/reef/client-tests/corals.test.mjs crates/reef/client-tests/protocol.test.mjs
```

Expected: Rust fails on 21-byte length/independent bytes; Node fails on the new fixture and missing `pigment`.

- [ ] **Step 4: Encode the independent server values**

Use these three pushes in `state`, preserving `host` before the new field:

```rust
out.push(to_byte(cell.sym_c / a / sp.body.sym_c_m2_max));
out.push((cell.host_c / a / sp.body.host_c_m2 * HOST_FULL_BYTE).round().clamp(0.0, 255.0) as u8);
out.push(to_byte(cell.pigment as f64));
```

Set:

```rust
const STATE_BYTES: usize = 5 + N_BANDS;
```

Update the `corals.rs` and `wire.rs` layout comments so `sym` means density alone and `pigment` is the chlorophyll share. Advance `PROTOCOL` to 12 and rename the stale `protocol_is_10` test to `protocol_is_12`, asserting 12.

- [ ] **Step 5: Parse and propagate the independent client values**

In `corals.js`, use:

```js
const BYTES_PER_PATCH = 21;
const LIGHT_AT = 5;
```

Add `pigment: new Uint8Array(n)` to parsed state and `_out`, read `out.pigment[i] = bytes[o + 4]`, and assign `this._out.pigment = state.pigment` in `setState`. Update comments that still describe 20 bytes or omit pigment. In `protocol.js` and `diag.html`, set `PROTOCOL = 12`; update the stale protocol.js header comment. Update the serve test's expected page string and all client hello fixtures from protocol 11 to 12.

- [ ] **Step 6: Run the protocol and model tests until they pass**

Run:

```bash
cargo test -p reef --release serve::corals
cargo test -p reef --release serve::wire
node --test crates/reef/client-tests/corals.test.mjs crates/reef/client-tests/protocol.test.mjs crates/reef/client-tests/stream.test.mjs
```

Expected: PASS.

- [ ] **Step 7: Commit the wire change when commit permission is available**

```bash
git add crates/reef/src/serve/corals.rs crates/reef/src/serve/wire.rs crates/reef/client/js/corals.js crates/reef/client/js/protocol.js crates/reef/client/diag.html crates/reef/tests/serve.rs crates/reef/client-tests
git commit -m "feat: separate coral symbiont density from pigment"
```

---

### Task 2: Render healthy acclimation differently from bleaching

**Files:**
- Modify: `crates/reef/client/js/coralscene.js:65-70,118-129,205-216,930-1084,1384-1393`
- Modify: `crates/reef/client/js/palette.js:273-285`
- Test: `crates/reef/client-tests/coralscene.test.mjs:5,83-93,173-184`
- Test: `crates/reef/tests/client.rs:76-103`
- Test: `crates/reef/client-tests/corals-browser.mjs`

**Interfaces:**
- Consumes protocol-12 `state.sym` and `state.pigment` from Task 1.
- Produces `tissueReflectance(skel, skelAt, host, hostAt, swatch, sym, pigment, out)`, with all arguments numeric arrays/offsets as now except the added numeric `pigment` byte.
- Per sampled stony cell, channel 35 remains `SYM_AT`; channel 36 is `PIGMENT_AT`; `CHANNELS = 37`.

- [ ] **Step 1: Add a failing reflectance regression test**

Import `tissueReflectance` in `coralscene.test.mjs`. Use a white skeleton, dark host, and brown swatch so coverage and brownness have distinct effects:

```js
test("photoacclimation_changes_brownness_without_bleaching_the_host", () => {
  const white = new Float32Array(B).fill(1);
  const host = new Float32Array(B).fill(0.4);
  const brown = new Float32Array(B).fill(0.2);
  const noBrown = new Float32Array(B).fill(1);
  const colour = (sym, pigment, swatch) =>
    tissueReflectance(white, 0, host, 0, swatch, sym, pigment, new Float32Array(B));

  const healthyFullPigment = colour(255, 255, noBrown);
  const healthyLowPigment = colour(255, 59, noBrown);
  assert.deepEqual(healthyLowPigment, healthyFullPigment, "chlorophyll does not reveal skeleton");

  const brownFull = colour(255, 255, brown);
  const brownLow = colour(255, 59, brown);
  for (let b = 0; b < B; b++) assert.ok(brownLow[b] > brownFull[b], "less chlorophyll is less brown");

  const bleached = colour(59, 255, noBrown);
  for (let b = 0; b < B; b++) assert.ok(bleached[b] > healthyFullPigment[b], "density loss reveals skeleton");
});
```

- [ ] **Step 2: Update scene fixtures and make the browser fixture reproduce bright acclimation**

Use 21 bytes in `coralscene.test.mjs` `stateBytes`; write `p.pigment ?? 255` at offset 4 and light at offset 5. Keep `sym` defaults at 255. In `crates/reef/tests/client.rs`, set every Pocillopora cell's pigment to 0.23 after placing the frags:

```rust
for colony in noon.corals.colonies.iter_mut().filter(|c| c.species == 0) {
    for cell in &mut colony.cells {
        cell.pigment = 0.23;
    }
}
```

This makes the existing noon/night browser screenshots exercise the reported state with full symbiont density and low chlorophyll.

Extend `xeniaSet` with `sym = 255, pigment = 255` options and put both in its patch objects. Add these integration-level rendering checks; `drawnOf` includes the drawn stony polyps when `ext` is 255:

```js
function meanDrawnBrightness(set) {
  const drawn = drawnOf(set, 0);
  assert.ok(drawn.length > 0);
  return drawn.reduce((sum, [x, y]) => sum + brightness(px(set.cs.pixels, x, y)), 0) / drawn.length;
}

test("only_density_loss_pales_stony_tissue_and_polyps", () => {
  const cells = [];
  for (let y = 98; y < 102; y++) for (let x = 8; x < 12; x++) cells.push({ x, y });
  const at = (sym) => setUp({
    cells,
    patches: cells.map(() => ({ sym, pigment: 59, ext: 255, light: 255 })),
    options: { shading: 0 },
  });
  assert.ok(meanDrawnBrightness(at(59)) > meanDrawnBrightness(at(255)));
});

test("only_density_loss_pales_a_xenia_stalk", () => {
  const steps = Array.from({ length: 6 }, (_, i) => [10, 120 - i]);
  const healthy = xeniaSet({ steps, sym: 255, pigment: 59 });
  const bleached = xeniaSet({ steps, sym: 59, pigment: 59 });
  assert.ok(meanDrawnBrightness(bleached) > meanDrawnBrightness(healthy));
});
```

- [ ] **Step 3: Run the regression and capture the pre-fix browser image if available**

Run:

```bash
node --test crates/reef/client-tests/coralscene.test.mjs
```

Expected: FAIL because `tissueReflectance` still accepts only one colour-state byte.

Then try the existing real-browser check before changing the renderer:

```bash
NODE_PATH="$HOME/shots/node_modules" cargo test -p reef --release --test client corals_in_a_browser -- --ignored --nocapture
cp target/client-screenshots/corals-noon.png target/client-screenshots/corals-before.png
```

Expected when Chromium and Playwright are installed: browser checks PASS and `corals-before.png` records the pale healthy corals. If the browser cannot start, record the exact missing component and continue; do not install a dependency silently.

- [ ] **Step 4: Implement the two independent reflectance inputs**

Change the function and its two derived values to:

```js
export function tissueReflectance(skel, skelAt, host, hostAt, swatch, sym, pigment, out) {
  const s = sym / 255;
  const p = pigment / 255;
  const k = HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) * s;
  const c = SYMBIONT_COVER * s * p;
  for (let b = 0; b < NB; b++) {
    const sk = skel[skelAt + b];
    out[b] = (sk + (host[hostAt + b] - sk) * k) * (1 + c * (swatch[b] - 1));
  }
  return out;
}
```

Update `palette.js` comments to define `s` as symbiont density and the brown multiplier as `SYMBIONT_COVER × s × p`.

- [ ] **Step 5: Propagate pigment through every rendering path**

Apply these exact structural changes in `coralscene.js`:

```js
const CHANNELS = 37;
const SYM_AT = 35;
const PIGMENT_AT = 36;
```

Include `same(a.pigment, b.pigment)` in `sameColours`. In `meanPatches`, average `this.state.pigment[p]` alongside sym/host and return `pigment: pigment / n`. Dead fallback information gets `pigment: 0`; live patch information gets `pigment: this.state.pigment[p]`. Store `body.values[at + PIGMENT_AT] = dead ? 0 : info.pigment`.

Update all calls as follows:

```js
// Stony tissue
tissueReflectance(skel, 0, this.host, 0, art.swatch, info.sym, info.pigment, this.refl);

// Stony polyps: reduced density, inherited chlorophyll
tissueReflectance(
  WHITE, 0, this.host, 0, art.swatch,
  POLYP_SYM * this.sample[SYM_AT], this.sample[PIGMENT_AT], this.refl,
);

// Xenia helper and call
const hostOf = (sym, host, pigment) => {
  const hostCm2 = (host / 127) * art.hostCm2;
  hostReflectance(art.pigments, hostCm2, this.host);
  return tissueReflectance(WHITE, 0, this.host, 0, art.swatch, sym, pigment, new Float32Array(NB));
};
hostOf(info.sym, info.host, info.pigment);

// Synthetic drifting xenia: full density and pigment
tissueReflectance(WHITE, 0, this.host, 0, art.swatch, 255, 255, new Float32Array(NB));
```

Update comments describing the old combined `sym` meaning. Do not change `TIP_GREY`, `POLYP_SYM`, pigment spectra, or biological code.

- [ ] **Step 6: Run all focused client tests and the browser comparison**

Run:

```bash
node --test crates/reef/client-tests/corals.test.mjs crates/reef/client-tests/coralscene.test.mjs crates/reef/client-tests/protocol.test.mjs
NODE_PATH="$HOME/shots/node_modules" cargo test -p reef --release --test client corals_in_a_browser -- --ignored --nocapture
```

Expected: unit tests PASS. When the browser is available, its checks PASS and `target/client-screenshots/corals-noon.png` shows pink and green host colour at pigment 0.23. Inspect `corals-before.png` against the new image; verify the change is reduced incorrect skeleton paleness, not a global exposure or saturation change. Record browser blockage explicitly if the command cannot run.

- [ ] **Step 7: Commit the renderer correction when commit permission is available**

```bash
git add crates/reef/client/js/coralscene.js crates/reef/client/js/palette.js crates/reef/client-tests/coralscene.test.mjs crates/reef/tests/client.rs crates/reef/client-tests/corals-browser.mjs
git commit -m "fix: keep host color during coral photoacclimation"
```

---

### Task 3: Verify the actual tank, calibrate only a demonstrated residual cause, and run all checks

**Files:**
- Modify only if a residual root cause is demonstrated: the implicated existing palette/species/colour module and its existing tests
- Modify: `docs/params-changelog.md` when a display or simulation parameter actually changes
- Verify: `/home/user01/Downloads/reef-2026-12-10-day79.reef` through a scratch copy
- Verify: `target/client-screenshots/` outputs, deleted after inspection unless the owner asks to keep them

**Interfaces:**
- Consumes the protocol-12 server and corrected renderer from Tasks 1–2.
- Does not change any wire signature or biological state.

- [ ] **Step 1: Prepare one reproducible noon snapshot of the real tank**

The export is at 19.39 h. Run a scratch copy to the following noon once, using the corrected binary, so before/after calibration views always use the same saved state:

```bash
mkdir -p target/tmp/coral-color
cp /home/user01/Downloads/reef-2026-12-10-day79.reef target/tmp/coral-color/day79.reef
cargo build -p reef --release
target/release/reef run target/tmp/coral-color/day79.reef --days 0.7 --out target/tmp/coral-color/day79-noon.reef
target/release/reef info target/tmp/coral-color/day79-noon.reef
```

Expected: the output is a valid tank around noon of day 80. This is an on-demand visual-fixture run, not a normal unit test. Do not run it repeatedly; if calibration needs another view, reuse `day79-noon.reef`.

- [ ] **Step 2: Serve the scratch snapshot and inspect the corrected real-tank view**

Use an empty scratch data directory and no catch-up:

```bash
mkdir -p target/tmp/coral-color/serve-data
target/release/reef serve --data target/tmp/coral-color/serve-data \
  --world target/tmp/coral-color/day79-noon.reef \
  --listen 127.0.0.1:53712 --catch-up-hours 0
```

In another shell, use the existing screenshot tooling with its available Playwright/Chromium installation. Inspect full-tank and zoomed images of pink, green, brown, and xenia colonies. Check that healthy pink/green colonies retain visible hue under the actual lamp and that low-symbiont patches, rather than all bright-acclimated patches, are the pale ones. Check for browser console errors. Stop the scratch server afterward.

If the standard browser tooling is unavailable, record this acceptance item as unverified and do not substitute a claim based only on unit tests.

- [ ] **Step 3: Decide from evidence whether calibration is necessary**

No parameter change is required when Steps 1–2 show the expected host colour. If healthy colonies still collapse toward white, do not tune by eye. Capture the offending colony's `sym`, `pigment`, `host`, and light values and compare four existing pipeline stages: `hostReflectance`, `tissueReflectance`, `shownLin`, and final haze/tip/polyp overlays. Identify the first stage that loses the expected hue, write a failing numerical or rendering regression for that stage, and use `superpowers:systematic-debugging` plus test-driven development for one minimal correction.

Any calibration must update the value's source note and `docs/params-changelog.md`, include before/after evidence, and state biological effects if the value is shared with simulation. If no single evidenced correction is available, leave parameters unchanged and report the remaining visual blocker rather than adding saturation.

- [ ] **Step 4: Run the complete normal verification suite**

Run:

```bash
cargo test -p reef-core --release
cargo test -p reef --release
node --test crates/reef/client-tests/*.test.mjs
cargo clippy --workspace --all-targets --release
```

Expected: PASS. The two Rust suites together must remain within the project's eight-minute limit. Do not repeat the multi-day or 0.7-day fixture simulation.

- [ ] **Step 5: Check the delivered tree and clean generated outputs**

Run:

```bash
git status --short
git diff --check
```

Delete only scratch servers, generated `target/tmp/coral-color` files, and generated browser screenshots created by this task. Do not touch the owner's pre-existing modified/untracked files. Confirm the final diff contains only the protocol, renderer, tests, and any evidence-based calibration/documentation that was actually needed.

- [ ] **Step 6: Commit final verification documentation or calibration, if any, when commit permission is available**

```bash
git add docs/params-changelog.md crates/reef/client/js crates/reef/client-tests crates/reef/tests/client.rs
git commit -m "test: verify coral colors under reef lighting"
```

If Step 3 required no file changes and no calibration was needed, skip this empty commit and report the verification evidence in the final handoff.
