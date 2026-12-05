# Handoff: settling the run-in (2026-12-03)

Written for the agent that continues this work on a faster machine. Read this, then
section 13 ("Chemistry is right") and the stage 1 details of
`docs/superpowers/specs/2026-12-02-reef-rs-design.md`.

## The goal

Stage 1 cannot close until the tank runs itself in the way a real live-rock tank does.
The owner's release criterion, taken from reef-keeping practice:

1. Ammonia and nitrite below detection for several days. Hobby kits detect roughly
   0.05 mg/L, which is about 3 µmol/L ammonia and 1 µmol/L nitrite.
2. A dose of 1 mg/L ammonia (0.055 mol/m3) is cleared within about 24 hours without
   ammonia or nitrite piling up.
3. This happens somewhere between week 2 and week 8. The run-in ends on the first day the
   criteria are met, not on a fixed day.

During the run-in nothing is fed, a tenth of the water is changed every week
automatically, and no ammonia is dosed (that belongs to the dry rock start, a later
stage).

## The agreed plan, with a hard limit

The owner agreed to this order and wants it settled quickly so stage 2 can start:

1. Run the dose test on day 20 and on day 28. If it clears, write the gate as "criteria
   met between week 2 and week 8" and this is done.
2. If not, calibrate **one** figure against the dose test: how much the nitrifiers process
   per unit of biomass (`microbe.kin.amm_ox.vmax` and `microbe.kin.nit_ox.vmax`, both
   marked "assumption"). Two or three runs.
3. If that fails too, **stop tuning**. Record the gap as a known deviation in
   `docs/gates-stage1.md`, set the gate to what the model does reliably, and move on.

Do not start new lines of investigation beyond these three steps without asking the owner.

## The tool

`crates/reef-core/tests/runin_probe.rs` runs one unfed live-rock tank (smallest tank,
seed 11), prints the water values and strain totals per day, then doses and prints two
days of the dose test. Switches are environment variables, listed at the top of the file.

```
LEAN=1 DEAD=100 MORT=0.02 DAYS=20 cargo test -p reef-core --release --test runin_probe -- --ignored --nocapture
```

On the 4-core cloud machine one tank day took about a minute when a run had the cores to
itself. Several runs side by side slow each other down.

## What has been measured

All runs: smallest tank, seed 11, concentrations in µmol/L.

**Default parameters as committed** (`live_rock.c` strong, `dead_c` 20, mortality 0.05),
56 days: no ammonia or nitrite rise at the start, nitrifiers shrink the whole time
(ammonia oxidisers to a quarter, nitrite oxidisers to under a tenth). Day 56: ammonia 0.2,
nitrite 3.4 and rising. Dose test failed: ammonia 55 → 28 after 24 h, nitrite up to 31.

**Weak starting films and more dead material** (`LEAN=1 DEAD=100`), 56 days, with
mortality 0.02 and 0.05 (nearly identical):

| Day | Ammonia | Nitrite | Nitrate | Silicate |
|---|---|---|---|---|
| 0 | 0 | 0 | 16 | 10 |
| 4 | 1.3 | 26 | 30 | 14 |
| 12 | 0.3 | 4–5 | 95 | 15 |
| 20 | 0.1 | 1.2–1.6 | 80 | 9 |
| 32 | 0.2 | 2–3 | 35 | 1.4 |
| 56 | 0.2 | 2.8–3.4 | 21 | 2 |

- The die-off spike appears and corrects itself; the diatom bloom ends when silicate runs
  out; cyanobacteria and green algae follow; all eight strains are alive on day 56.
- Nitrifiers peak around day 12–20 (ammonia oxidisers 4.4e-4, nitrite oxidisers 1.2e-4
  mol C at mortality 0.02) and then shrink by 2–3% a day to 2.1e-4 and 5.0e-5 on day 56.
- Dose test on day 56 failed in both: ammonia 55 → 22 (mortality 0.02) or 26 (0.05) after
  24 h, nitrite 3 → 17.
- Film density at the surfaces sits at the grazing shelter value (median 55 for
  `graze_refuge` 50).

**Not yet measured:** the dose test on day 20 and day 28 (step 1). The runs were started on
the cloud machine and stopped for this handoff.

## What is understood

- The shrinking of unfed nitrifiers is realistic. Measured loss rates of starving
  nitrifiers are about 1.7% a day for ammonia oxidisers and 2.9% a day for nitrite
  oxidisers (Prolonged starvation and subsequent recovery of nitrification process in a
  simulated photovoltaic aeration SBR, found 2026-12-03; abstract only). So a tank left
  unfed for eight weeks losing capacity is not a model fault; testing on day 56 was the
  wrong moment.
- The dose test needs about twice the ammonia oxidation and about three times the nitrite
  oxidation that the day-56 tank has. The day-20 tank has roughly that much more nitrifier
  biomass, which is why step 1 may already pass.
- Nitrite resting at 2–3 µmol/L instead of under 1 is a separate open point. It may end up
  as a documented deviation.

## Defaults to set once the evidence is in

These are still at their old values in `crates/reef-core/params/default.toml`:

| Parameter | Now | Candidate | Why |
|---|---|---|---|
| `live_rock.c` | [0.5, 0.25, 5, 5, 0.5, 0.2, 0.2, 0.2] | [0.1, 0.05, 2, 2, 0.2, 0.1, 0.1, 0.1] | shipped rock carries weakened films |
| `live_rock.dead_c` | 20 | 100 | gives the die-off spike that feeds the nitrifiers |
| `microbe.mortality` | 0.05 | 0.02 | matches the measured loss of starving nitrifiers |

Every parameter change needs its unit and source in `default.toml` and an entry in
`docs/params-changelog.md`.

## What to do after the run-in passes (or step 3 is reached)

1. Rewrite `gate_cycle_sequence` in `crates/reef-core/tests/gates.rs` as the run-in gate
   (criteria above, including the dose test). It still describes the old fed dry-rock
   scenario.
2. Rerun all gates and rewrite `docs/gates-stage1.md`, which records results from before
   these rule changes. Command is in that file. The worst-case speed gate must be measured
   on the owner's machine.
3. Run the reference tank (432 cells long) once on the new rules; only the smallest tank
   has been run.

## Open points not part of this task

- Film density pinned at the grazing shelter value (an artefact).
- Glass is not a surface for algae yet (needs a design decision).
- With minerals always ideal, the doser could simply hold calcium, alkalinity and
  magnesium at their ideal values.
- Server, stream and view are specified but not built; their plans are not written.

## Working rules

- Branch `claude/determined-lamport-lvft9e`; no pull request unless the owner asks.
- Check every scenario against real reef-keeping practice before tuning anything.
- State what is verified and what is recalled; do not present unverified figures as fact.
- No extra guides or documents unless asked.
- `cargo test -p reef-core` must stay green. `save::tests::failed_save_keeps_the_old_file`
  fails only when run as root.
