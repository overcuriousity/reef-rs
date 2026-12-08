# Handoff, 2026-12-08: do the corals adapt to the brighter lamp, and the film run-in

For the machine that runs the long tests. Branch `rock-face-films`, pull request #18. Read
`CLAUDE.md` first: build and test in release only; the normal suite stays under 8 minutes on
the machine in use; the long runs below are `#[ignore]`d probes, never part of the normal
suite.

## Where things stand

- Production (https://reef.overcuriousity.org) runs commit c7e544d of this branch, deployed
  2026-12-08 12:57. Save format 9 (every rock cell has a drawn face). The live lamp was set to
  1000 µmol photons/m²/s at the surface with the new `SetLampStrength` command (default for
  new tanks: 1000, was 500; the Lamp panel has a slider from 100 to 2000).
- The picture is drawn against the lamp at its greatest strength (2000), exposure 8.0; light
  rays as under LED fixtures; no clouds.
- Do not deploy, do not touch the live service, do not touch branch `stage2-hatch`.

## What you need

- Rust stable, this branch checked out, `cargo build --release` works.
- A copy of the real tank. On the production server (the live file is written to a temporary
  file and renamed into place, so a copy taken while the service runs is whole):

  ```
  sudo cp /var/lib/reef/world.reef ~/tank.reef && sudo chown $USER ~/tank.reef
  ```

  Then move it to the test machine and check it: `target/release/reef info tank.reef` (it
  must say 15 colonies alive, "a rock cell is a face, a back and an inside"). The probes set
  the lamp themselves (`LAMP`), so the lamp stored in the copy does not matter.
- Each probe is one process on one core; on a machine with several cores run them side by
  side, each in its own target directory or after one `--no-run` build.

## Test 1: do the corals adapt and benefit? (the owner's question)

`crates/reef-core/tests/coral_probe.rs` loads a tank, sets the lamp's strength, runs whole
tank days and prints, per species and day: colonies alive, host carbon, symbiont carbon,
symbionts per host carbon, reserve, skeleton, the patches' light stress (mean, 90th percentile,
most) and the share of patches at or above the species' bleaching stress (`body.bleach_at`,
0.5); each day also the water's particles, drifting cells and dissolved organic carbon.

**The corals must be fed.** The tank holds no animals yet (stage 3), so nothing else makes
detritus: the keeper's food is the corals' only food beyond a thin background of drifting
cells. The live tank's feeder has had no feeding times since the import on day 51, so a copy
fed as it is starves its corals and says nothing about the lamp. Every run sets `FEED` (grams a
day, two meals at 09:00 and 18:00): 0.18 g is what the tank's own advice (`/api/advice`,
"suggested_g_day") asks for its 15 colonies.

Stage 3 (branch `stage3`, its handoff `docs/handoff-stage3-swarm-rules.md`) brings the animals
that make detritus and that corals catch (copepods now; bristle worms, amphipods and the crab
later) and will rebase onto this branch's work once it is merged. Do not add a stand-in for
their detritus here, and do not change the save format on this branch: stage 3 builds its
format 10 on this branch's format 9. The lamp question is answered here with fed corals; with
the animals in, stage 3's own checks are where the corals' food is judged again.

```
cargo test -p reef-core --release --test coral_probe --no-run
for lamp in 500 1000 1500; do
  WORLD=$PWD/tank.reef LAMP=$lamp FEED=0.18 DAYS=30 \
    cargo test -p reef-core --release --test coral_probe -- --ignored --nocapture > coral-lamp$lamp.txt 2>&1 &
done; wait
```

500 is the old lamp (the comparison), 1000 the new default, 1500 whether more would be better.
One tank day of the live tank takes about 2.5 minutes of one core on the production server.

What "adapts and benefits" means, compared at the same day with the 500 run:

1. The symbionts settle at a lower level instead of falling on: symbionts per host carbon
   flattens out within the run (a real coral holds fewer algae in brighter light). Falling on
   to the remnant is bleaching.
2. The light stress stays below the bleaching stress in nearly all patches: "bleaching" well
   under 5 % and not rising; a few tips at noon are acceptable.
3. Host carbon and skeleton end higher than at 500.

The model adapts only through symbiont density (shed when stressed or expelled by the coral's
network) and the network's behaviour (polyps in or out, expulsion). It has no photoacclimation
of the algae's capacity and no protective pigments; if the corals struggle at 1000 or 1500,
say so with that in mind.

Earlier figures, **unfed and therefore not a fair test** (copy of the live tank, 2026-12-08,
5 days, lamp 500 against 1000, feeder without times), kept only to show the difference food
makes:

| | 500 | 1000 |
|---|---|---|
| Pocillopora skeleton laid down | +0.0108 mol | +0.0135 mol |
| Pocillopora host carbon | −1.9 % | −1.0 % |
| Pocillopora symbionts | +1.0 % | −5.1 % |
| Xenia host carbon | +0.14 % | +0.51 % |
| Xenia symbionts | +0.0 % | −1.5 % |
| alive | 15 of 15 | 15 of 15 |

