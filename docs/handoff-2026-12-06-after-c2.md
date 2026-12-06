# Handoff after Plan C2, 2026-12-06 (night)

For the session that opens the next brainstorming round with the owner. It lists what stage 2
still lacks and every decision that is open. `docs/handoff-2026-12-06.md` (the whole) and
`docs/handoff-2026-12-06-desktop.md` (the simulation track) still hold; this file is newer
where they differ.

## The owner's verdict, to start from

Said on 2026-12-06 after using the deployed app: **"especially visually and in user
experience, I think the application does not yet even remotely meet my expectations."** What
exactly falls short was not said. The next round has to find that out before anything is
built; nothing below is a guess at it. What the owner did say about the page that day:

- "generally, i dont like prose in menus": panels are controls and facts, not explanations.
  The new panels were cut down; the older ones (Controls, Readouts, Lens, Species) were not.
- The size step of a new aquarium must show the aspect ratio, to fit the owner's screen. Done.
- The motes "stay in one z layer, one just drifting in circles within the rock hole. this
  doesnt make sense". Not changed. A display fix (jitter and a limited life) was offered;
  the owner answered with the three-dimensional current below.
- The owner did not see text written while a long task was running (the access key was
  written twice and not read). Say what matters at the end of a turn.

## State

- `master` holds Plan C2 (the keeper's app), reviewed and merged. Both normal suites pass, about
  30 s together on the desktop.
- **Production:** `https://reef.overcuriousity.org`, Debian 13, installed by hand from a desktop
  build (service `reef`, nginx, a Let's Encrypt certificate). The owner's aquarium there finished
  its run-in and is live. To update: copy `target/release/reef` over, install it to
  `/usr/local/bin/reef`, restart the service; `sudo` there needs a password from the owner.
- **Browser tests** run on the desktop with the system's Chromium: install Playwright somewhere
  (`npm install playwright` with `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1`), then
  `NODE_PATH=<that>/node_modules REEF_CHROMIUM=/usr/lib64/ungoogled-chromium/chromium-browser
  cargo test -p reef --release --test client -- --ignored the_keepers_app_in_a_browser`.
- The stocks in the program are stale. Two short seeded hatches were run (logs in
  `docs/hatch/<species>/hatch-log-seeded-short*.jsonl`); neither stock is installed.

## What stage 2 still lacks

Nothing planned is left to build. Open are runs, a report, decisions, and whatever the next
brainstorming round adds.

1. The full hatch of both species (50 generations, 32 networks, 10 days; about an hour each on
   the desktop) and the new stocks into the program.
2. One long check, 100 tank days or more, both species stocked (`docs/gates-stage2.md`, "The
   check: a grown xenia"). It also has to show what a Pocillopora that catches ten times as
   much does to the tank's particles and drifting cells.
3. Plan C3: the stage 2 gates and report.
4. A first release: push a tag `v*`. `.github/workflows/release.yml` and the download in
   `install.sh` have never run. The workflow prints the step time of the static build beside a
   normal one: if the static one is more than a tenth slower, build against an old glibc.

## Decisions open with the owner

Simulation (from the desktop handoff, unchanged):

1. Pocillopora's `maint_host` 0.045, where 0.08 was approved.
2. The feeding share: the parameter is 0.02, the runs used 0.3.
3. Phosphate limits coral growth at the tank's 0.15 to 0.45 µmol/L.
4. The tank cycles a third of its nitrate every day through the films.

Decided on 2026-12-06 and recorded (spec sections 6.3, 7, 8; `docs/params-changelog.md`):
the seed follows the animal; a touch in the hatchery takes no tissue until stage 3;
Pocillopora's `clearance` is 1.0e-4; night pulsing is left as it is; **the current is to be
three-dimensional, computed in detail once a tank day (not built; its design is open)**.

Found and not decided:

- Xenia takes up dissolved organic carbon, 15 times its particle uptake (Bednarz et al. 2012).
  Not simulated.
- A short hatch kept the seeded behaviour, but a probe scored xenia's half pulsing above full
  pulsing, and the touch reflex weakens when a touch costs nothing.
- Restoring an archived aquarium sets its equipment for live running again (feeder times and
  automatic water changes off). As designed; the owner has not confirmed it.
- A new aquarium started during a fast forward is accepted (the page hides the button).

## Known and left in C2 (from its review; none loses a tank)

- A kill between the run-in's daily checkpoint and `server.json` skips that day's verdict.
- A kill inside installing a new tank leaves a stale `server.json` that refuses imports (409).
- A second "new aquarium" just after the first is honoured and archives the first.
- `install.sh`: the wrong diagnosis where `/tmp` is noexec; it rewrites `reef.service` on every
  run; it is not wrapped against a cut-off download.
- Imports use a predictable directory in the shared temp dir.
- The stream of a server without a tank has no viewer cap.
- The page sends one `api/equipment` request as a run-in is abandoned (404, nothing shown).
- Not judged by anyone: whether an imported tank that passes every check can still crash the
  simulation, which would be a restart loop with no way out in the browser.
