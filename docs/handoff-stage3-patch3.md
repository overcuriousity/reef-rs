# Handoff: stage 3, patch 3 (bristle worms and amphipods)

Design: `docs/superpowers/specs/2026-12-11-stage3-patch3-detritus-loop-design.md`. Two plans:
3a worms and the stand-in's removal (`docs/superpowers/plans/2026-12-11-stage3-patch3a-worms.md`),
3b amphipods (not yet written). Executed natively (owner, 2026-12-11).

## Owner's decisions of 2026-12-11

- Both species hide as pools, about 1 % outside, more at night by `night_emerge` (option b, as the
  copepods).
- Migrated (format 23) tanks get a small number of worms, which then multiply. No amphipods on
  migration: they come with the fresh tank at the end of stage 3.
- The grazers' stand-in death is removed everywhere, whether or not worms live.
- No multi-day side-world check for patch 2.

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
