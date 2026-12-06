# Stage 2, Plan C2: the keeper's app (design)

2026-12-06. For the builder who writes the plan. Read with the owner's goal in
`docs/handoff-2026-12-06.md` ("The owner's goal for the end of stage 2") and
`docs/deploy.md`.

## Intent

After the first install nothing is done on the command line. A key holder starts a new
aquarium in the browser, watches it run in, stocks it, cares for it, saves it to a file and
loads one, and gets back to an earlier state. Viewers without the key see the aquarium, or
are told plainly that there is none yet.

## What exists (do not rebuild)

- `reef serve`: one tank, live, fast forward with progress and checkpoints
  (`serve/sim.rs`, `fast_forward`), rollback to daily copies, `GET api/copies`, commands
  (`reef_core::Command`, with `AddCoral` and `RemoveCoral`), the inspector, species sheets
  (`api/species`, `api/species/{name}`) and the fit of a frag at a place
  (`api/species/{name}/fit`, `coral::place`).
- The page (`crates/reef/client`, plain JavaScript modules, no build step): view, readouts,
  lens, inspector, species sheets, and the key holder's controls panel (`js/controls.js`:
  the key typed into the panel and held in memory only; feeding, equipment, water changes,
  fast forward, rollback). Shop portraits are in `client/shop/`.
- `reef migrate` carries an older file format over; `store::load_current` refuses other
  formats.

## Goals

1. **A server without a tank.** `reef serve --data DIR` starts with an empty data
   directory. `--world` stays for a first start from a file.
2. **New aquarium, in the browser:** length and depth chosen, litres shown; four generated
   rockscapes, "four others"; confirm; the run-in runs on the server; then the tank is live.
3. **Run-in** with progress from any machine, surviving logout and a server restart; a
   failed run-in is said plainly.
4. **Shop:** a card per species and colour form; a frag is dragged to a place; the fit is
   shown while dragging. A colony can be taken out.
5. **Replace:** starting a new aquarium, importing one or restoring one archives the live
   tank first. One live tank.
6. **Export and import** of the tank as a file.
7. **Restore:** one list of the daily copies and the archive, a button each.
8. **The measurement log keeps 30 tank days.**
9. **Install:** a one-line installer and a release workflow.

## Non-goals

History charts; more than one live tank; `reef migrate`, the hatchery, experiments and
gates in the browser; setting up nginx or certificates; builds for ARM or for anything but
x86-64 Linux; the lamp's daily schedule in the equipment panel (as in stage 1).

## Anti-goals

- A tank lost without an archive of it: every replacing action archives first, and refuses
  if the archive cannot be written.
- A run-in that seems to hang: its state, the two readings it is judged by, and what it is
  waiting for are always shown.
- The key in storage or in a URL (as today).

## Constraints

- `CLAUDE.md`: normal tests are unit tests of a few steps; no test runs a tank day. The
  run-in's rule therefore takes its thresholds as values (days in steps for tests).
- One simulation thread owns the world (`serve/sim.rs`); the web side asks it through
  `Request`. That stays.
- The page stays plain JavaScript modules served from the binary.
- The standard deployment (owner, 2026-12-06): `reef serve` on 127.0.0.1, nginx in front
  doing TLS and the rest; nginx is the operator's.

## Approaches

**The run-in** (owner picked A, 2026-12-06):
- **A. Inside the server, as a fast forward under run-in rules.** Reuses progress frames,
  the blocking of other controls, checkpoints and restart. Picked.
- B. A separate `reef run` process the server starts and watches. Simpler server, but a
  second program state to supervise and report.

**The installer** (owner picked A, and that a GitHub workflow compiles the binaries):
- **A. A prebuilt binary from GitHub Releases.** Seconds to install, no toolchain. Picked.
- B. Build from source on the server: needs Rust and several minutes at 4 GB.

**The page** (author's call): extend the existing client with new panels, as C1 did. A
framework or a build step would be a second way of doing what the client already does.

## Design

### Server states

The simulation thread holds one of: **no tank**, **run-in**, **live**, **fast forward**.
`Mode` (`serve/frame.rs`) gains `NoTank` and
`RunIn { day, min_days, max_days, tan, no2, clear_days, need_clear_days, failed }`; the
protocol number goes to 5. `api/state` and the stream's hello carry the mode. With no tank
every tank question answers 404 "no aquarium" and every command 409.

The state survives a restart through the data directory: no `world.reef` means no tank;
`server.json` gains `run_in: { started_step, failed }` while a run-in is under way or has
failed.

### Run-in

The rule is the stage 1 gate's (`docs/gates-stage1.md`, "What the run-in gate checks"),
without its dose test, which would put ammonia into the keeper's tank (author's call):

