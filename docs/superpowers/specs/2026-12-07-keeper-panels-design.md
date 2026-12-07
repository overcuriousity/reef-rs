# Keeper panels: clean controls with advice, design

Date: 2026-12-07. Before stage 3. Mockups: the private canvas "reef: keeper panels mockups"
(https://claude.ai/artifact/XLsnK3NCyqfa4TusoDsP1V), approved by the owner ("looks good") with the
addition on feeding below.

## Intent

The keeper's side of the page grew as one flat column of forms (Controls: nine small forms, lamp
caps, lamp by hand, fast forward, daily copies). The owner finds it cluttered and could not work out
how to set the automatic feeder (times typed as free text "08:00, 18:30", grams per meal, no hint
of a sensible amount). The goal is a clean, structured set of panels that:

1. advises the keeper from the tank's own readings: whether a water change is due and how much,
   and how much to feed;
2. makes the automatic feeder easy to set;
3. hides every keeper-only element from a visitor;
4. lets fast forward run with feeding and water changes the keeper chooses.

The owner works on stage 3 next. Stage 3 brings copepods, the trochus snail and everything that
typically travels with live rock; several of these may eat added food. The feeding advice is built
so that each new kind of organism adds its own share without the page changing.

## Goals

- Visitor sees Readouts, Layers, Species and a lock button; nothing that needs the key.
- Keeper's menu: Readouts, Layers, Species | Care, Lamp, Shop, Fast forward, Aquarium | lock.
- Care: feeding (advice, feed now, automatic feeder), water (readings against limits with a trend,
  change now, automatic change), targets (temperature, alkalinity, calcium), skimmer.
- Advice computed on the server from sourced parameters; the page only shows it.
- Fast forward with a choice of feeding and of water change.

## Non-goals

- No editor for the lamp's daily programme (still not offered).
- No more than one kind of food. Several foods (pellets for fish, plankton for corals) are for
  stage 4 at the earliest.
- No change to the tank picture, the frame format, or the simulation's rules (the water-change
  dilution and the feeding of corals stay as they are).
- No advice for alkalinity, calcium or temperature beyond showing now against target.

## Anti-goals

- Prose in panels. The owner's rule stands: labels and values only (`client-tests/prose.test.mjs`
  keeps holding). Advice is a value with a label ("Suggested a day 150 mg", "Change due",
  "↑ +2.1/d"), never a sentence.
- Limits without a stated source. Every new parameter carries `source` like the existing ones; a
  value that could not be sourced is marked as an assumption in its `source`, as the project does.
- A visitor seeing a control that then says "needs the key".
- Fast forward silently doing something other than what its panel showed. (Today its confirm box
  says "no meals" while it does feed; that text goes.)

## Constraints

- `CLAUDE.md`: release builds; both normal suites together under 8 minutes; normal tests are
  small unit tests on tiny worlds, a few steps at most; no multi-day runs in the normal suite.
- The key stays in the page's memory only, sent as `Authorization: Bearer` (unchanged).
- Every change to what the page looks like is looked at in a browser (screenshots against a local
  `reef serve`, never the owner's live tank) before it is called done, and the owner is shown it.
- Deploy after it is merged (standing order in `docs/handoff-2026-12-07.md`).

## Approaches

- **A. All in the page.** The browser derives advice from the readings it already gets. Rejected:
  the limits would live in JavaScript without sources, the feeding rule would be duplicated away
  from the server, and fast forward could not use the same rules.
- **B. The server gives the advice (chosen by the owner).** Limits in a new `[advice]` parameter
  section; one advice answer from the server; the page displays it; fast forward's request gains
  choices and its "when due" uses the same rules; new organisms plug into the feeding sum.
- **C. B with the advice rules inside the simulation core's world.** Rejected: only worth it if
  organisms reacted to advice; they do not. (The ration functions themselves may live in
  `reef-core`, see below; that is placement, not this approach.)

## Design

### 1. Menu and key

- The menu entries Care, Lamp, Shop, Fast forward and Aquarium exist in the page but are `hidden`
  until the key is accepted, and hidden again when it is forgotten (lock button) or refused (401).
  The Controls panel and its menu entry are removed.
- The lock button (icon, `aria-label`) opens a small key form beside the menu. With the key
  accepted it shows an unlocked icon; pressing it forgets the key.
- Opening a keeper panel and then losing the key closes that panel.
- A server without a tank: the keeper sees Aquarium only (to start one); the others stay hidden.
- The selected coral's Remove and Cut stalk buttons appear only with the key (keep or make so).
- Care's menu entry carries a small warning-coloured mark while any advice is due (a water change,
  or a reading over its limit). Builder's call how it is announced to screen readers.

