# reef-rs

A reef tank that exists only in a simulation: water chemistry, light, rock and a microbial
community whose strains are each driven by a small neural network. The aim is to find out
how accurately a reef microbiome can be simulated this way. Corals and animals are planned
for later stages, together with a server that streams the tank to a browser as pixel art.

**Install or update** (x86-64 Linux with systemd; see [docs/deploy.md](docs/deploy.md)):

```sh
curl -fsSL https://raw.githubusercontent.com/overcuriousity/reef-rs/master/install.sh | sudo sh
```

**Status: early and unproven.** The simulation core and a command-line program exist and
their 148 unit and integration tests pass. The long runs that decide whether the tank
behaves like a real one (the "gates") have not been run yet. See
[docs/gates-stage1.md](docs/gates-stage1.md).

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
```

Tests: `cargo test --release`.
