# Stage 3 cast: documents Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The master spec and `CLAUDE.md` state the stage 3 cast and the rules for building it, as
approved in the stage 3 cast design.

**Architecture:** Two document edits; no code. The animal patches themselves are planned after the
framework's design round (design section 7).

**Tech Stack:** Markdown.

**Spec:** `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`

## Global Constraints

- Write in the documents' existing style: plain sentences, decisions attributed ("decided by the
  owner, 2026-12-07"), author's calls marked "(author's call)".
- Commit messages are one plain sentence; end with the session's attribution lines.
- No build or test run is needed: nothing under `crates/` changes.

## Review Focus

- The stage 3 entry and "Later patches" must not both list amphipods or bristle worms.
- The `CLAUDE.md` exception must be narrow: one multi-day side-world run per completed stage 3
  patch, never in the normal suite, never per task.

---

### Task 1: Master spec section 12

**Files:**
- Modify: `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (section 12: the stage 3 entry at
  "**Stage 3: copepods, the trochus snail ...", and "**Later patches, the rest of the cast**")

- [ ] **Step 1:** Under the stage 3 entry, keep its first sentence and add, citing the design file:
  the cast by role (design section 1 table, as a short list with Latin names; the crab as a generic
  rubble xanthid of the *Chlorodiella*/*Pilodius* group with author's-call diet); corals catch
  copepods; the three body plans with species as data (approach A, owner 2026-12-07); the order of
  the five patches (design section 3); one multi-day check per patch, stage 3 on a branch, corals
  hatched once more after patch 5; the fresh live-rock tank at the end with the rock's organic load
  held at the calibrated total (design section 4); the stand-in death removed in the finished
  stage (design section 3b); the framework internals left to their own design round.
- [ ] **Step 2:** In "Later patches", remove "amphipods" and "bristle worms" from Small animals and
  add a line "After stage 3, hitchhikers:" with the list of design section 6 (mantis shrimp,
  *Trapezia* guard crab, *Berghia* nudibranch, feather duster and spaghetti worms, *Asterina* and
  *Ophiactis*, *Stomatella* and chitons, vermetid snails and *Convolutriloba*, tunicates), without
  duplicating entries that stay under Small animals.
- [ ] **Step 3: Verify**

Run: `grep -n -i "amphipod\|bristle worm" docs/superpowers/specs/2026-12-02-reef-rs-design.md`
Expected: amphipods/bristle worms appear in the stage 3 entry and in older context (stocking list,
section 6.4 if any), and not under "Later patches".

- [ ] **Step 4: Commit**

```bash
git add docs/superpowers/specs/2026-12-02-reef-rs-design.md
git commit -m "The master spec names stage 3's cast, its order of patches and the hitchhikers that follow."
```

### Task 2: `CLAUDE.md` exception for stage 3 patches

**Files:**
- Modify: `CLAUDE.md` (section "Tests", after the bullet on tank simulations over several days)

- [ ] **Step 1:** Add one bullet: during stage 3, each completed patch (design section 3) gets one
  on-demand multi-day side-world check, run once when the patch is complete (decided by the owner,
  2026-12-07); it is not part of the normal suite and is not run per task.
- [ ] **Step 2: Verify**

Run: `grep -n "stage 3" CLAUDE.md`
Expected: exactly the new bullet.

- [ ] **Step 3: Commit**

```bash
git add CLAUDE.md
git commit -m "CLAUDE.md allows one multi-day side-world check per completed stage 3 patch."
```
