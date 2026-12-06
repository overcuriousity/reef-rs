# Handoff to the desktop, 2026-12-06 (evening)

For the session that continues stage 2's simulation track on the owner's desktop. The place to start
is `docs/handoff-2026-12-06.md` (state of the whole, the owner's goal, the order of work); this file
holds the simulation track's detail. Plan C1 (corals in the view) is built and described there.

## State

- This work (branch `claude/cool-ritchie-xwznbk`) is merged into `master` and into the C1 branch.
  Both normal suites passed there: 756 tests, 1 min 43 s on the cloud machine (`cargo test -p reef-core --release`, `cargo test -p reef --release`).
- **World files are format 7.** `worlds/reference-seed7-stage2b.reef` is still format 6 and is carried
  over by the first command below; nothing in `worlds/` was replaced.
- **The corals' body changed today** (`docs/params-changelog.md`, "coral physiology against the
  sources"): higher ceiling of fixation and corrected upkeep for Pocillopora, a limit of the reserve,
  a weaker dependence of the skeleton on saturation, a remnant of symbionts. `skel_fill` is 0.17. New
  cells take symbionts from their neighbours.
- **Both stocks in the program are stale.** They were hatched under the old body and hold their polyps
  mostly in; under the new values that costs about a third of the possible fixation
  (`docs/gates-stage2.md`, last section).
- Nothing of the cloud session's scratch files is needed. Every run below starts from the repository.

## Open with the owner

1. **`maint_host` 0.045 for Pocillopora, where 0.08 was approved.** The author's comparison behind 0.08
   was wrong (changelog, point 2). Confirm 0.045 or set another value.
2. **The feeding share:** the parameter is still 0.02; the runs used `--feed-share 0.3`. The owner
   wants it raised and has not named a number. The day's food at 30 % is a third of the tank's daily
   nitrogen cycle.
3. **Phosphate limits coral growth** at the tank's 0.15 to 0.45 µmol/L. Either the tank should hold more
   (what keepers do: 0.2 to 1), or the corals' uptake constants are too high. The paper for the
   constants did not open (Godinot et al. 2009).
4. **The tank cycles a third of its nitrate every day** through the films; nitrite (0.5 to 0.7 µmol/L)
   is its by-product. No source for the films' turnover exists. Realistic or not is undecided.
5. **Spec section 7 names xenia's seeded behaviour as "pulsing by day, still at night".** The opened
   source says real xenia pulses over 95 % of the time, night included (Kremien et al. 2013). The spec
   should follow the animal.

## What to do, in order

1. **Rework the hatchery** (spec sections 7 and 8, decided 2026-12-06; nothing of it is built):
   - the side world gets the reference tank's conditions: its current at a frag's place (0.25 to
     0.33 m/s), its lamp, its water (`--water`, `--water-log` exist);
   - the first generation holds a seeded network beside the naive one. A reflex is made by hand:
     the network is one hidden layer (`reef_core::net::Net`), inputs in `coral/brain.rs` (`CIN_*`).
     Pocillopora: polyps out; xenia: polyps out and pulsing. Which behaviours exactly is a short design
     question for the owner;
   - the hatch log states whether the stock kept the seeded behaviour;
   - the score is tissue plus reserve, and the reserve now stops at its limit: decide whether the score
     needs more (skeleton, or cells gained).
2. **Hatch both species once** under the new body (about 3 hours each at 3 threads on the cloud
   machine for 50 generations; `--resume` takes up a stopped run).
3. **One long check**, 100 tank days or more, as in `docs/gates-stage2.md`, "The check: a grown xenia".
   What it has to show: growth of both species, no deficit after growth, the reserve at its limit and
   what the released carbon does to the water, nitrite's daily mean, and stock against naive.
4. Then Plan C3: the stage 2 gates and report.

## The hatchery rework, built on the desktop (2026-12-06, late)

- Built, both normal suites pass. `reef hatch --water <tank>` now gives the side world the tank's
  parameters and lamp and sets the frag where the small tank's current and noon light are nearest
  those of the tank's frag place (the tank: 0.334 m/s, noon light 297 to 299 as the largest on the
  frag's cells; the hatchery's place: 0.334 m/s, 273). The side world is still the small tank, not
  the reference tank itself: hatching in the reference tank was timed at about 5 hours a species.
- The first generation holds a seeded network (`coral::brain::seeded_net`): polyps out at all hours,
  pulsing at all hours for xenia, drawn in on touch. Pocillopora's "out at all hours" is from memory,
  no source was opened.