### 2. Panels

- **Care** (new, mockup "Care panel"): Feeding, Water, Targets, Skimmer, and one result line at the
  foot for what was just done.
- **Lamp**: the existing caps and by-hand controls moved out of Controls unchanged in behaviour.
- **Fast forward** (new panel, mockup "Fast forward panel").
- **Aquarium**: as now, plus daily copies with roll back and the time zone, moved from Controls.
- **Shop**: hidden from visitors entirely (the owner's call accepted; Species lets them browse).
- Panels follow `docs/art/ui/style-guide.md` (Quiet Instrument: dark, square, one-pixel frames,
  sea-green active, amber warning) as the mockups do.

### 3. Feeding advice

The server reports the day's suggested food as a **sum of contributions, one per group of
organisms that eats added food**, plus what each ate the day before:

```
feeding: {
  suggested_g_day,        // sum of contributions, capped at the tank's daily limit
  cap_g_day,              // equipment.feed_g_per_100l_day for the tank's litres
  groups: [ { group: "corals", count, suggested_g_day, eaten_yesterday_g } ]
}
```

- Today there is one group, corals: `maintenance::coral_feed_g` as it is (2 % of the living
  colonies' tissue carbon a day, as food of `equipment.food_c`). Its eaten-yesterday figure is the
  corals' `yesterday.eaten_c` converted to grams of food with the same `food_c`.
- The sum is the one rule everything uses: the advice, fast forward's "by livestock", and
  `reef run`'s evaluation meal. `coral_feed_g` becomes one contribution of it. Where the
  contributions live (a list of functions in `serve::maintenance` or a small trait in `reef-core`
  each organism kind implements) is the builder's call; it must make adding a group in stage 3 a
  local change.
- The page shows the total and, below it, one line per group (with one group: "corals"). Shown in
  mg when under 1 g.

### 4. The automatic feeder

- On/off switch; meals a day as buttons 1 to 4; one time picker (`<input type="time">`) per meal;
  amount a day with "Use suggested"; derived line "N mg a meal · next HH:MM"; Save.
- Choosing a number of meals fills default times; the keeper may change each. Builder's call for
  the defaults; proposal: 1 meal 12:00; 2 meals 09:00, 18:00; 3 meals 09:00, 13:30, 18:00;
  4 meals 09:00, 12:00, 15:00, 18:00.
- Saved as the existing `SetFeeder { times_s, grams }` with grams = amount a day / meals. Off
  sends no times and keeps the grams. No wire change.
- Feed now is filled with one meal's worth of the suggested amount (suggested / meals, or the whole
  suggestion when the feeder is off) and sends `Feed { grams }`.
- The page reads the feeder back after each save, as today.

### 5. Water advice

New parameters in their own file `crates/reef/params/advice.toml` (changed while planning: the
spec first named an `[advice]` section of `crates/reef-core/params/default.toml`, but that file's
parameters are saved inside every tank, so a new section would have forced a new save format for
a rule the simulation never reads):

- an upper limit for nitrate, phosphate, ammonia (total ammonia nitrogen as the readings have it)
  and nitrite, in the readings' units (mol/m³ on the wire, µmol/L on the page);
- the share of the limit to bring a reading back to (proposal 0.8);
- the largest single change it suggests (proposal 0.25 of the water);
- the trend's window in tank days (3).

Each limit gets a source from reef-keeping literature or practice, with the date it was read; the
builder looks these up. Until sourced, each is entered as an assumption in `source`, and the
change log (`docs/params-changelog.md`) records it.

The server reports, per reading: value now, limit, the trend as change per tank day over the
window (a least-squares slope over the measurement log, the same rows `api/history` reads), and
whether it is over its limit. A water change is **due** when any of the four is over its limit.
The suggested fraction is the smallest share that brings the worst reading to its target share of
the limit, assuming fresh saltwater carries none of it: `f = 1 − target·limit / value`, rounded up
to whole percent, at least 5 %, at most the largest single change. (Dilution of the open water
only; that is what the simulation's water change does.) With nothing due the suggested change is
none.

The page shows the four rows (now, trend arrow with per-day figure, limit), a "Change due" badge,
Change now filled with the suggestion, and the automatic change with "next in N d" (builder's call
how to know the next change; if the changer keeps no record of its last change, the line is left
out rather than guessed).

### 6. The advice answer

`GET api/advice`: public and read-only like the other questions (behind the reading gate), since
everything in it can already be read from the readings and the species pages; the page asks for it
only with the key. Returns `{ feeding, water: { due, suggested_fraction, readings: [...] } }`.
Exact field names are the builder's call.

When the page reads it (designer's call, after the builder check): while the key is held, at
page level, not by a panel, so that Care's warning mark stays current with the panels closed:
once when the key is accepted, after each accepted command, when Care or Fast forward opens, and
otherwise every 5 minutes of **real** time. Not at all while a fast forward or run-in runs (the
panel shows the frames' readings then); once more when it ends.

### 7. Fast forward

`POST api/fast-forward` takes:

```
{ "days": n,
  "feeding": "livestock" | "feeder" | "none",
  "water": "changer" | "due" | { "every_days": d, "fraction": f } | "none" }
```

- A body with `days` alone behaves as today (livestock feeding, the new tank's default changer).
- `livestock`: the summed rule of section 3, set anew at the start of every tank day (as
  `before_step` does now). `feeder`: the keeper's feeder as set. `none`: nothing fed.
- `changer`: the keeper's automatic change as set. `due`: at the start of every tank day the
  advice of section 5 is evaluated on the world and, when due, the suggested fraction is changed
  then by calling the same water-change routine the automatic changer uses, **not** as a
  `Command` (designer's call: it is automatic maintenance like the changer's, so it writes no
  keeper command event to the log or the public Events list). The trend is not needed for the
  due flag, so this evaluation reads no log files. Custom: that changer. `none`: none.
- As now, the keeper's feeder and changer are put back when it ends.
- The panel: days (quick buttons 1, 3, 7, 14, 30 and a field), the two choices as radio rows with
  their current figures, a summary (food over the run estimated from today's suggestion, changes
  estimated from the choice; "≈"), Start, and while running a progress bar with the day and the
  current nitrate from the frames. The mockup's count of changes made during the run is dropped
  (no frame change; designer's call). The old `confirm()` text is replaced by one that matches the choices.

### 7b. Clicking an organism opens its sheet (added by the owner, 2026-12-07)

Clicking a coral (or any organism the tank can select) opens the Inspector with its detailed sheet
at once; the keeper no longer has to press the name in the bar first. The bar stays, for the key
holder only, with Remove and Cut stalk (its name button goes). Clicking empty water or sand with
no layer shown deselects and closes the Inspector; with a layer shown a click still opens the
cell's sheet as now. Escape closes the Inspector and deselects.

### 8. Master spec

`docs/superpowers/specs/2026-12-02-reef-rs-design.md` is updated: stage 3 reads "copepods, the
trochus snail and everything that typically travels with live rock", and the automatic-feeding
paragraph says the day's food is a sum of each feeding group's share (corals: 2 % of tissue carbon)
under the tank's cap. (Done with this document.)

## Testing

- Rust unit tests on tiny worlds: the feeding sum and its cap; eaten-yesterday conversion; the
  advice's due flag, suggested fraction (bounds, rounding, none when nothing is due); the trend's
  slope from a handful of log rows; fast forward's body parsing and its defaults; the `due` rule on
  one day boundary. No test runs a tank day.
- Node unit tests (`client-tests/`) for the pure parts: default meal times, per-meal split, Feed
  now amount, the fast-forward body from the panel's choices, which menu entries show with and
  without key and without tank. `prose.test.mjs` covers the new panels.
- Update the browser tests (`keeper-browser.mjs` and any that open Controls) to the new panels.
- Look at it in a browser (desktop and phone width) with screenshots; show the owner.

## Left to the builder

Field names of `api/advice`; where the ration contributions live; default meal times; how the
lock button is announced; whether "next change in N d" can be shown; phone-width layout of the new
panels following the existing bottom-sheet pattern; the sourced values of the limits.
