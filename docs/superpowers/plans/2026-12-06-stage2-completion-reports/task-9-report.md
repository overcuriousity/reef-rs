# Task 9 report: the corals' need for phosphate

Status: DONE_WITH_CONCERNS
Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-abc9a58e9e96a85aa, branch `worktree-agent-abc9a58e9e96a85aa`, based on fb06b6c (the worktree started at e361680; I reset it to fb06b6c before reading or editing anything, and the coordinator fast-forwarded it too).
Commit: a636e87 "The corals reach three times as far for phosphate: growth at 0.3 µmol/L is at least four fifths of growth at 2 (author's call until Godinot et al. 2009 is read)"

(This file belongs at /home/user01/Projekte/reef-rs/.superpowers/sdd/2026-12-06-stage2-completion/task-9-report.md. The worktree isolation refused writes to the shared checkout, so it was written here instead.)

## What was built

- A new species number, `body.po4_reach` (both species 3.0). It multiplies the phosphate term of the uptake reach in `coral/body.rs::prepare`: `po4_reach * reach * c² / (c + k_po4)`. Nothing else in the body changed.
- `coral/species.rs`: the field, and it is checked as above zero.
- `save/v7.rs`: **the upgrade only** (no frozen type changed). `Body::upgrade` takes `po4_reach`; `SpeciesDef::upgrade` gives a known species the program's value and an unknown one 1.0 (diffusion alone). Three small hunks; Task 10/11 also edits this file, so expect a trivial merge there.
- Both species TOMLs: `po4_reach` after `k_po4`, with source text.
- `docs/params-changelog.md`: one entry appended to "2026-12-06: the completion of stage 2".
- Test `growth_at_0_3_umol_phosphate_is_at_least_four_fifths_of_full` in `body.rs`, with the helper `tissue_gained_at`. It uses one patch per species (Pocillopora `one_patch`, xenia `crown_patch`), PAR 600, 0.1 m/s, the test water's food, TAN 5 and nitrate 10 µmol/L, tissue at half, reserve at 0.8 of its limit. It runs 200 steps at 0.3 and at 2 µmol/L phosphate and checks every budget for closed books.

No pinned world hash changed: both suites passed without any change to one.

## Sources (step 1)

- Godinot et al. 2009 (Limnol. Oceanogr. 54:1627): **did not open** (Wiley returned 403). Only the abstract was seen in search results: uniphasic saturation in host and zooxanthellae.
- Opened on 2026-12-06:
  - Godinot et al. 2011, J. Exp. Biol. 214:2749 (results text; Table 1 is an image and did not come through). Uptake is Michaelis-Menten and greatest at 3 µmol/L, tested from 0 to 4. The half-saturation for phosphate is 2 times that for ammonium, and the greatest rate is half.
  - Godinot et al. 2011, PLoS One 6:e25024. It says 3 µmol/L "corresponded to the plateau" of the concentration-dependent uptake in Godinot 2009.
  - Ezzat et al. 2016, Sci. Rep. 6:31768 (PDF). P. damicornis took up N and P in a ratio of about 9. Corals of five species, Heteroxenia among them, were kept for weeks at under 0.1 µmol/L phosphate. Rates are given per mg protein, in figures only.
  - Godinot 2012 thesis (abstract only).
- No source for coral tissue C:P opened. Ferrier-Pagès et al. 2016 (Ecol. Monogr.) did not open.

## Why the reach (step 3)

Probe, at k_po4 values from 1e-4 down to 0 (ratio = tissue gained at 0.3 / at 2):
- Pocillopora: 0.668, 0.699, 0.710, 0.716
- xenia: 0.304, 0.364, 0.386, 0.398

So `k_po4` alone cannot do it, as the spec warned. `k_po4` stays 1e-4: Godinot 2011 even suggests it should be higher, not lower.

The phosphorus per carbon grown is `inventory::BIOMASS_P_PER_C`. All coral tissue is booked at it (`biomass_elements` in world.rs, drift.rs, brain.rs and others). A coral-specific ratio would mean rebuilding the books across files that are not mine, and no source gave a value.

That left the reach. Probe of `po4_reach`:

| po4_reach | Pocillopora | xenia |
|---|---|---|
| 1 | 0.668 | 0.304 |
| 2 | 0.812 | 0.586 |
| 3 | 0.955 | 0.868 |
| 4 | 1.0 | 1.0 |

Growth at 2 µmol/L does not change with the reach: it was not limited by phosphate there. I chose 3.0, the smallest round value that passes both species.

## TDD evidence

- RED: `cargo test -p reef-core --release --lib growth_at_0_3` failed before the change with `pocillopora_damicornis: 1.4398412400353118e-6 at 0.3 µmol/L against 2.1551623650352576e-6 at 2` (ratio 0.67, which is what the spec predicted).
- GREEN after the change: the same test passes, as part of the full run below.

## Full suites (release)

- `cargo test -p reef-core --release`: 489 passed, 0 failed, 9 ignored (plus empty doc and ignored-only targets).
- `cargo test -p reef --release`: 294 + 2 + 30 + 2 + 8 + 10 + 1 + 45 passed, 0 failed; 1 min 13 s in total. No warnings.

## Concerns

1. **No physical basis.** `po4_reach` 3 means the tissue takes up phosphate three times faster than diffusion through the model's boundary layer allows. It is a fit to the owner's target and has no physical source. With the model's boundary layer (0.5 mm at 0.1 m/s) and its one diffusivity (2e-9 m²/s), no form of uptake reaches the target while diffusion still limits it.
2. **The sources lean the other way.** The opened sources point the other way from "lowering the need". Godinot 2011 is titled "High phosphate uptake requirements", and the uptake keeps rising up to 3 µmol/L. The model now meets the need of full growth below 1 µmol/L. This is recorded in the changelog.
3. **Fields beyond my files.** A new Body field touched `species.rs` and `save/v7.rs` (the upgrade only). A format-8 save written before this commit would lack the field. None has been released (production is format 7) and there is no format-8 fixture.
4. **More phosphate taken from the tank.** At low phosphate the corals now take up to 3 times as much from the water. The run-in, dose test and long tank runs (the controller's closing track) will show what that does to the tank's phosphate.
