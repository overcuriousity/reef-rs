# Task 12 report: wire protocol 6

Status: DONE_WITH_CONCERNS (concerns at the end). Worktree branch `worktree-agent-af0bdd475f99b69b0`
at `/home/user01/Projekte/reef-rs/.claude/worktrees/agent-af0bdd475f99b69b0`, one commit on top of
fb06b6c: `2dc9388 Wire protocol 6: ...`. Not pushed, not merged.

This report sits in the worktree's git-ignored `.superpowers/` directory. The isolation refused a
write to the shared checkout's workspace; copy it to
`/home/user01/Projekte/reef-rs/.superpowers/sdd/2026-12-06-stage2-completion/task-12-report.md`.

Note: the worktree was created at e361680, not fb06b6c. The coordinator fast-forwarded it to fb06b6c
before I edited anything. Every file was read after that.

## Protocol 6 as built (for the next tasks)

The full text is the module header of `crates/reef/src/serve/wire.rs`. Summary:

### Hello (`{"t":"hello",...}`)
- `protocol`: 6.
- `slabs`: 8 (usize).
- `slab_share`: `[f32; 8]`, each slab's share of the depth from the front glass back. They sum to 1:
  `[0.1, 0.1, 0.1, 0.1667, 0.1667, 0.1667, 0.1, 0.1]`. Slabs 0..3 are the front layer, 3..6 the
  rock layer, 6..8 the back layer.
- `flow_full_m_s`: 1.0. This is the m/s that a current byte of 127 stands for (used by picture 5
  and nothing else).
- Everything else is unchanged. The NoTank hello is `{"t":"hello","protocol":6,"mode":"NoTank"}`.

### Frame text (`{"t":"frame",...}`)
- `light_gain: f32`: the gain of the light picture the viewer holds after this frame, from 1 to
  64. The light picture's bytes are `light / full × 255 × gain`. The gain is chosen per picture so
  that the largest byte is 255, never below 1 and never above 64. It is 1 for a dark picture and
  wherever some value reaches the full lamp's. By day under the full lamp it is about 1.0 to 1.1:
  the top water cell is a little under full, so the gain is not exactly 1. It changes only when a
  light picture is sent. A gain that moved by at least 2/255 (relative) counts as a moved light,
  so the picture is resent; halving the lamp gives the same bytes at twice the gain. At new-moon
  midnight on the small tank the gain sits at the cap of 64, and the largest byte is then below
  255.
- `colonies[i]`: `{id, species, form, layer, cells, alive, flow, adrift}`.
  - `flow` is now `[vx, vy, vz]` in m/s (it had two parts): the current as the colony meets it,
    from `World::colony_currents`. x points right, y down, z toward the back glass.
  - `adrift` is `null` for a colony.
  - **Pieces adrift come as rows after all the colonies**, in the order of `Corals.adrift`. Such a
    row has `cells: 0`, `alive: true`, `layer: 1` while the piece is in front slabs 0..3 and 0
    otherwise, `flow` = `World.current.at_point(x, y, depth)`, and `adrift: {x, y, depth}`. Its
    `x` and `y` are environment cells of 6 mm, f32, not rounded; `depth` runs from 0 (front glass)
    to 1 (back glass). The shapes' colony indices still point only at the colonies, which come
    first, so they stay valid. A piece has no cells in the shapes, and its id becomes the colony's
    id when it attaches.