- Rules while it runs: nothing fed, 10 % of the water changed every week, nothing dosed;
  as fast as the machine steps; a checkpoint every whole day, as a fast forward.
- **Run in** on the first day, not before day 14, on which the daily means of ammonia and
  nitrite have been below 3 and 1 µmol/L for 5 days running. The tank then goes live: the
  equipment is set for live running, the clock is tied to real time as after a fast forward.
- **Failed** at the end of day 56 without that. The tank is kept as it is and stays
  stopped; the page says so with the two readings, and offers "start a new aquarium" and
  "go live anyway" (author's call: the keeper may know better).
- Progress: the day, "earliest day 14, latest day 56", the two readings against their
  limits, the days clear so far, and the time left to the earliest and the latest end at the
  measured pace.
- "Abandon": stops the run-in and leaves no tank (the unfinished tank is archived).
- Corals cannot be added during the run-in; fast forward and rollback are refused.

### New aquarium

- `GET api/layout?length_cells=&depth_m=&seed=` (key): the rockscape of that seed as a PNG
  (`generate_layout`, `write_layout_png`'s encoder), with the litres in a header or beside
  it in `GET api/layout/info`. Limits are `WorldConfig::validate`'s: 45 to 250 cm long, 30
  to 70 cm deep, the height fixed at 54 cm.
- `POST api/tank/new { length_cells, depth_m, seed }` (key): archives a live tank, creates
  the world (`World::create`, under a second), starts the run-in.
- The page: a three-step panel. (1) Two sliders, length and depth, with the litres and a
  side-view outline to scale. (2) Four rockscapes side by side, one chosen by a click,
  "four others" draws four new seeds. (3) A summary and "Start the run-in"; if a tank is
  live, the sentence "Your aquarium of tank day N will be archived first" and a second
  confirmation.

      New aquarium                                   step 2 of 3
      120 cm long, 55 cm deep, 54 cm high: 356 litres
      [ rockscape ] [ rockscape ] [ rockscape ] [ rockscape ]
           ( )           (o)           ( )           ( )
      [ Four others ]                      [ Back ] [ Next ]

### Archive, export, import, restore

- **Archive:** `DIR/archive/<UTC time>-day<N>/` holds `world.reef`, the tank's `log/`
  (moved there) and a `note.json` (when, why: "replaced by a new aquarium" / "import" /
  "restore" / "abandoned run-in", litres, tank day, colonies, and whether its run-in was
  unfinished). The tank's daily copies are deleted when it is archived: the archived world
  is its restore point (author's call; 30 copies of 3 to 15 MB each would otherwise stay
  for ever). So after any replacing action, and after an abandoned run-in, `copies/` and
  `log/` are empty and belong to the new tank alone; "no tank" is a data directory with no
  `world.reef` and no copies. The archive is never pruned by the server; `deploy.md` says so.
- **Export:** `GET api/export` (key): the live tank as the simulation thread serialises it
  between two steps, as a download named `reef-<date>-day<N>.reef`. Refused during a run-in
  and after a failed one (a world file does not say whether its run-in finished, so an
  unfinished tank never leaves as a file; author's call).
- **Import:** `POST api/import` (key), the file as the body, at most 64 MB. Accepted: the
  current format, and older formats that `reef migrate` carries over (carried over without
  settling; the answer then says "carried over from format N, not settled"). Checked with
  `check_shape` and `check_finite`. Then the live tank is archived and replaced; the clock
  follows the first start's rule (`deploy.md`, "First start"). Refused during a run-in or a
  fast forward.
- **Restore:** `GET api/restore` (key) lists the daily copies (as `api/copies`) and the
  archive entries, newest first. `POST api/restore { copy: day }` is today's rollback;
  `POST api/restore { archive: id }` archives the live tank and puts the archived one in its
  place, with its log; the entry leaves the archive. An entry of an older file format is
  carried over as an import is. An entry whose run-in was unfinished takes its run-in up
  again from its day; every other restored or imported tank goes live, its equipment set
  for live running as on a first start. A daily copy made during the run-in and restored
  later goes live, as a rollback does today. The page shows one list with the kind, the
  date, the tank day and a button.

### Shop

- A "Shop" entry in the menu, for everyone to read; the drag is the key holder's.
- A card per species and colour form: portrait, name, Latin name, origin, the needs in
  plain words (from `api/species/{name}`), and one line of fit for this tank: "N places
  suit it" or the reason none does (`coral::place::places`).
- Dragging a card's frag over the tank shows the fit at the pointer (`api/species/{name}/
  fit`, asked at most a few times a second): light and current as "too little / right / too
  much" and whether it can stand there. Dropping sends `AddCoral` with a network of the
  species' stock chosen at random by the page (`Stock(n)`; `Naive` only if the species has
  no stock): the stock is what the hatchery makes starter networks for, and a new program
  version brings its newer stock through `reef migrate` (author's call). A refusal is said
  in the server's words. On touch screens: tap the card, then tap the place.
- The inspector's colony view gets "Take out" (`RemoveCoral`), with a confirmation.

### What viewers see (left to the designer by the owner)

- No tank: the empty glass, dark, with the line "No aquarium yet."
- Run-in: the tank itself as the stream shows it, with the caption "Running in: day N".
- Failed run-in: the tank, with "The run-in did not finish."

### Log retention

At every day boundary the server deletes `log/measurements-day-*.jsonl` files older than
30 tank days (`--keep-log-days`, 30). `deploy.md`'s section "The log grows" is rewritten.

### Install and release

- `.github/workflows/release.yml`: on a tag `v*`, runs both normal suites, builds
  `reef` for `x86_64-unknown-linux-musl` (static, so one binary runs on any distribution;
  the builder checks `reef bench` against the glibc build and, if it is more than a tenth
  slower, builds against an old glibc in a container instead), and publishes the binary
  with its SHA-256 as a release.
- `install.sh` in the repository root, run as
  `curl -fsSL https://raw.githubusercontent.com/overcuriousity/reef-rs/master/install.sh | sudo sh`:
  refuses anything but x86-64 Linux with systemd; downloads the latest release and checks
  its SHA-256; installs `/usr/local/bin/reef`; creates the account `reef`, `/var/lib/reef`
  and `/etc/reef/key` (a random key, printed once); writes and starts the unit `reef.service`
  (`reef serve --data /var/lib/reef --key-file /etc/reef/key --listen 127.0.0.1:8080
  --behind-proxy`); prints the address and where `deploy.md`'s nginx example is. Run again,
  it replaces the binary and restarts the service, and touches neither the key nor the data.
  Before it replaces a binary it asks the new one whether it reads the data directory
  (`reef check-data DIR`, a new subcommand: exit 0 if the live file is of this binary's
  format or there is none); if not, it leaves the old binary and the running service alone
  and prints `deploy.md`'s steps for `reef migrate` (author's call; the owner allows
  `reef migrate` on the command line).
- `deploy.md` gets the one-liner first, the manual steps after it, and an nginx example
  (proxy to 127.0.0.1:8080 with the stream's upgrade headers and a body limit of 64 MB).

## Left to the builder

- The split into plans. Suggested: (1) server without a tank, archive, export, import,
  restore; (2) run-in; (3) the page: new aquarium, restore, export and import; (4) shop;
  (5) log retention, release workflow, installer, `deploy.md`.
- Names of routes and fields beyond those given; the layout of the panels; the wording.
- How the run-in's readings are averaged per day (the measurement log's rows or a running
  mean in the simulation thread).
- Whether `api/copies` and `api/rollback` stay beside `api/restore` (the page uses the
  latter only).

## The author's calls, for the owner to check

- No dose test in the browser's run-in.
- "Go live anyway" after a failed run-in.
- An abandoned run-in's tank is archived, not deleted.
- The archive is never pruned.
- The shop is readable without the key.
- A static musl binary, with a fallback if it is slower.
- Imported older formats are carried over without settling; so are older archive entries.
- An archived tank keeps its world and log; its daily copies are deleted.
- No export during a run-in; a restored unfinished tank takes its run-in up again.
- A frag from the shop gets a random network of the species' stock.
- The installer checks the data's format first and does not replace the binary if the new
  one cannot read it.
