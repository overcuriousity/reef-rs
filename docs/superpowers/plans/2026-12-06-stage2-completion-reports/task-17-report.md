# Task 17 report: motes in three dimensions

Status: DONE_WITH_CONCERNS (the concerns are at the end).

- Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a6ea23e4e719305d6
- Branch: `worktree-agent-a6ea23e4e719305d6`. It was fast-forwarded to 57e19bf before anything was read.
- Commit: `6561f42 Motes in three dimensions: ...`. Not pushed, not merged.

## What was implemented

`crates/reef/client/js/motes.js` was rewritten.

Each mote has:
- `x` and `y` in environment cells, fractional;
- `depth`, from 0 at the front glass to 1 at the back glass;
- `sprite`;
- internal fields: the wobble direction `wx, wy, wz`, `hold`, `stuck`, and `at` (the last slab and cell).

How a mote moves:
- **Current.** It takes the current of its cell in the slab that holds its depth. The slab bounds come from hello's `slab_share`.
- **Wobble.** It adds a wobble of `WOBBLE = 0.15` × the local speed |v|. The direction is a seeded unit vector held for `WOBBLE_HOLD_S = 1` s. The hold is my assumption: a direction renewed every frame would average out at 60 fps.
- **Sub-steps.** It moves in sub-steps of at most half a cell across and half the thinnest slab through the depth. The sub-step count comes from the field's largest byte, so a fast cell elsewhere cannot make a mote skip over rock.
- **Solids.** It never enters a solid:
  - In the rock slabs (3..6): `tank.kinds` that are not water, plus the rock-layer cells corals fill.
  - In the front slabs (0..3): `tank.frontKinds` that are not water, plus the front-layer cells corals fill.
  - The back slabs hold water only.
  - "Filled" follows the server's `Occupancy::filled`: at least 2 of the 4 fine cells of the shapes picture.
- **Sliding.** A blocked move tries the axes two at a time, then one at a time. The glass, floor and surface hold the mote in by clamping.
- **Set anew.** A mote is set anew at a seeded open place, weighted by slab thickness, when:
  - it reaches the overflow, or
  - its cell has become solid (the kinds or the corals changed), or
  - it stays in the same slab and cell for `STUCK_S = 30` s while the water there is not still.

  The cell rule is how I read "cannot move". Any current of one byte or more carries a mote out of its cell well within 30 s. In still water the counter never runs, so still motes stay put.
- **Overflow.** The wire does not carry where the overflow is. I take the server's `default_pumps`: cell (w − 2, 1) in the last slab. The pumps are fixed, so this matches the server.

How a mote is drawn:
- It is drawn at `project(tankW, x·cellPx, y·cellPx, depth)`.
- In front of the rock layer (depth below the end of slab 2, which is 0.3) it is 2 × 2 art px; otherwise it is 1 px.
- Its colour goes through `scene.hazed(r, g, b, py, depth)`.
- A mote at depth 0.3 or more is skipped, pixel by pixel, where a solid of either layer is drawn. The check unprojects the pixel at `DEPTH.front` against the front solids and at `DEPTH.rock` against the rock solids. This covers both "behind the rock" and "between, only in open cells of the slice".
- The check uses the module's own solids, not the scene's pixels.

## Exports, new or changed

`motes.js`:
- `WOBBLE = 0.15` (new).
- `STUCK_S = 30` (new).
- `WOBBLE_HOLD_S = 1` (new).
- `moteCount(conc, volumeScale = 1, perMol = MOTES_PER_MOL_C_M3)`: unchanged.
- `class Motes`:
  - `constructor()`: unchanged.
  - `count`, `clear()` and `setReadings(pomC, driftC)`: unchanged.
  - `setWater(tank)` (new). It takes `{ hello, current, kinds, frontKinds, shapes }`, which is the Tank's own fields. Any of the last four may be null. The water is worked out again only when one of them becomes another object.
  - `step(dtMs)` (changed). It was `step(dtMs, flow, kinds, width, height, cellPx, fullMs)`.
  - `draw(pixels, scene, colourOf)` (new):
    - `pixels` is RGBA. Its width is the tank's in art px: `hello.width × cell_mm / 1.5`.
    - `scene.hazed(r, g, b, py, d) -> [r, g, b]` is required.
    - `colourOf(mote, kind) -> [r, g, b] | null`, where kind is "snow" or "cell".
  - Internal methods: `slabOf`, `isOpen`, `spot`, `respawn`, `wobble`, `move`, `slide`, `fit`, `hidden`.

`corals.js`:
- Removed: `rockBandFlow`, `ROCK_SLABS`, `Corals.flow`, `Corals.setFlow`.
- `CoralFeed` no longer feeds a flow.

`protocol.js`:
- `Tank.flow` and the `rockBandFlow` import are removed.
- `Tank.current` stays.

## Call-site adaptations (outside my list, kept minimal)

- `coralscene.js` (the only caller of motes.js; main.js and view.js only mention motes in comments):
  - `stepMotes` now calls `motes.setWater(tank); motes.step(dt)`.
  - `drawMotes` now calls `motes.draw(this.pixels, this.scene, colourOf)`.
  - `colourOf` lights the sprite with the existing `moteRgb` at the mote's cell (`floor(y) × hello.width + floor(x)`). It returns the mean of the sprite's opaque pixels, cached per cell, kind and sprite as before.
  - Motes are no longer drawn in their sprite's shape: per the brief they are 2 px or 1 px dots.
  - The module comment on motes was updated.