### Pictures (binary: tag u8, step u64 LE, zlib)
- **Tag 3, shapes.** `u32 n_cells`, then 8 bytes per cell, as before. Then `u16 n_stalks`, and
  per stalk: `colony u16`, `n u16`, then `n × (x u16, y u16)`, then `angle i8`.
  - Each `(x, y)` is the centre of a step in fine cells of 3 mm, from the foot outward. A step's
    cells are the shape cells around it, three wide across the stalk.
  - `angle` is in radians × 127/π: 0 up, positive to the right, 127 = π (down). It is wrapped into
    (-π, π], so straight down is +127.
  - Stalks follow the colonies' order, and within a colony the tank's order; that order is the
    index `CutStalk` takes.
  - **There is no polyp count on the wire any more** (the brief's layout has none).
  - Then `u16 n_tips` and 7 bytes per tip, as before.
- **Tag 5, current** (it replaces flow). For each slab s in 0..8, front to back, for each cell
  `(x, y)` row-major: `vx, vy, vz` as i8, with 127 = `flow_full_m_s`, clamped to ±127. The byte
  index is `3*((s*height + y)*width + x) + k`. The field is the raw `World.current.v`: 0 in rock
  and sand, and **not** stilled where corals stand; the shapes show which cells corals fill.
  - Server side, it is built only when `Frame::of` has no previous frame: the first frame, the
    step going back (a rollback), and `sim.rs`'s `fresh`/`resumed`, which is the first frame on
    pace after a catch-up or a fast forward. Every other frame holds it without comparing it.
  - A new tank, an import or a restore rebuilds the inner parts and the connection, so it is sent
    again then.
- **Tag 2, light.** The bytes are times the frame's `light_gain` (see above).
- **Tag 4, coral state.** Unchanged. Its 16 light bytes per patch carry **no** gain (255 = full).
- Wire order is unchanged: kinds, films, light, shapes, coral state, current (6, 1, 2, 3, 4, 5).

### HTTP
- `GET api/species/{name}/fit?layer=rock|front&x&y` adds these fields to the answer:
  - `snapped`: `null | {"layer":"rock"|"front","x","y"}`. This is `coral::frag::nearest_place`
    within `inspect::SNAP_CELLS` = 10 fine cells (3 cm), in the same layer, nearest by straight
    distance, then the higher place, then the one further left. A place where a frag can stand is
    its own snap.
  - `cells`: `[[x, y], ...]`, the fine cells of the shop frag at the snapped place. This is
    `Corals::shape_of(.., Frag::Shop)`, exactly what `AddCoral` sets.
  - `stalks`: `[{"steps":[[x, y], ...], "angle": radians f32}]`.
  - `tips`: `[{"x","y","dir"}]` (u16 rounded, dir 0/1/2 as in the shapes picture).
  - Without a snap these are null and empty lists.
  - The verdict fields (`can_place`, `reason`, `par_noon`, `par_min`, `par_stress`, `light`,
    `flow_m_s`, `flow_min`, `flow`) are for the snapped place, or for (x, y) when nothing snapped.
- `GET api/colony/{id}`: `flow` already had three parts (`[vx,vy,vz]`); only the doc changed.
- `POST api/command {"CutStalk":{"id":n,"stalk":k}}`: holders of the key only (401 without the
  key). Refusals are 422, with the body `{"error":"refused: there is no colony N"}`; the other
  reasons are `colony N has no stalks to cut` and `colony N has no stalk K`. The command already
  parsed through `reef_core::Command`, so the server needed no new code; it now has a test and a
  doc.

### Client exports (new or changed)
- `protocol.js`:
  - `PROTOCOL = 6`.
  - `CURRENT = 5` replaces `FLOW`, which is removed.
  - `withoutGain(bytes, gain) -> Uint8Array` (each byte divided by the gain, rounded).
  - The Tank has these fields:
    - `tank.current`: from `parseCurrent`, or null.
    - `tank.flow`: `rockBandFlow(tank.current)`. Kept so the motes and `CoralFeed` work unchanged
      until Task 17.
    - `tank.lightSent`: the bytes as sent.
    - `tank.lightGain`: the frame's `light_gain` when the picture came (1 if absent).
    - `tank.light`: the light **on the old scale without gain**. It is `lightSent` itself at gain
      1, otherwise `withoutGain(...)`, so the current drawing is unchanged. Task 15 should switch
      to `lightSent`/`lightGain`.
  - `tank.dropLight()` clears all three light fields.
- `corals.js`:
  - `parseCurrent(bytes, hello) -> { slabs, w, h, v: Int8Array } | null`. `v` is a view, not a
    copy. It returns null when the length is not `3*slabs*w*h` or hello has no `slabs`.
  - `rockBandFlow(current) -> Int8Array` with 2 values per cell: the mean vx, vy over slabs 3..6,
    rounded. Temporary until Task 17.
  - `parseShapes(bytes).stalks` is now `[{ colony, steps: [[x, y], ...], angle /* radians */, x,
    baseY, height, polyps }]`. The last four are **derived, for coralscene.js's current stalk
    drawing until Task 16**:
    - `x` = foot x − 1
    - `baseY` = foot y
    - `height` = number of steps
    - `polyps` = min(2 + ⌊n/2⌋, 12), the server's `soft::polyps` rule with pulsing_xenia's
      `polyps_max` hard-coded.
  - `parseFlow` is removed.
- `api.js`:
  - `Api.fit(name, layer /* 0|1|"rock"|"front" */, x, y) -> Promise<answer>`. It takes its turn in
    the question budget, and `snapped`, `cells`, `stalks` and `tips` are always present.
  - `Api.cutStalk(id, stalk, key) -> Promise<{step, saved}>`. The key is a third argument, as for
    every command.

## Files changed
- Server: `crates/reef/src/serve/`:
  - `corals.rs`: `ColonyRow` with 3-part `flow` and `adrift`, a new `Adrift`, pieces as rows,
    stalk paths, `angle_byte`, `current()` replacing `flow()`, `tip_dir` made `pub(super)`.
  - `frame.rs`: `Frame.light_gain`, `light()` returns `(bytes, gain)`, `relative_light`,
    `LIGHT_GAIN_MOST = 64`, the current picture built only without a previous frame, hello's
    `slabs` and `slab_share`.
  - `pictures.rs`: `TAG_FLOW` renamed to `TAG_CURRENT`.
  - `wire.rs`: `PROTOCOL = 6`, `light_gain` in the frame text, the docs.
  - `inspect.rs`: fit with snapping and the frag's shape, `SNAP_CELLS`.
  - `http.rs`: only the tag rename in its tests.
- Client: `client/js/{protocol,corals,api}.js`.
- Tests outside my list, changed as little as possible because the protocol number or the stalk
  layout broke them:
  - `crates/reef/tests/keeper.rs`: NoTank protocol 6.
  - `crates/reef/tests/serve.rs`: protocol 6, `cut_stalk_needs_the_key`, a fit check.
  - `client-tests/{coralscene,fluorescence,motes,scene,stream}.test.mjs`: their hellos to protocol
    6. In `coralscene.test.mjs` the `shapesBytes` helper writes stalks as upright paths, and
    `setUp` sets each parsed stalk's `polyps` to what the test gives.
- reef-core is unchanged.

## Tests
- New Rust tests:
  - `corals.rs`: `the_current_picture_holds_three_bytes_per_cell_and_slab`,
    `a_stalk_goes_out_as_its_path`, `pieces_adrift_follow_the_colonies_as_rows_without_cells`.
  - `frame.rs`: `a_dim_light_picture_uses_the_whole_byte_range` (largest byte 255, byte/gain within
    1 of the old byte, kept by bare and unchanged frames, cap at 64 at new-moon midnight),
    `a_dark_picture_has_gain_1_and_zeros`,
    `the_current_comes_with_the_first_frame_and_after_the_step_went_back`.
  - `wire.rs`: `protocol_is_6`, `hello_names_the_slabs_of_the_current`.
  - `inspect.rs`: `the_fit_answers_with_the_snapped_place_and_the_frags_cells` (both species),
    `the_fit_of_a_place_with_nothing_near_has_no_snap`.
  - `tests/serve.rs`: `cut_stalk_needs_the_key`.
- New Node tests:
  - `corals.test.mjs`: `a_stalk_parses_as_its_path`, a current parse test with `rockBandFlow`, the
    Tank taking the current.
  - `protocol.test.mjs`: `a_protocol_5_hello_is_refused`,
    `a_light_picture_is_read_with_the_gain_of_its_frame`.
  - `api.test.mjs`: `the_fit_brings_the_snapped_place_and_the_frags_cells`,
    `cutting_a_stalk_is_a_key_holders_command`.
- Existing tests adapted: shapes bytes, light bytes now with their gain, colony row keys.

TDD evidence: honestly, this was not strictly test-first. The tests and the code were written in
one pass per file, then run.
- The first run (`cargo test --release -p reef --lib serve::`) failed 3 of 212:
  - The dim-light test expected 255 at midnight, but the moon there is so dim that the gain hits
    its cap of 64 (max byte 134). The test now uses a lamp at 1/40, and the cap case is checked
    separately.
  - The piece-adrift test used depth 0.9, which is on a slab edge in f32. It now uses 0.95.
  - `a_lamp_change_between_recomputes_reaches_the_viewer` was a real bug: halving the lamp doubled
    the gain and left the bytes the same, so nothing was resent. A moved gain now counts as moved
    light.
- `cut_stalk_needs_the_key` first failed on the message text: the server prefixes `refused: `.
- Six Node stream tests failed until their hello moved to protocol 6.

Final runs, from the worktree:
- `cargo test -p reef-core --release` and `cargo test -p reef --release`: every test result ok,
  889 passed, 0 failed. The reef lib is 302 passed in about 16 s; both suites take about 70 s of
  wall time.
- `node --test client-tests/*.test.mjs`: 248 tests, 248 pass, 0 fail. `tests/client.rs` also runs
  them inside the cargo suite.
- Server frame tests stay fast. The current picture is a plain pass over `World.current.v` (54 k
  vectors on the small tank) and is built only for frames without a previous one, so there is no
  per-frame recomputation.
- No ignored or multi-day test was run.
- rustfmt was run on my Rust files. Clippy shows no new warnings in my code; the warnings it does
  show were there before.

## Self-review findings, and concerns
1. **Pieces adrift as colony rows.** The brief says `colonies[i].adrift`. Task 5's ledger line
   expected "pieces as their own list", and I followed the brief. Pieces come after every colony,
   so shape indices stay valid.
   - Clients that loop over rows (`coralscene.resolveArt`, `CoralFeed`) now also see rows with
     `cells: 0`. I saw no harm, but Task 16 should draw them by `adrift`.
   - `api/colony/{id}` does not find a piece (404).
2. **Polyps are gone from the wire** (the brief's layout). The client derives them with
   pulsing_xenia's `polyps_max` (12) hard-coded until Task 16. A species with another cap would be
   drawn with the wrong count.
3. **"1 by day".** I kept the brief's first rule, that the largest byte is 255. By day the gain is
   about 1.0 to 1.1, not exactly 1. If the owner wants exactly 1 by day, a threshold rule would be
   needed; it would conflict with "largest byte 255" for a dim day.
4. **The current is also resent** with the first frame on pace after every catch-up or fast
   forward (`sim.rs` passes no previous frame then). This is a few hundred kB once per fast forward
   on the reference tank. Avoiding it would need a change in `sim.rs`, which I do not own.
5. The coral state's face light is not gained, as the brief says nothing about it, so night
   corals still get bytes from 0 to 5. Task 18 may want a gain there too.
6. `diag.html` still checks protocol 4. It was stale before this task and is untouched.
7. The browser tests (`#[ignore]`) were not run. `corals-browser.mjs` reads a structure with the
   old stalk tuple; Task 16 or 22 must adapt it.
