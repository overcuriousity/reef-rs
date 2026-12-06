#!/bin/bash
# The full hatch of both coral species for the completion of stage 2.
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

# 1. The water the frags are kept in: the reference tank with four frags, fed, for 10 tank days.
if [ ! -f c01.reef ]; then
  # "NOT SETTLED" is expected here: the tank is only carried over to the present format.
  "$R" migrate ../worlds/reference-seed7-stage2b.reef --out base.reef --settle-days 0 || true
  "$P" base.reef check.reef 0:stock0 1:stock0 0:naive 1:naive
  rm -rf log-01
  "$R" run check.reef --days 10 --threads "$T" --feed-share 0.3 --log log-01 --out c01.tmp.reef
  mv c01.tmp.reef c01.reef
fi
echo "WATER DONE $(date -u +%FT%TZ)"

# 2. The hatch: 50 generations of 32 networks, every frag living 10 tank days.
for sp in pulsing_xenia pocillopora_damicornis; do
  if [ -f hatch-$sp/DONE ]; then echo "HATCH DONE $sp (earlier)"; continue; fi
  resume=""; [ -d hatch-$sp ] && resume="--resume"
  "$R" hatch --species $sp --generations 50 --population 32 --days 10 --seed 1 --threads "$T" \
      --water c01.reef --water-log log-01 --out hatch-$sp $resume
  touch hatch-$sp/DONE
  echo "HATCH DONE $sp $(date -u +%FT%TZ)"
done
echo "ALL DONE $(date -u +%FT%TZ)"
