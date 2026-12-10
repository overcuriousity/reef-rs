# Task: hatch the trochus's starter brains (for a faster machine)

> **Superseded 2026-12-10 (owner):** the trochus moves to a detailed rule set with dials and is
> not hatched (`docs/superpowers/specs/2026-12-10-behaviour-rules-design.md`). Do not run this
> task. It stays as the record of why, and of how a forager hatch would be run if a learning
> species ever needs one (resume first).

Written 2026-12-10 on the server, for an agent or person on a faster machine. The owner chose
the hatchery (and only the hatchery) to give the trochus brains that keep it alive.

## Why

Two trochus in the live tank (ids 13434 and 13435, added 2026-12-09 with stock net 0) starve.
Found with the snail check (`crates/reef-core/src/animal/snail_check.rs`) on a copy of the live
tank at day 45.18:

| snail | where | its brain, 600 steps | the trochus rule in its place, 600 steps |
|---|---|---|---|
| 13434 | bottom of the front glass, at the sand | moved 0 fine cells, blocked 600 | crossed into the rock layer, moved, blocked 0 |
| 13435 | rock layer beside the Pocillopora | moved 0 fine cells, blocked 600 | left the coral onto the rock's face, blocked 1 |

The movement code is fine; the brain is not. The stock is a net fitted to the written trochus
rule (`reef seed-forager`), and it copies the rule in only 17 to 27 % of samples. Where it matters it
does not follow: blocked, it pushes the same way forever; where the food tastes better in the
other layer it does not cross. Its recording started on open rock tops and held almost no dead
ends. The stock refitted since (`ab016ac`, depth crossing) frees 13434 in a 60-step check but
not 13435.

The design (`docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md`, section 8)
selects forager brains in a side world by the carbon alive in the snail and its young after a
fixed span; the seed is only the first generation. That hatch has never been run.

## What is ready (on `stage3`)

- `reef hatch --species trochus --water TANK.reef` (`crates/reef/src/hatch/forager.rs`): 16 nets a
  generation (the stock's 8, the naive net, mutants), each living as 4 snails (2 of each sex) for
  25 tank days in the side world; a quarter kept, the rest mutants of them; the best 8 of the last
  generation written to `OUT/stock.bin`. One line per generation: best and median score.
- The side world (owner, 2026-12-10: it holds everything that gives the trochus useful information
  through its life): the coral hatchery's small tank with the `--water` tank's chemistry held,
  copepods at the program's density grazing the same films, a Pocillopora and a Xenia colony on
  their stock nets (not evolving), rock with its face, sand, glass, films, feeder particles, day
  and night. Commit f0023c7.

## Inputs

- The program: `stage3` at or after the commit holding this file. Build in release.
- The tank: a copy of the live tank, format 17, day 45.18, holding the two stuck snails. It is on
  the server at `/home/svc-reef/anim-run/live17.reef` (5.0 MB, readable by the user `svc-reef`;
  copy it with `scp`). It serves twice: as `--water` and as the place of the acceptance check.
  A newer copy of `/var/lib/reef/world.reef` (root only) would do for the water, but the check
  needs the snails 13434 and 13435 where they are in this file.

## Decide before starting (owner)

1. **Generations.** The hatchery's default is 50. On the server one generation (16 nets × 25 days)
   takes about 4.4 hours (40 s per candidate-day on 2 threads, measured 2026-12-10), so 10
   generations about 44 hours there. Recommended: 10, then judge the best and median scores.
2. **The score.** As designed it is the carbon alive after 25 days. The final review of patch 2c
   found that it selects against spawning (a brood costs a female about 18 % of her carbon, the
   young weigh almost nothing by day 25; `docs/handoff-stage3-patch2.md`, "Open for the owner
   after 2c"). Keep it, count the young by number, or lengthen the span. If the score changes,
   that is a code change with its own test before the run.

## Run

```
cargo build --release -p reef
./target/release/reef hatch --species trochus --water live17.reef --generations 10 --seed 1 --out hatch-out
```

- All cores by default (`--threads N` to limit); the result does not depend on the thread count.
- **It cannot resume.** For a forager the command ignores `--resume`, keeps no per-generation log
  and writes `hatch-out/stock.bin` only at the end. Run it detached so that a dropped session does
  not stop it (`systemd-run --user --unit trochus-hatch ...` or `tmux`), or add resume and a
  per-generation stock first (as the coral hatchery has: `hatch-log.jsonl`), test-first.
- Keep the printed generation lines: they go into the changelog.
- Before the long run, time one generation on the machine:
  `--generations 1 --population 4 --days 1` (on the server: 160 s).

## Accept

On the same tank copy, with the hatched stock, for each of its first nets (at least net 0):

```
WORLD=$PWD/live17.reef IDS=13434,13435 STEPS=600 STOCK=$PWD/hatch-out/stock.bin STOCK_NET=0 \
  cargo test -p reef-core --release --lib snail_trace -- --ignored --nocapture
WORLD=$PWD/live17.reef IDS=13434,13435 STEPS=600 \
  cargo test -p reef-core --release --lib snail_by_rule -- --ignored --nocapture
```

(`STOCK` and `WORLD` as absolute paths: cargo runs the test in the crate's directory.)

- Pass: each snail moves (the rule's reference: about 7 and 8 fine cells in 600 steps) and is
  blocked on fewer than half the steps. Report the numbers for both snails and every net checked.
- Then the face check with the new stock installed (it buys two snails of stock net 0):
  `WORLD=$PWD/live17.reef LAMP=1000 FEED=0.18 DAYS=1 cargo test -p reef-core --release --test face_probe -- --ignored --nocapture`.
  Report each snail's line (share on a face, on glass, reserve at the end).
- If net 0 fails and others pass, say which; the owner decides.

## Deliver

1. Copy `hatch-out/stock.bin` to `crates/reef-core/animals/trochus/stock.bin` (the test
   `the_built_in_stock_file_is_what_it_should_be` checks it).
2. Both normal suites (`cargo test -p reef-core --release`, `cargo test -p reef --release`).
3. An entry in `docs/params-changelog.md`: settings, machine and time, the generation lines,
   the acceptance numbers. No parameter changes.
4. Commit and push to `stage3` (the owner's rule: all work goes onto `stage3`).
5. On the server, by the owner or an agent there: deploy (`docs/deploy.md`; the save format does
   not change, a binary swap) and replace the two starving snails, as on 2026-12-09: the keeper
   commands `{"RemoveAnimal":{"id":N}}` and `{"AddAnimal":{"species":"trochus","brain":{"Stock":0},"layer":"Rock","glass":false,"x":X,"y":Y}}`
   on `/api/command` with the key of `/etc/reef/key` as a Bearer header. Check them after a tank
   day or two (`/api/animal/{id}`: place, `reserve_share`).

## Rules that apply

- `CLAUDE.md`: release builds; this is an on-demand long run, never part of the normal suite.
- No simulation parameter changes without the owner (stage 3 rule).
