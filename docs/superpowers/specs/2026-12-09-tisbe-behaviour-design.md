# Stage 3: Tisbe's behaviour made closer to the real animal

Date: 2026-12-09. Branch `stage3`. Amends the swarm rules design
(`2026-12-08-stage3-swarm-rules-design.md`, section 2, Tisbe's rule). Approved by the owner in
conversation on 2026-12-09.

## Why

Asked whether the copepods' rule is realistic, the answer was: broadly, but its food search,
night rise and escape are simplified against what is known of harpacticoids and demersal
zooplankton, and one of its behaviour sources was cited from memory. The owner wants all four
improvements.

## Goals

- **Search by staying** (area-restricted search) replaces climbing the taste gradient: on a
  surface by day, slow and turning much where there is food, fast and nearly straight where there
  is little.
- **A limited night rise**: at night it swims up to a height, not to the surface.
- **Escape as a jump**: touching coral, it makes one short jump away from the coral, then carries
  on.
- **Checked sources**: every behaviour number and claim has a source read on a stated date, or
  says plainly it is an assumption or the author's call.

## Non-goals

- No mating, no response to the current, no predators beyond the coral, no crowding.
- No change to foragers (patch 2b) or to the body (eating, breathing, breeding, stages).

## Anti-goals

- A run that differs by thread count (random turns must be deterministic per animal and step).
- Values chosen after seeing outcomes (master spec 13: the changelog entry comes first).
- A rule that reads senses it does not use.

## Constraints

- `CLAUDE.md`: release builds; both normal suites together under 8 minutes; unit tests on tiny
  worlds; multi-day checks on demand only (the patch check after patch 2 covers this).
- The copepods' cost stays small (the swarm design aimed under 0.5 ms a step on the default
  tank).

## Approaches

- **Search:** (a) the gradient with food-dependent speed added; (b) area-restricted search, a
  correlated random walk whose speed and turning follow the food where it is; (c) both, a biased
  walk. Chosen: (b), the behaviour the owner asked for, and it reads fewer senses than today
  (food here only, not the four tastes).
- **Night height:** (a) a fixed species number; (b) a dial. Chosen: (b), as asked.
- **Escape:** (a) faster steady swimming; (b) one displacement in the step of the touch.
  Chosen: (b): a real jump lasts a fraction of a second, well inside one 10 s step.

## Design

1. **Search by staying.** On a surface by day: speed = `speed_crawl` × h / (h + food here),
   where `food_half` (dial) is the food at which it crawls at half speed; it turns from its
   stored heading by a random angle whose spread grows with the food, up to `turn_most` (dial,
   radians) in rich food. The random number comes from the animal's id and the step (a hash), not
   from a shared generator. `taste_step` and `follow_gain` are removed.
2. **Night rise to a height.** A new sense, its height above the tank floor as a share of the
   water column. Below `night_light` it lets go and swims up at `rise_speed` while below
   `rise_height` (dial, share of the column); above it, it stops swimming and is carried by the
   current.
3. **Escape jump.** Touching coral, it moves `jump_mm` (species body number) away from the
   coral in that step, in open water; next step it decides anew.
4. **Sources.** Check Alldredge & King 1977 and look for sources on harpacticoid search, the
   height of night emergence and escape jump distance; values and ranges come from them, or are
   marked as assumptions. All in the species file with read dates, and in
   `docs/params-changelog.md` before any run.
5. **Save format stays 14.** `Dials` grows to 6 numbers inside format 14: the owner ruled on
   2026-12-08 that format 14 is defined by stage 3's tasks together and is never published
   (`save/mod.rs`), and no format-14 tank or fixture outside scratch runs exists. A format-14
   file written before this change no longer loads; formats 9 to 13 upgrade as now, their
   copepods getting the starting dials. (Corrected 2026-12-09 from "format 15" in the approved
   text, after reading the format notes.)

## Left to the builder

How the jump is passed from the rule to `move_animal`; which side the coral is on (the senses
the rule already has, or a new one); the hash; the exact form of the turn spread against food.