Day 0 stress: Pocillopora mean 0.076, 90th percentile 0.405, most 0.545, 0.8 % of patches at
or above 0.5; xenia mean 0.130, 90th 0.269, most 0.447, none. Pocillopora lost host tissue at
both lamps because it was not fed. If it still loses tissue when fed, report it: then its light
balance (`par_min` 149 µmol, `maint_host` 0.045 a day) is the next suspect.

## Test 2: the run-in's films (plan Task 7)

The plan is `docs/superpowers/plans/2026-12-08-rock-face-films.md`, Task 7; the targets are in
`docs/superpowers/specs/2026-12-08-rock-face-films-design.md`, "Tuning targets". The probe is
`crates/reef-core/tests/runin_probe.rs` (`FILMS=1` prints, per day, the median and 10th
percentile transmission at 450/550/650 nm of the drawn rock faces and of sand touching water,
and brown/green/red carbon in mg C/m² on faces and sand). Fresh reference tank, seed 7.

```
LAMP=1000 VMAX=4.8 DIATOM=1.56 REF=1 SEED=7 DAYS=30 FILMS=1 \
  cargo test -p reef-core --release --test runin_probe -- --ignored --nocapture > films-30.txt 2>&1
```

(`LAMP=1000` is now the default and may be left out. `VMAX=4.8`: `microbe.kin.photo.vmax`
at the top of the sourced net growth, Mikhail & Gergis. `DIATOM=1.56`: the live rock's diatom
seed, which starts a face at 10 mg C/m², the top of the spec's 3–10.)

Results so far. On the production server this run reached day 22 before it was stopped:

| day | faces T450 median | sand T450 median | brown on faces, mg C/m² | sand brown | silicate µmol/L |
|---|---|---|---|---|---|
| 0 | 1.00 | 1.00 | 10 | 0 | 10.0 |
| 7 | 0.96 | 1.00 | 97 | 12 | 15.4 |
| 10 | 0.93 | 0.98 | 216 | 53 | 13.0 |
| 14 | 0.85 | 0.91 | 377 | 240 | 5.2 |
| 17 | 0.83 | 0.85 | 410 | 339 | 1.5 |
| 19 | 0.82 | 0.81 | 403 | 362 | 0.7 |
| 22 | 0.84 | 0.79 | 358 | 356 | 1.3 |

Against the targets: the shape is right (brown the largest pigment on the faces throughout,
the face film peaks at days 17–19 and fades after silicate runs out at day 17; the sand's film
is still at its strongest, 0.79, on days 21–22; silicate below 2 µmol/L from day 17), but it is
late and faint: ≤ 0.85 on faces only from
day 14 (target days 7–10) and at its strongest 0.82 (target ≤ 0.65). Earlier runs, all 8 days,
for the record:

| run | faces brown, day 0 → 8, mg C/m² |
|---|---|
| lamp 500, defaults | 1.3 → ~4 |
| lamp 500, `DIATOM=1.56` | 10 → 29 |
| lamp 500, `DIATOM=1.56 VMAX=4.8` | 10 → 50 |
| lamp 1000 | 1.3 → 7.1 |
| lamp 1000, `VMAX=4.8` | 1.3 → 22.6 |
| lamp 1000, `VMAX=4.8 DIATOM=1.56` | 10 → 131 |

What is left of Task 7, in order:

1. Finish the 30-day run above; record days 23–30 (does the film fade back to ≥ 0.85, or does
   green take over?).
2. If the targets are still missed with sourced values, Task 7 step 3 applies: stop and report
   to the owner with the tables. Levers outside the spec's list that were named to the owner:
   `microbe.k_detach` (0.2/day, an assumption: cells leaving surfaces), `light.quantum_yield`
   (0.10; at most about 0.125), `light.back_share`. Change one lever per run.
3. Once values are agreed: set them in `crates/reef-core/params/default.toml` with sources,
   add a dated entry to `docs/params-changelog.md` with the tables, rerun the stage gates once
   (`cargo test -p reef-core --release --test gates -- --ignored --nocapture`), record them in
   `docs/gates-stage2.md`, run the normal suite (both crates, under 8 minutes), commit "Tuned:
   the diatom film shows by day N and fades by day M", push.

## Reporting back

Put the tables of both tests (per species and day for Test 1, per day for Test 2) in a comment
on pull request #18, with the verdict on the three adaptation criteria. Commit only what the
plan asks for (Task 7's values, changelog, gates); the probes' raw output does not belong in
the repository.

## Open with the owner

- The corals look pale lilac: under this blue lamp their colour forms' pigments are faint, and
  the picture adapts only half way to the lamp (`ADAPTATION` 0.5 in `client/js/palette.js`, a
  choice of 2026-12-07). Screenshots at 0.7 and 0.85 lost most of the blue cast but the corals
  stayed pale. Stronger pigments, or pigments and fluorescence that answer to light, are a model
  change for the owner to decide.
- The client timing check `forming_the_longest_tank_takes_under_half_a_second` fails while the
  machine is busy (500 ms limit) and passes when it is idle.
- Not done: the speed gate (ignored) and the final whole-branch review of plan Task 8.
