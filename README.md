# reef-rs

A reef tank that exists only in a simulation: water chemistry, light, rock, a microbial
community whose strains are each driven by a small neural network, and two corals,
Pocillopora damicornis and a pulsing xenia. The aim is to find out how accurately a reef
microbiome can be simulated this way. `reef serve` runs one tank in real time and shows it
in a browser as pixel art; the aquarium is made, run in, stocked, exported and imported there.

The water follows a current in three dimensions, computed once for each aquarium. Once a
tank day the water that has passed a coral is laid over the mixed water as a plume, which
other corals and the films downstream meet. Xenia grows as stalks that creep over the rock
and now and then let a piece go; the piece drifts with the current and may hold on
elsewhere. A frag from the shop is a small grown coral: a Pocillopora piece of about 5 cm, or a
cluster of short xenia stalks. The page draws the
tank with depth, and the mouse wheel zooms. Tank files are format 8: `reef migrate` carries
a format 7 file over, older formats are no longer read.

**Install or update** (x86-64 Linux with systemd; see [docs/deploy.md](docs/deploy.md)):

```sh
curl -fsSL https://raw.githubusercontent.com/overcuriousity/reef-rs/master/install.sh | sudo sh
```

**Status: stage 2 is being completed.** The normal tests pass. The long runs that decide
whether the tank behaves like a real one (the "gates") are in
[docs/gates-stage1.md](docs/gates-stage1.md) and [docs/gates-stage2.md](docs/gates-stage2.md).

## Read first

- [Design](docs/superpowers/specs/2026-12-02-reef-rs-design.md)
- [Plan for the simulation core](docs/superpowers/plans/2026-12-02-stage1-plan1-core-and-warmup.md)
  and its [progress and decisions](docs/superpowers/plans/2026-12-02-stage1-plan1-progress.md)
- [Parameter changelog](docs/params-changelog.md): every number, where it comes from, and
  which ones are still unverified

## Build and try

Needs a recent Rust toolchain.

```
cargo build --release
./target/release/reef layouts --seeds 1,2,3 --out previews    # pictures of rock layouts
./target/release/reef new --seed 7 --out tank.reef            # a new 455-litre tank
./target/release/reef run tank.reef --days 2 --log logs --out tank2.reef
./target/release/reef info tank2.reef
./target/release/reef serve --data tankdir --world tank2.reef    # then open http://127.0.0.1:8080
```

The keeper's controls need `--key-file`; see [docs/deploy.md](docs/deploy.md).

Tests: `cargo test -p reef-core --release` and `cargo test -p reef --release`.