- The log's lines hold the best frag's extension and pulsing, lit and dark; the last line compares
  the seeded network with the stock ("kept" is within a quarter of the seeded network's value).
- The score is unchanged (tissue plus reserve).
- **One short hatch of each species** (20 generations, 24 networks, 5 days, seed 1, 20 minutes for
  both; water: the fed day's mean recorded in the earlier Pocillopora hatch log, drifting cells and
  temperature of the migrated reference tank). Logs: `docs/hatch/<species>/hatch-log-seeded-short.jsonl`.
  The stocks are not in the program.

  | | Seeded network | Stock's best after 20 generations |
  |---|---|---|
  | Xenia, polyps out, lit / dark | 0.95 / 0.91 | 0.37 / 0.27 |
  | Xenia, pulsing (mean over all patches), lit / dark | 0.24 / 0.24 | 0.06 / 0.07 |
  | Xenia, score, mmol C | 6.55 | 7.53 |
  | Pocillopora, polyps out, lit / dark | 0.95 / 0.91 | 0.61 / 0.11 |
  | Pocillopora, score, mmol C | 3.90 | 4.39 |

  **Both stocks left the seeded behaviour**, and the scores were still rising. Under the simulation's
  laws it pays xenia to hold its polyps mostly in and pulse little, and Pocillopora to draw in at
  night and partly by day. By the spec that is a finding about the body or the world, not yet traced.

## The trace, the owner's two decisions and the second short hatch (2026-12-06, night)

- **Why the stocks left the seed** (`docs/params-changelog.md`, last section): a touch took 2 % of a
  patch's tissue times its extension, which no reflex avoids; and feeding brought 1 % of the carbon
  budget, so nothing paid for polyps out at night.
- **Decided by the owner:** a touch in the hatchery takes no tissue until stage 3 (spec section 8);
  Pocillopora's `clearance` is 1.0e-4 (was 1.0e-5), xenia's stays; night pulsing is left as it is; the
  seed follows the animal (spec section 7, which closes open point 5 above).
- **Second short hatch** of both species under these (20 generations, 24 networks, 5 days, seed 1, same
  water). Logs: `docs/hatch/<species>/hatch-log-seeded-short-2.jsonl`. The stocks are not in the program.

  | | Seeded network | Stock's best after 20 generations |
  |---|---|---|
  | Xenia, polyps out, lit / dark | 0.95 / 0.91 | 0.98 / 0.97 |
  | Xenia, pulsing (mean over all patches), lit / dark | 0.24 / 0.24 | 0.24 / 0.24 |
  | Xenia, score, mmol C | 8.23 | 8.29 |
  | Pocillopora, polyps out, lit / dark | 0.95 / 0.91 | 0.98 / 0.97 |
  | Pocillopora, score, mmol C | 4.79 | 4.85 |

  **Both stocks kept the seeded behaviour.** Two things the short run does not settle:
  - The 5-day probe scored xenia with half pulsing above full pulsing (8.51 against 8.27 without
    touches). 20 generations did not move the pulsing; a full hatch may.
  - The dark extension rose from 0.91 to 0.97: the stocks draw in less at a touch than the seed. A touch
    that costs nothing selects against the reflex, as expected until stage 3.
- **Still to do:** the full hatch of both species (50 generations, 32 networks, 10 days: about 1.1
  hours a species alone on the desktop's 12 threads), the stocks into the program, then the long
  check. The long check also has to show what a Pocillopora that catches ten times as much does to the
  tank's particles and drifting cells.
- **Not simulated, found on the way:** xenia takes up dissolved organic carbon, 15 times its particle
  uptake (Bednarz et al. 2012).

## Commands (tried on 2026-12-06 from a clean directory, up to the first steps of the run)

    cargo build --release
    cargo build --release --manifest-path tools/place-frags/Cargo.toml
    cargo build --release --manifest-path tools/probe-frags/Cargo.toml

    target/release/reef migrate worlds/reference-seed7-stage2b.reef --out base.reef --settle-days 0
    tools/place-frags/target/release/place-frags base.reef check.reef 0:stock0 1:stock0 0:naive 1:naive
    target/release/reef run check.reef --days 10 --threads 4 --feed-share 0.3 --log log-01 --out c01.reef
    python3 tools/coral_readout.py log-01

    target/release/reef hatch --species pulsing_xenia --generations 50 --days 10 --seed 1 \
        --water c01.reef --water-log log-01 --out hatch-xenia
    tools/probe-frags/target/release/probe-frags run c01.reef c01.reef 1 1.0 out 1 2 3

- `migrate` prints "NOT SETTLED" with `--settle-days 0`; that is expected, the tank is only carried over.
- Species indices: 0 Pocillopora, 1 xenia. `stockN` is the N-th network of the program's stock.
- A run in pieces of 10 days loses at most one piece if the machine stops. About 13 ms a step with
  three colonies on the cloud machine (20 minutes for 10 tank days).
- `probe-frags run` lets the corals live one day alone in held water; `PROBE_N=4` and `PROBE_P=4`
  multiply its nitrogen and phosphate; modes `own` and `out` (polyps fully out).
- A new stock goes to `crates/reef-core/species/<name>/stock.bin`, its log to `docs/hatch/<name>/`.

## Sources

Read in full on 2026-12-06 and named in the species files: Lyndby et al. 2020; Schrameyer et al. 2014
(Table S1); Ulstrup et al. 2011; Comeau et al. 2014, 2017; Cohen et al. 2016; Marubini et al. 2001;
Galli and Solidoro 2018; Titlyanov et al. 1996; Hoegh-Guldberg and Smith 1989; Davy et al. 2012;
Jones 1997; Kremien et al. 2013; Rosset et al. 2017.

Did not open; the owner offered to supply them. In order of use:

1. Godinot et al. 2009, doi 10.4319/lo.2009.54.5.1627: nutrient uptake constants (open point 3).
2. Lesser et al. 1994, doi 10.1016/0022-0981(94)90034-5: P. damicornis photosynthesis against flow.
3. Comeau et al. 2013, doi 10.4319/lo.2013.58.1.0388; Langdon and Atkinson 2005,
   doi 10.1029/2004JC002576: skeleton against saturation.
4. Tremblay et al. 2012, doi 10.1242/jeb.065201; Stimson 1987, Bull. Mar. Sci. 41:889: carbon budget
   and lipid stores (the reserve's limit).
5. Gattuso, Allemand and Frankignoulle 1999, doi 10.1093/icb/39.1.160: light and dark calcification.

Hobby and manufacturer pages (feeding amounts, nutrient targets, nitrite in mature tanks) are known
from search snippets only; no number rests on them.

## Known and left

- Xenia's `o2_excess_max` and `maint_host` are unchanged for want of a measurement.
- A tank migrated to format 7 whose colony holds more reserve than its limit gives the surplus to the
  water in the first coral step.
- The minor points deferred in `docs/handoff-2026-12-06.md` still stand.