- The real call does not guard `scene.hazed`, as instructed. In this worktree alone, the old Scene has no `hazed`, so the live page would throw as soon as motes exist, until Task 15 is merged.
- `protocol.js`: the `tank.flow` lines were dropped (see above).
- `client-tests/corals.test.mjs`: the three `rockBandFlow` / `tank.flow` / `corals.flow` assertions were removed or replaced by a `tank.current` check.

## Tests

`client-tests/motes.test.mjs`:
- **Kept:** `clear_water_has_no_motes` (it also checks that without a tank there are no motes) and `more_particles_more_motes_up_to_the_cap`.
- **New, from the brief:**
  - `still_water_still_motes`: a null current and a zero current, 35 s each; no mote moves, and none is set anew.
  - `a_mote_in_a_rock_hole_leaves_it`: an 8 × 8 hole in solid rock. The water circles at 40 bytes with 3 bytes toward the back. 2,000 steps of 50 ms. The mote never enters rock and ends outside the rock band.
  - `no_mote_stays_on_a_closed_loop`: a purely circular field with no z part. After 500 steps the mote's distance from radius 8 has changed by more than 0.25 cell, and its depth has changed, which only the wobble can do.
  - `a_mote_never_enters_rock`:
    - 400 motes, a rock wall, front rock and sand, and a coral filling one cell. A cell with only one fine cell of coral is not counted as filled.
    - Motes do pass the wall in front of it or behind it.
    - A tank solid through its front and rock layers keeps all its motes in the back slabs.
  - `motes_behind_the_rock_are_hidden_by_it`:
    - A stub scene whose haze puts the depth into the blue byte.
    - A mote is hidden behind the rock and behind the front sand.
    - In front of the rock it is drawn 2 × 2 at its projected place, hazed by depth 0.1.
    - Beside the rock it is drawn as 1 px at depth 0.9, and as 1 px between the layers at depth 0.55.
  - `the_same_seed_gives_the_same_motes`.
- **New, mine:**
  - `a_mote_drifts_with_the_current_in_all_three_directions`: x, y and depth move as expected, within the wobble's bound.
  - `a_mote_at_the_overflow_or_stuck_is_set_anew`.
- **Adapted:**
  - `motes_in_the_dark_are_black` uses projected places. Deep motes in an 8-cell test tank fall below the picture, because the eye's height is 120 px.
  - `the_scene_steps_motes_by_the_real_time_and_reset_drops_them` now uses a current instead of `setFlow`.
  - Both adapted tests stub `scene.hazed` only when the Scene lacks it. Once Task 15 is merged they use the real haze.

### TDD evidence

I wrote the implementation and the tests in the same sitting. Then I checked the tests against the old module.

RED: with HEAD's motes.js, `node --test client-tests/motes.test.mjs` gave:
```
# SyntaxError: The requested module '../client/js/motes.js' does not provide an export named 'STUCK_S'
not ok 1 - client-tests/motes.test.mjs
# pass 0
# fail 1
```
This was expected: the old module has none of the new API.

GREEN: `node --test client-tests/motes.test.mjs` gave `# pass 12`, `# fail 0`.

Full runs:
- `node --test client-tests/*.test.mjs` (from crates/reef): `# tests 280`, `# pass 280`, `# fail 0`.
- `cargo test -p reef --release`, first run:
  - Every result line was ok except `keeper.rs` `an_abandoned_run_in_leaves_no_tank_and_can_be_restored_into_its_run_in`. It panicked at keeper.rs:67 with "the server answers", a reqwest send failure.
  - It passed when run alone (`--test keeper`: 10 passed).
  - On a second full run every line was ok: 302, 2, 30, 2, 8, 10, 1, 46, 0 passed, 0 failed.
  - It looks like a flaky network test under load, unrelated to this change, which touches no Rust.
- No `#[ignore]`d or multi-day test was run.

## Files changed

- crates/reef/client/js/motes.js
- crates/reef/client-tests/motes.test.mjs
- crates/reef/client/js/corals.js
- crates/reef/client/js/coralscene.js (call site)
- crates/reef/client/js/protocol.js (removed `tank.flow`)
- crates/reef/client-tests/corals.test.mjs (removed the assertions on the 2D field)

## Concerns

1. `coralscene.js` and `protocol.js` are outside my file list. They are the only users of the old motes API and of `rockBandFlow`, so I adapted them minimally. Task 15 or 16 may touch `coralscene.js`, so expect a small merge there: `stepMotes` and `drawMotes`.
2. The real `scene.hazed` call is unguarded, as instructed. On this branch alone the page would throw once motes exist. It must be merged together with Task 15.
3. `MOTE_PX_PER_M` in palette.js (Task 15's file) is no longer used. I convert speeds with hello's `cell_mm` and `cfg.depth_m` instead. Task 15 may drop it, along with its comment, which still mentions "the flow picture".
4. Where the overflow is was taken from the server's `default_pumps`, cell (w − 2, 1) in the last slab, because the wire does not carry it. If the pumps ever become configurable, the hello should carry the overflow's place.
5. A mote is lit by the rock layer's light picture at its (x, y), whatever its depth. There is no light per slab on the wire.
6. `keeper.rs` failed once and was green when run alone and on a re-run. It looks flaky; I did not touch it.
7. The commit's attribution lines follow implementer-rules.md ("Claude Fable 5.2"), as the controller asked. The session's own attribution note names "Claude Opus 5.5". Amend if the other is wanted.
