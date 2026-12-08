# Handoff, 2026-12-08: fed corals do not grow tissue, and they do not adapt to light

For a fresh session, on purpose: the owner wants these two problems looked at without the
previous session's assumptions. What follows are measurements, ways to reproduce them and
places in the code. The hypotheses at the end are candidates. They are not ranked and none of
them has been tested; check them, or find another cause.

Read `CLAUDE.md` first. Build and test in release only. Multi-day tank runs are `#[ignore]`d
probes, run on demand, never part of the normal suite (which stays under 8 minutes). Do not
touch the live service or branch `stage2-hatch`. Work on a branch of your own from
`rock-face-films` (pull request #18), or from `master` once #18 is merged.

## The two problems (owner's words: "core problems")

1. **Tissue does not grow, even with a full reserve.** Fed corals pile up carbon in their
   reserve, yet their host tissue stays flat or shrinks slightly.
2. **The colonies do not adapt to light.** At a stronger lamp a growing share of each colony
   sits above the bleaching stress, sheds its symbionts and keeps shedding them; the share does
   not fall back over the days.

## Context

- The tank holds no animals yet. Stage 3 (branch `stage3`, handoff
  `docs/handoff-stage3-swarm-rules.md`) brings copepods, which corals catch, and later
  worms, amphipods and a crab, which make detritus. Until then the keeper's food is the corals'
  only food beyond a thin background (drifting microbes about 1.6 µmol C/L, particles about
  0.4 µmol C/L in the live tank). **Every coral test must therefore feed**; an unfed run only
  shows starving corals. (The previous session made exactly that mistake first.)
- Since 2026-12-08 the default lamp is 1000 µmol photons/m²/s at the surface (was 500). The
  live tank runs at 1000. Most coral tissue gets about 170–230 µmol at noon at lamp 1000, the
  upper tips up to about 800 (from `crates/reef-core/tests/light_probe.rs`).
- Each species' behaviour comes from a neural network: `crates/reef-core/src/coral/brain.rs`
  (inputs `CIN_*`: light, mean light, flow, food, touch, foreign, …; outputs `COUT_*`: extend,
  feed, attack, mucus, expel, spawn, pulse). Each species ships 16 stock networks
  (`crates/reef-core/species/<name>/stock.bin`), bred by the hatchery (`docs/hatch/`,
  `docs/closing-hatch.md`). The stocks were bred before the lamp change, the rock-face change
  and the current feeding conditions.

## The measurements

The probe is `crates/reef-core/tests/coral_probe.rs`:

```
WORLD=tank.reef LAMP=1000 FEED=0.18 DAYS=10 \
  cargo test -p reef-core --release --test coral_probe -- --ignored --nocapture
```

- `FEED` is grams a day, given in two meals at 09:00 and 18:00. 0.18 g is what the tank's own
  advice suggests for its 15 colonies.
- The probe prints, per species and day: colonies alive, host carbon, symbiont carbon,
  symbionts per host carbon, reserve, skeleton, the patches' light stress (mean, 90th
  percentile, most) and the share of patches at or above `body.bleach_at`. It also prints the
  water's particles, drifting cells and dissolved organic carbon per day.
- The tank was a copy of the live tank at day 57.6 (8 Pocillopora damicornis, 7 pulsing xenia).
  Get one with `sudo cp /var/lib/reef/world.reef ~/tank.reef` on the production server. The
  file is written to a temporary file and renamed into place, so a copy taken while the
  service runs is whole.

Fed, lamp 1000, 10 days:

| day 0 → 10 | Pocillopora (8) | xenia (7) |
|---|---|---|
| host carbon, mol C | 0.15661 → 0.15580 (−0.5 %) | 0.14822 → 0.14988 (+1.1 %) |
| reserve, mol C | 0.00227 → 0.00976 (× 4.3) | 0.0260 → 0.0390 (× 1.5) |
| skeleton, mol | 1.09703 → 1.12528 (+0.028) | — |
| symbiont carbon, mol C | 0.02934 → 0.02637 (−10 %) | 0.010019 → 0.009855 (−1.6 %) |
| patches ≥ bleaching stress | 4.3 % → 11 % (day 1) → 15 % (day 3 on, flat) | 5.5 % → 16 % (rising until day 9) |
| stress, 90th percentile | 0.453 → 0.571 | 0.326 → 0.511 |
| alive | 8 → 8 | 7 → 7 |

The symbionts fell about 0.0003–0.0004 mol C a day for the whole run, slowing slightly near
the end.

Unfed, for comparison (same tank a few hours earlier, 5 days):

| | lamp 500 | lamp 1000 |
|---|---|---|
| Pocillopora host | −1.9 % | −1.0 % |
| Pocillopora skeleton | +0.0108 mol | +0.0135 mol |
| Pocillopora symbionts | +1.0 % | −5.1 % |
| xenia host | +0.14 % | +0.51 % |

Not yet measured: **fed at lamp 500** (the fair comparison for problem 2). Run it first, with
the same tank and `FEED=0.18`. A longer fed run (30 days at 500, 1000 and 1500) is described
in `docs/handoff-2026-12-08-coral-light-and-films.md`, Test 1.

The live colony inspector (`/api/colony/1`, Pocillopora, lamp 1000, unfed) showed these mean
network outputs: extend 0.98, feed 0.91, expel 0.0, mucus 0.08. The mean inputs were light
3.46, food 0.04, reserve 0.14, stress 0.19.

## Where in the code

`crates/reef-core/src/coral/body.rs` holds one colony's step, in numbered stages:

- fixation, light stress and the shedding of symbionts (stage 4, around line 440): stress rises
  with the share of absorbed photons not used (`ros_k`), falls with `repair`, and above
  `bleach_at` symbionts leave at `bleach_rate`;
- feeding (stage 6);
- symbiont growth (stage 5);
- costs and starvation (stages 7 and 8);
- tissue building (around lines 520–585): tissue is built from the reserve and given to each
  patch in proportion to its `host_room`;
- skeleton (stage 12);
- the reserve's upper limit `reserve_max` (stage 14): what lies beyond it leaves as dissolved
  organic carbon.

Find out what sets `host_room` and when it is zero. Light needs are worked out in
`coral/needs.rs` (`par_min`, `par_stress`). The species' values, each with its source, are in
`crates/reef-core/species/<name>/species.toml`. Growth of the colony's form is in
`coral/skeleton.rs`, `coral/soft.rs` and `coral/frag.rs`.

## Candidate causes (not ranked, none tested)

From the owner:

- something missing from the simulation;
- something that resolves with stage 3 (food from animals);
- the corals' networks were bred under conditions that no longer hold: the old lamp, the old
  rock, no feeding.

Others worth ruling in or out:

- the rule that hands built tissue to patches, for example no room unless the colony's form
  grows, while the form waits for something else;
- nitrogen or phosphorus at the moment of building;
- the reserve's cost or upper limit;
- the stress balance: `ros_k`, `repair` and `bleach_at` against the light at the tips;
- missing photoacclimation: real symbionts lower their pigment and capacity in bright light,
  and corals make protective pigments; the model has neither, as far as known.

For each cause found, say whether it is a fault, a missing piece, or a value to tune with a
source. Report back to the owner before changing the model.

## Reporting

- Write the findings, with numbers and reproduction commands, in a document under `docs/`.
- Link it in a comment on pull request #18, or on the pull request of your own branch.
- Do not deploy.
