# Handoff: stage 3, patch 3 (bristle worms and amphipods)

Design: `docs/superpowers/specs/2026-12-11-stage3-patch3-detritus-loop-design.md`. Two plans:
3a worms and the stand-in's removal (`docs/superpowers/plans/2026-12-11-stage3-patch3a-worms.md`),
3b amphipods (`docs/superpowers/plans/2026-12-11-stage3-patch3b-amphipods.md`). Both executed
natively (owner, 2026-12-11).

## Owner's decisions of 2026-12-11

- Both species hide as pools, about 1 % outside, more at night by `night_emerge` (option b, as the
  copepods).
- Migrated (format 23) tanks get a small number of worms, which then multiply. Amphipods too
  (owner, later the same day, reversing "none on migration"): a hundredth of a new tank's, on the
  upgrade to format 25.
- The grazers' stand-in death is removed everywhere, whether or not worms live.
- No multi-day side-world check for patch 2.

## State of 3a (2026-12-11)

Plan 3a is implemented on `ccr-65693d40-o7dxyq` (format 24): deposit feeding (`AnimalDef::deposit`),
burrow sites and pairs (`Reach::Burrow`), pore-water breathing of burrow pools, the species file
`animals/capitella/`, `seed_swarms` with `worms_per_l_rock` 56, migration with
`MIGRATED_WORM_SHARE` 0.01, the stand-in death and `microbe.graze_crowding` removed, the worms
counted in the animals layer and drawn on the page (`capitella.js`; look accepted by the owner).
Speed and suite times are in `docs/gates-stage3.md`.

**Open findings of 3a (fixed in 3b, see below):**

- `pool::release` lets an animal out only of a stage holding at least one whole head. The worms
  are spread at about 0.1 to 0.2 per burrow site in a new tank and about 0.002 in a migrated one,
  and the pools diffuse fast (`diffuse_per_day` 300), so no worm comes out (small tank, one day:
  342 hidden, 0 out). The design's "about 1 % outside" does not happen at these densities.
- Pool breeding is scaled by the mating factor `n / (n + 1)` per pool: about 0.15 at the seeded
  density and about 0.002 in a migrated tank, so a migrated tank's few worms barely multiply,
  against the owner's "a few, which then multiply".

Both follow from spreading the worms over every burrow site (11,780 in the default tank). Options
to weigh: fewer, larger sites for burrowers (one per environment cell), a mating factor over a
neighbourhood, or a release that draws a whole animal from several neighbouring pools.

## State of 3b (2026-12-11)

Plan 3b is implemented on `claude/practical-tesla-1nyobe` (format 25; format 24 frozen in
`save/v24.rs`). Every deviation from the plan is in its "Decisions" section.

