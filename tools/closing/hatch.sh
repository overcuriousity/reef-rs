#!/bin/bash
# The full hatch of both coral species.
# Run from the repository's root on the branch `stage2-hatch`:  tools/closing/hatch.sh [threads]
# It can be started again after a stop: finished parts are skipped and a stopped hatch is taken up.
# Everything it makes goes to closing-run/ (not in git); see docs/closing-hatch.md for what to do after.
set -euo pipefail
T=${1:-$(nproc)}
cargo build --release
cargo build --release --manifest-path tools/place-frags/Cargo.toml
R=$PWD/target/release/reef
P=$PWD/tools/place-frags/target/release/place-frags
mkdir -p closing-run && cd closing-run

# Whether the log's last two full tank days are level in nitrate and phosphate: the rule of
# `reef hatch --water-log` (hatch::side_world::level_of_log: a rise of at most 2 % of the day
# before, or 0.05 µmol/L), which refuses the water itself if this script lets a rising one through.
level() {
  python3 - "$1" <<'PY'
import glob, json, sys
days = {}
for path in sorted(glob.glob(sys.argv[1] + "/measurements-day-*.jsonl")):
    for line in open(path):
        if '"chem"' not in line:
            continue
        row = json.loads(line)
        d = days.setdefault(row["step"] // 8640, [0, 0.0, 0.0])
        d[0] += 1; d[1] += row["No3"]; d[2] += row["Po4"]
full = max(d[0] for d in days.values())
keys = sorted(k for k, d in days.items() if d[0] >= full)
a, b = days[keys[-2]], days[keys[-1]]
ok = keys[-1] == keys[-2] + 1
for i in (1, 2):
    before, now = a[i] / a[0], b[i] / b[0]
    print("%s: %.3f -> %.3f µmol/L" % ("nitrate" if i == 1 else "phosphate", before * 1e3, now * 1e3))
    ok = ok and now - before <= max(0.02 * before, 5e-5)
sys.exit(0 if ok else 1)
PY
}

# 1. The water the frags are kept in: the reference tank with four frags, fed by the tank's own
#    rule (2 % of the corals' tissue carbon a day), for 10 tank days and then on, 5 days at a
#    time, until its nitrate and phosphate no longer rise (at most 40 days in all).
if [ ! -f c01.reef ]; then
  # "NOT SETTLED" is expected here: the tank is only carried over to the present format and rules.
  "$R" migrate "${BASE_WORLD:?set BASE_WORLD to a format 8 or later tank}" --out base.reef --settle-days 0 || true
  "$P" base.reef check.reef 0:stock0 1:stock0 0:naive 1:naive
  rm -rf log-01
  cp check.reef water.tmp.reef
  days=10; total=0
  while :; do
    "$R" run water.tmp.reef --days $days --threads "$T" --log log-01 --out water.next.reef
    mv water.next.reef water.tmp.reef
    total=$((total + days)); days=5
    if level log-01; then break; fi
    if [ $total -ge 40 ]; then
      echo "THE WATER IS STILL FILLING UP after $total tank days: stop and report it" >&2
      exit 1
    fi
  done
  echo "the water is level after $total tank days"
  mv water.tmp.reef c01.reef
fi
echo "WATER DONE $(date -u +%FT%TZ)"

# 2. The hatch: 50 generations of 32 networks, every frag living 10 tank days, in that water with
#    the food following the tank's day.
for sp in pulsing_xenia pocillopora_damicornis; do
  if [ -f hatch-$sp/DONE ]; then echo "HATCH DONE $sp (earlier)"; continue; fi
  resume=""; [ -d hatch-$sp ] && resume="--resume"
  "$R" hatch --species $sp --generations 50 --population 32 --days 10 --seed 1 --threads "$T" \
      --water c01.reef --water-log log-01 --out hatch-$sp $resume
  touch hatch-$sp/DONE
  echo "HATCH DONE $sp $(date -u +%FT%TZ)"
done
echo "ALL DONE $(date -u +%FT%TZ)"
