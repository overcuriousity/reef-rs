# Handoff: stage 3, patch 4 (Aiptasia) and the cause search of patch 3's findings

Branch `claude/intelligent-mayer-c3221n` (2026-12-11 to 12-19). Both pieces of work are done:
the cause search (section 1) and patch 4, Aiptasia (sections 2 and 3). What is left are the
owner's open decisions (section 3).

## 1. The cause search of patch 3's findings (owner approved the multi-day runs, 2026-12-11)

The 30-day check of patch 3b (`docs/gates-stage3.md`, patch 3b) left open findings: Tisbe stay
near 4 k where the tank before 3a booms to 75 to 95 k; the worms fall to about 530 by day 20 and
then boom, still rising at day 30; the hiding fix for the amphipods and Tisbe (1 % out at noon,
5 % at midnight) has not been seen in a run. The runs below are meant to separate the suspects
named in the handoff of patch 3: the smaller store of dead material after paying the worm and
amphipod seeds, the two new eaters of that store, and the code changes of 3b (mating by
neighbourhood, among others).

**Done 2026-12-13** on the owner's machine, each run once: results and findings in
`docs/gates-stage3.md`, "Patch 3: cause search (2026-12-13, run once)". No value was changed;
the owner decides. Follow-up the same day: a new tank's animals now come on top of the dead
material (owner: "the approach which best reflects reality"); the Tisbe outside cannot hide
because most stand on the side panes, which have no pool. Owner: panes are real (copepods on
aquarium glass are a common sight); the 1 % target is dropped for Tisbe, nothing changed.
Before that, the cloud session's container was reclaimed while idle three
times and the runs died with it (they reached day 1.5 to about 6).

The design is a 2 × 2 over the default tank (`reef new --seed 7 --start-unix 0`), fed 0.18 g a
day, lamp 1000:

| tank | rock POM at day 0 (mol C) | worms and amphipods | days |
|---|---|---|---|
| `now` (the program as it is) | 0.292 | seeded | 60 (does the tank settle?) |
| `noeat-full` | 0.434 | none | 30 |
| `noeat-reduced` | 0.291 | none | 30 |
| `eat-full` | 0.435 | seeded | 30 |

`noeat-full` against the tank before 3a shows what the code changes alone do; the two `noeat`
tanks separate the store; `now` against `eat-full` separates it with the eaters present; the
eaters' effect is read at equal stores. Caveat: scaling `live_rock.dead_c` scales the nitrogen and
phosphorus the run-in starts with as well, so the store's effect includes that.

Tools (both `#[ignore]`d, in `crates/reef-core/tests/detritus_probe.rs`): `make_variant` writes a
tank with `DEAD_C_SCALE`, `WORMS`, `AMPHIPODS`; `detritus_probe` runs one (`SAVE=path` writes the
tank at the end, for a run in legs). From the repository root:

```bash
for v in now:1.0:1 noeat-full:1.0:0 noeat-reduced:0.6727:0 eat-full:1.327:1; do IFS=: read n s e <<< "$v"; OUT=$PWD/$n.world DEAD_C_SCALE=$s WORMS=$e AMPHIPODS=$e cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture make_variant; done
```

```bash
for n in now noeat-full noeat-reduced eat-full; do d=30; [ $n = now ] && d=60; RAYON_NUM_THREADS=2 WORLD=$PWD/$n.world DAYS=$d FEED=0.18 LAMP=1000 cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture detritus_probe > $n.log 2>&1 & done; wait
```

`make_variant` prints the rock POM at day 0; check it against the table. Results go into
`docs/gates-stage3.md` as "Patch 3: cause search", with findings for the owner; no value is
changed for them without the owner.

## 2. Patch 4: Aiptasia, the design round (done; history)

The sponge is deferred to after stage 3 (owner, 2026-12-11; cast design, sections 3 and 6). Sources
on how far Aiptasia, the sponge and xenia move: `docs/tasks/2026-12-11-sessile-movement-sources.md`.
Xenia stays as built (owner).

**Decided by the owner (2026-12-11/12):**

- Aiptasia is an interesting species in its own right, not only a pest; what interests the owner
  is **its behaviour you can watch and its life cycle**. It stays the cast's nuisance, removed with
  Remove, with a chance of regrowth from a foot piece (framework design, section 9).
- **The nuisance is the sting (option b):** corals beside it take tissue damage where its
  tentacles touch them; it also competes for rock space and food. No tuned outbreak mode (option c
  declined); more foot pieces when well fed follow from its energy, as any animal's breeding.
- **It creeps on its foot:** more when hungry (Bedgood et al. 2020: fed about 4.9 moves a week of
  about 16 mm, starved about 16 of about 39 mm; snippet only), away from strong and blue light;
  letting go and drifting is rare (Lam et al. 2017).
