# Berghia, parts 1 and 2: implementation plan

> **For agentic workers:** executed inline in one session (superpowers:executing-plans); the owner approved the design and this order on 2026-12-30.

**Goal:** a slug that hides, smells, bites and is stung, that remembers which anemones are worth it, and the 10-day test of that memory.

**Architecture:** as the gramma: a forager with its own state (`Forager::slug`), a network of the crab's kind, a written rule it is first
fitted to, and a small memory beside it. It crawls by `animal::route`, as the crab. What it eats leaves the anemone's colony at once and lies in its gut until digested.

**Spec:** `docs/superpowers/specs/2026-12-30-berghia-design.md`

## Global constraints

- No eggs, young, enemies, page or shop yet (`sold = false`). Nothing goes to master before the stage 4 release.
- Numbers are frozen in the species file and `docs/params-changelog.md` before any run; the test's conditions in `docs/gates-berghia.md` before the test.
- Release builds only; normal tests on the small world, a few steps.

## Review focus

- An anemone eaten, removed or moved while the slug is at it: the slug lets go, no crash.
- Several slugs at one anemone: none eats what another already took.
- A slug that dies or is exported with a full gut: the books close.
- A tank of format 29 loads unchanged; a slug survives a save.
- An anemone it smells but cannot reach: it gives up and searches on.

## Tasks

1. **Numbers.** `animals/berghia/{species,sheet}.toml`, changelog entry. `Rule::Berghia`, `BerghiaDef`, eighth in `built_in_animals`. Tests: loads,
   order, touches anemones.
2. **Memory.** `animal/sting_memory.rs`: `StingMemory { harm: [f32; 3], ate: [f32; 3] }`, `class_of(tissue_c) -> usize`,
   `met(class, harm, ate_days)`, `fade(dt_s)`, `hurt(class) -> f32` (0 to 1). Tests: starts at 0, large rises above small, fades, a good meal lowers it.
3. **Slug.** `animal/berghia.rs`: `Doing`, `SlugState`, inputs `BIN_*`, `seed_rule`, `slug_decide`, `slugs_eat`, `add`; `berghia_fit.rs` begins with `lay_out`.
   Wired into `foragers_turn`, `forager_body`, `Animals::check`. Tests: hides by day; finds an anemone by night; bites, is stung, books close;
   an anemone eaten up goes or leaves a piece; full slug stops; hard sting drives it off, less when hungry; two slugs at one; unreachable; death with a full gut.
4. **Save.** Format 30, `save/v29.rs`. Tests: format 29 tank loads unchanged, slug kept, format 31 refused.
5. **Network.** `berghia_fit.rs`, `reef seed-berghia`, `stock.bin`, `samples.bin`. Tests: the gate (0.90, 0.80), watched slugs follow the rule.
6. **Suites once**, commit, push.
7. **Learning test.** `tests/berghia_check.rs` (ignored), conditions in `docs/gates-berghia.md`, run once, recorded, to the owner.