- **The 3a findings are fixed (owner's choice: the neighbourhood).** A hidden animal is let out
  from the heads of its pool and its neighbours together (`pool::gather_head`), and pool breeding
  counts the mates over the sites a hidden adult crawls between broods (`pool::extra_mates`), so
  thinly spread worms come out and multiply. A dense pool's release is unchanged.
- **Swarm animals climb the front glass** (owner): the flag `on_glass` moved from the forager
  onto every `Animal`; the glass movement is shared (`crawl::glass_step`, `move_swarm`). A swarm
  species does so when its file says `walks_glass = true` (Tisbe, the amphipod; the snail as
  before). The wire and the inspector name them "glass".
- **The amphipod** *Elasmopus pectenicrus* (`animals/elasmopus/`, rates borrowed from
  *Parhyale*), hiding in Tisbe's surface pools (about 1 % outside, `night_emerge` 5), one brood
  per mating (`broods_per_mating`), six dials, `Rule::Amphipod`: hides by day, swims in bouts at
  night (a per-animal chance sense `SIN_CHANCE`), jumps from coral and predators. Seeded with live
  rock at 36 per litre (5 % of Kramer et al. 2014); migrated tanks get a hundredth of that (`MIGRATED_AMPHIPOD_SHARE`), as the worms. Fed at 5 % of its
  carbon a day by the feeder's day. Drawn as a 7 × 3 art-pixel sprite (`elasmopus.js`), mirrored
  by heading; the look is for the owner to judge.
- **Kept as decided, subject to change when predators come:** the share outside, about 1 % by
  day (plan 3b, Decisions; roadmap section 9).
- Speed and suite times: `docs/gates-stage3.md` (patch 3b, ratio 1.06).
- **The 30-day side-world check** (`docs/gates-stage3.md`, patch 3b, run once) has open
  findings for the owner; no value was changed for them:
  - The amphipods were out about 5 % of heads at noon and at midnight alike, not about 1 % by
    day with a rise at night as settled; the worms show the same flat share (3 to 4 %).
    *Fixed for the amphipods and Tisbe (owner, 2026-12-11): they hide within the hour by day,
    about 1 % out at noon and 5 % at midnight (params changelog); not yet seen in a run. The
    worms are unchanged.*
  - Tisbe stay near 4 k for three weeks where base (before 3a) booms to 75 to 95 k from day 11;
    the unfed 3b tank never booms (2.9 k at day 30). Cause not isolated: the worm and amphipod
    seeds take a third of the rock's dead material at the start, two new eaters share it, and
    mating is now by neighbourhood.
  - Worms fall to about 530 by day 20, then boom (13 to 15 k at day 30, still rising): the tank
    has not settled in 30 days.
  - Films are not eaten bare, grazers bloom less than in base, phosphate goes from about 4 µM to
    under 0.01 µM by day 28 as in base, and the books close.

## For the next agent: the amphipod (plan 3b)

Literature notes: `docs/tasks/2026-12-11-amphipod-sources.md` (search of 2026-12-11; each number
with its access: full text, abstract, snippet, derived or assumption). What it means for 3b:

- **Species.** Name *Elasmopus pectenicrus* (Maeridae): cosmopolitan in tropical seas, on algae
  and coral rubble; size and brood from it (Vargas-Abúndez et al. 2021, PeerJ 9:e10840, full
  text, 24–26 °C): 7.9 ± 1.2 mm, 8.4 mg wet, 6.5 ± 3.9 embryos per female, young carried in the
  marsupium, sex ratio 1.34 F:M, **no precopulatory guarding** (also *E. levis*, Borowsky 1986 as
  cited). It failed to breed in the lab, so its rates are missing.
- **Rates from *Parhyale hawaiensis*** (Hyalidae; tropical, same size and habitat, co-occurs with
  *E. pectenicrus*), marked at each number as borrowed: embryos ~10 d at 26 °C; a brood about
  every 2 weeks; first precopula 50.9 ± 5.8 d at 24 °C; respiration 0.12 ± 0.07 mg O2 g⁻¹ h⁻¹ at
  26 °C (mass basis probably wet, not stated); grows and breeds at 20–29 °C, best 23–26 °C.
- **Carbon.** 28.2 % C of dry mass (gammarids, Guerra-García et al. 2009, abstract). The dry
  masses in Vargas-Abúndez 2021 contradict its own water content (5.7 mg reported, 2.8 mg
  implied): take 2.8–5.7 mg dry, about 0.7–1.3 × 10⁻⁴ mol C per adult, and say so in the file.
- **Density for seeding** (`amphipods_per_l_rock`): 149 ± 15 amphipods per 100 cm² of rubble,
  about 0.73 per ml of rubble (Kramer, Bellwood & Bellwood 2014, MEPS 511:105, full text,
  Lizard Island, 60 µm mesh so juveniles included). Shipped live rock has lost part of its fauna
  (the copepods' seeding took a low end for that reason): the builder's call, with its reason.
- **Behaviour.** Hides by day, out after lights-out (keeper reports; Alldredge & King 1977
  for reef demersal plankton as a whole, snippet only). Nest building is contradictory
  (*Elasmopus* "usually build nests" by a personal communication; *E. levis* "non-tube-building").
  Diet: detritus dominant in gammarid guts; *Parhyale* is a detritivore; *E. pectenicrus*
  possibly herbivorous (authors' speculation).
- **Not found:** lifespan, moults, egg carbon, swimming and crawling speed, share emerging per
  night, assimilation efficiency, respiration Q10, ammonia and nitrite tolerance of any reef
  amphipod (temperate marine 96-h NH3 LC50 0.83–3.35 mg/L, Kohn et al. 1994, snippet; crustacean
  hypoxia LC50 2.45 mg O2/L, Vaquer-Sunyer & Duarte 2008).
- **A side finding, not acted on:** Kramer et al. counted harpacticoid copepods at about 5,800
  per 100 cm² of rubble (about 580,000 per m²), about a hundred times the copepods' seeding
  assumption (5,000 per m² of rock, `copepods_per_l_rock`). For the owner to weigh at the fresh
  tank; patch 3 does not change it.
- 3b reuses everything of 3a: `Reach::Surface` pools as Tisbe's, the open water's breathing,
  `seed_swarms` with `amphipods_per_l_rock`, a rule `Rule::Amphipod` with night swimming (the
  drift layer carries it), escape jumps by the shared predator sense, sexes and `mated_broods`
  as Tisbe's (no guarding, as *Elasmopus*).