- **Accepted as played back ("looks good"):** opens in light and when hungry; closes fast on touch
  (trochus, swarms, later the crab) and reopens slowly; catches copepods and keeper food through
  the corals' prey path; bleaches under stress; pedal laceration only, the creeping foot leaving
  pieces that grow into polyps over days to weeks; **no sexual reproduction** (the species has
  separate sexes and spawns in the lab only under a simulated lunar cycle of blue light,
  Grawunder et al. 2015, Sci. Rep., PMC4620495; the tank has no moonlight and real tanks are
  overrun by clones of one animal); seeded with live rock at a few polyps a tank (number to source
  or author's call).
- **The look:** pixel-art mockups at the animals' art scale (1.5 mm an art pixel, about 2.5 cm
  tall), open, closed, reopening, creeping with foot pieces, stinging a xenia stalk, bleached, and
  the life cycle from piece to adult: https://claude.ai/artifact/GY9DnD9V2uHPgU7j7Lh5WE (private
  to the owner). Owner: "looks not bad".

**Proposed by the author, not yet confirmed:** a rule set with dials, not a network (it does not
learn in life; behaviour rules design, rule 1); the sting rate, creeping speeds and growth times
of a piece to be sourced before the species file.

**Decided 2026-12-13 (owner): C**, an animal body with coral physiology. Aiptasia is an animal
(a sea anemone) carrying the corals' symbiotic algae; one creeping polyp, no skeleton or colony,
so C is the build that best reflects it. Options as put on 2026-12-12:

- **A. A third coral body plan** (framework design, section 7; author's pick): algae,
  photosynthesis, bleaching, catching (`prey_c`), Remove, the inspector and the rule controller
  (`CoralBehaviour::Rule`) come with it. New: creeping (cells given up behind, taken in front
  along the rock surface, extending xenia's `feet_along_surface`), the sting on the shared grid,
  foot pieces as new colonies. Costs: drawn per 3 mm cell unless a sprite is drawn over it, and the
  shared coral patch limit (`max_patches`) would cap an outbreak, against the anti-goal "not by
  caps": it needs its own budget or none.
- **B. An animal like the trochus:** movement, sprite and Remove come free, but the algae and
  bleaching would be rebuilt on the animal side. The author would drop it.
- **C. Animal body, coral physiology:** moves and is drawn as an animal, its algae and
  photosynthesis call the coral body's functions split out for both; cleanest movement and no
  patch cap, but a refactor of `coral/body.rs` (about 1,800 lines).

After the owner picks: the design doc (`docs/superpowers/specs/YYYY-MM-DD-stage3-patch4-aiptasia-design.md`),
a builder check, the owner's approval, then the plan.

**Corrected on the way:** the trochus runs on a rule set since 2026-12-10 (behaviour rules
design), not a network; the crab is the first species that may get a network, if its design shows
learning in life.

## 3. Patch 4: built (2026-12-19)

Design `docs/superpowers/specs/2026-12-13-stage3-patch4-aiptasia-design.md` (approach C), plan
`docs/superpowers/plans/2026-12-13-stage3-patch4-aiptasia.md`, numbers
`docs/tasks/2026-12-13-aiptasia-sources.md`. Built on this branch, 6c9bf08 to daa0178, plus the
records: the anemone body plan and its species file, the polyp (the animal half), its rule
(opening, closing on touch, stinging), creeping, tearing, growth, death, letting go and Remove
with regrowth; live rock brings 3 adults to a new tank and format 27 gives an existing tank one,
paid from the pores' dead material; the server sends polyps (protocol 13), the page draws them as
pixel art, sting motes; the hatchery's side worlds keep the polyps.

Checks (`docs/gates-stage3.md`): "Patch 4: speed (2026-12-19)" (a tank day about 144 s with the
seeded polyps, 136 s with 303, against 148 s before: gate 1.5× met; both suites 3 min 57 s) and
"Patch 4: the 30-day side-world check (2026-12-19, run once)".

**Decided by the owner, 2026-12-18 and 12-19:**

- Moves are counted per aquarium (Bedgood 2020): `move_per_h` 0.00363, about 1 cm a week fed.
- Starved polyps tear more, per hour and independent of moving (option A): fed about 1.6 pieces
  a week, starved about 2.5.
- A piece becomes a young polyp by age (7 days), not by tissue carbon.
- The derived thin tissue is kept (`host_c_m2` 0.3, `sym_c_m2` 0.085).
- A touch ends at a threshold, for corals and Aiptasia alike (not when it decays to exactly 0).
- Only adults tear.
- The multi-day check ran as prepared (frags at the nearest legal spot, no placement override).

**Open, for the owner:**

- **The look**: judge the polyps against the real animal from browser screenshots (standing rule).
- **Light and creeping** (sources note, section 4, item 2): ST22 strongly, BE20 not at all, KI23
  blue only; `light_move_cut` 1.0 and `blue_move_gain` 1.0 are a compromise.
- **Letting go and hunger** (item 5): BE20 fed 1 % a week, starved 22 %; one value (fed) is used.
- **Coral daily totals count Aiptasia's colonies** (final review; to pair with `living.rs` later).
- **From the 30-day check** (its "For the owner"): fed and unfed spread alike; no young reaches
  adult in 30 days; the sting shows no effect on the frag in reach; symbionts per host carbon
  rise from 0.28 to 0.6–0.74 and the pigment share falls by more than half.

Next: patch 5, the crab (cast design, section 3); the corals are hatched once more after it.
