//! `reef`: one program for everything the simulated tank needs.
//!
//! The tools for creating worlds and running them ahead of time, and `serve`, which runs a
//! tank in real time and shows it in the browser.

use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, Parser, Subcommand};
use reef::serve::maintenance;
use reef_core::config::{BACK_SHARE, CELL_M, FRONT_SHARE, HEIGHT_CELLS, ROCK_SHARE, STEPS_PER_DAY};
use reef_core::fields::Field;
use reef_core::strain::{Ability, N_ABILITIES};
use reef_core::{LogWriter, Params, Rockwork, World, WorldConfig, generate_layout_with, load, save, write_layout_png};

#[derive(Parser)]
#[command(name = "reef", version, about = "A simulated reef tank")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

/// The rock of a new tank; what its length gets for what is left out (`Rockwork::for_length`).
#[derive(Args)]
struct RockArgs {
    /// Pieces of rock (1 to 24)
    #[arg(long)]
    rocks: Option<usize>,
    /// Share of the water above the sand the rock rises into (0.3 to 0.9)
    #[arg(long)]
    rock_height: Option<f64>,
}

impl RockArgs {
    fn rockwork(&self, length_cells: usize) -> Rockwork {
        let default = Rockwork::for_length(length_cells);
        Rockwork { rocks: self.rocks.unwrap_or(default.rocks), height: self.rock_height.unwrap_or(default.height) }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Draw the rock layout of several seeds, to choose one
    Layouts {
        /// Seeds, separated by commas
        #[arg(long, value_delimiter = ',', required = true)]
        seeds: Vec<u64>,
        #[arg(long, default_value_t = 216)]
        length_cells: usize,
        #[command(flatten)]
        rock: RockArgs,
        /// Directory for the pictures
        #[arg(long)]
        out: PathBuf,
    },
    /// Create a new tank
    New {
        #[arg(long)]
        seed: u64,
        /// Length in cells of 6 mm (75 to 417)
        #[arg(long, default_value_t = 216)]
        length_cells: usize,
        /// Front-to-back depth in metres (0.30 to 0.70)
        #[arg(long, default_value_t = 0.65)]
        depth_m: f64,
        #[command(flatten)]
        rock: RockArgs,
        /// Real time of the tank's first moment, as Unix seconds; now if omitted
        #[arg(long)]
        start_unix: Option<i64>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Run a tank forward as fast as the machine allows
    Run {
        file: PathBuf,
        /// Tank days to run; fractions are allowed
        #[arg(long)]
        days: f64,
        #[arg(long)]
        threads: Option<usize>,
        /// Directory for the measurement log; no log if omitted
        #[arg(long)]
        log: Option<PathBuf>,
        /// Do not feed: by default a tank that holds living coral and has no meal times of
        /// its own gets one meal a day at noon for the run, sized to the corals' tissue
        #[arg(long)]
        no_feed: bool,
        /// For this run only, feed this share of the living corals' tissue carbon a day
        /// instead of the tank's own (`equipment.feed_share_per_day`); the result keeps the
        /// tank's own
        #[arg(long, conflicts_with = "no_feed")]
        feed_share: Option<f64>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Carry a tank to the current rules, let it settle, and say whether it recovered
    Migrate {
        file: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Tank days to settle under the current rules
        #[arg(long, default_value_t = 14)]
        settle_days: u32,
        /// Keep the file's own parameters instead of the current defaults
        #[arg(long)]
        keep_params: bool,
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Run a tank in real time and show it in browsers
    Serve {
        /// Directory holding the tank: the live file, daily copies and the log
        #[arg(long)]
        data: PathBuf,
        /// A world to start the tank from; only for the first start, into an empty data directory
        #[arg(long)]
        world: Option<PathBuf>,
        /// Address to listen on; loopback by default, as encryption is the fronting web server's job
        #[arg(long, default_value = "127.0.0.1:8080")]
        listen: std::net::SocketAddr,
        /// File holding the access key for the controls (at least 24 characters); without it the controls are off
        #[arg(long)]
        key_file: Option<PathBuf>,
        /// Most viewers at once
        #[arg(long, default_value_t = 300)]
        max_viewers: usize,
        /// Worker threads of the simulation
        #[arg(long, default_value_t = 2)]
        threads: usize,
        /// Daily copies to keep
        #[arg(long, default_value_t = 30)]
        keep_copies: usize,
        /// Tank days of the measurement log to keep; older day files are deleted
        #[arg(long, default_value_t = 30)]
        keep_log_days: u64,
        /// Outages up to this many hours are caught up step by step. After a longer one the clock moves on by whole days and the rest, under a day, is caught up: gaps under a day are always caught up
        #[arg(long, default_value_t = 48)]
        catch_up_hours: u32,
        /// Seconds between saves of the live file
        #[arg(long, default_value_t = 600)]
        save_every_s: u32,
        /// Name clients by the last X-Forwarded-For entry; only set it when the server can be reached through the proxy alone
        #[arg(long)]
        behind_proxy: bool,
    },
    /// Measurements on a tank, written as one JSON result
    Experiment {
        #[command(subcommand)]
        which: ExperimentCmd,
    },
    /// Raise starter networks for a coral species by selection, offline
    Hatch {
        /// The coral species' name, as `reef info` prints it
        #[arg(long)]
        species: String,
        #[arg(long, default_value_t = 50)]
        generations: u32,
        /// Networks per generation (32 if omitted)
        #[arg(long)]
        population: Option<usize>,
        /// Tank days every frag lives (10 if omitted)
        #[arg(long)]
        days: Option<u32>,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Worker threads; all cores if omitted. The result does not depend on them
        #[arg(long)]
        threads: Option<usize>,
        /// A world file whose open water the frags are kept in; a new small tank's water if omitted
        #[arg(long)]
        water: Option<PathBuf>,
        /// A measurement log (of `reef run --log`) whose last full tank day gives the held
        /// water's concentrations, as that day's mean, instead of those of the `--water` file
        #[arg(long, requires = "water")]
        water_log: Option<PathBuf>,
        /// Take the `--water-log` although its nitrate or phosphate still rose over its last
        /// day (a tank filling up with nutrients); refused without this
        #[arg(long, requires = "water_log")]
        rising_water: bool,
        /// Steps a frag lives, instead of whole days
        #[arg(long, hide = true)]
        steps: Option<u64>,
        /// Directory for stock.bin and hatch-log.jsonl
        #[arg(long)]
        out: PathBuf,
        /// Take up a run that stopped, from what it left in `--out`; every other setting as
        /// it was (more generations are allowed). The result is that of a run never stopped
        #[arg(long)]
        resume: bool,
    },
    /// Fit the first royal grammas' network to the written behaviour, watched in two small tanks, offline
    SeedGramma {
        /// Directory for stock.bin and samples.bin
        #[arg(long)]
        out: PathBuf,
        /// Tank days the fish are watched
        #[arg(long, default_value_t = 3.0)]
        days: f64,
        #[arg(long, default_value_t = 6)]
        fish: usize,
        #[arg(long, default_value_t = 1000)]
        epochs: usize,
        /// Keep the shipped network; fit only what it makes of a person at the glass
        #[arg(long)]
        person_only: bool,
    },
    /// Fit the first slugs' (Berghia) network to the written behaviour, watched in two small tanks, offline
    SeedBerghia {
        /// Directory for stock.bin and samples.bin
        #[arg(long)]
        out: PathBuf,
        /// Tank days the slugs are watched
        #[arg(long, default_value_t = 3.0)]
        days: f64,
        #[arg(long, default_value_t = 6)]
        slugs: usize,
        #[arg(long, default_value_t = 1000)]
        epochs: usize,
    },
    /// Fit the first crabs' network to the written behaviour, watched in two small tanks, offline
    SeedCrab {
        /// Directory for stock.bin and samples.bin
        #[arg(long)]
        out: PathBuf,
        /// Tank days the crabs are watched
        #[arg(long, default_value_t = 3.0)]
        days: f64,
        /// Tank days the tanks run before the crabs come
        #[arg(long, default_value_t = 6.0)]
        run_in_days: f64,
        #[arg(long, default_value_t = 8)]
        crabs: usize,
        #[arg(long, default_value_t = 1000)]
        epochs: usize,
    },
    /// Show what a world file holds
    Info { file: PathBuf },
    /// Say whether this program can serve a data directory: exit 0 if it holds no tank or one of this program's file format, 1 otherwise
    CheckData { dir: PathBuf },
    /// Time the simulation step on a copy of a tank
    Bench {
        file: PathBuf,
        #[arg(long, default_value_t = 200)]
        steps: u64,
        #[arg(long)]
        threads: Option<usize>,
    },
}

#[derive(Subcommand)]
enum ExperimentCmd {
    /// Compare coral networks and starting-dial rules for the fixed 10 days and seeds 1 and 2
    CoralRule {
        #[arg(long)]
        world: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 1)]
        threads: usize,
    },
    /// Where each group of strains lives: rock surface, rock inside and sand by depth, and by light
    Strata {
        file: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Day and night swing of oxygen and pH, read from measurement logs
    Swing {
        /// Log directories, read in this order and merged by step: a later row replaces an earlier one
        /// of the same step, and rows of an abandoned timeline at steps the newer run never reached
        /// stay in the log
        #[arg(required = true)]
        logs: Vec<PathBuf>,
        /// A day is a 24 h block of steps from step 0, not midnight to midnight
        #[arg(long)]
        from_day: u64,
        #[arg(long)]
        to_day: u64,
        /// Hours to add to the step hour to get the tank hour (the hour as the lamp sees it); without
        /// this and `--world` the hours are step hours, not the lamp's hour
        #[arg(long, allow_negative_numbers = true, conflicts_with = "world")]
        clock_offset_hours: Option<f64>,
        /// A world file whose tank clock gives that offset (its time of day at step 0). It must
        /// belong to the logged run; a time zone changed during the run makes the hours wrong
        #[arg(long)]
        world: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Groups and pigments over time, read from measurement logs
    Succession {
        /// Log directories, read in this order and merged by step: a later row replaces an earlier one
        /// of the same step, and rows of an abandoned timeline at steps the newer run never reached
        /// stay in the log
        #[arg(required = true)]
        logs: Vec<PathBuf>,
        /// Length of a period in tank days
        #[arg(long, default_value_t = 7)]
        every_days: u64,
        #[arg(long)]
        out: PathBuf,
    },
}

const MAX_RUN_DAYS: f64 = 36_500.0;

fn main() {
    if let Err(message) = run(Cli::parse()) {
        eprintln!("reef: {message}");
        std::process::exit(1);
    }
}

fn open_world(path: &Path) -> Result<World, String> {
    load(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn thread_pool(threads: Option<usize>) -> Result<rayon::ThreadPool, String> {
    let mut builder = rayon::ThreadPoolBuilder::new();
    if let Some(n) = threads {
        if n == 0 {
            return Err("--threads must be at least 1".into());
        }
        builder = builder.num_threads(n);
    }
    builder.build().map_err(|e| format!("cannot start worker threads: {e}"))
}

/// Whether two paths name the same file, even if the second does not exist yet.
fn same_file(existing: &Path, other: &Path) -> bool {
    let Ok(a) = existing.canonicalize() else { return false };
    let parent = match other.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    match (parent.canonicalize(), other.file_name()) {
        (Ok(dir), Some(name)) => dir.join(name) == a,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HatchRoute {
    Coral,
}

fn hatch_route(species: &str) -> Result<HatchRoute, String> {
    if let Some(def) = reef_core::animal::species::built_in_animals().iter().find(|d| d.name == species) {
        return Err(match def.plan {
            reef_core::animal::species::AnimalPlan::Swarm => {
                format!("{species} is a swarm species: swarm species have no hatchery; their dials evolve in the tank")
            }
            reef_core::animal::species::AnimalPlan::Forager => {
                format!("{species} is a rule species: its dials evolve in the tank; it has no hatchery")
            }
            reef_core::animal::species::AnimalPlan::Polyp => {
                format!("{species} is an anemone's polyp: its dials evolve in the tank; it has no hatchery")
            }
        });
    }
    match reef_core::coral::species::built_in().iter().find(|d| d.name == species).map(|d| d.plan) {
        Some(reef_core::coral::species::BodyPlan::Anemone) => {
            Err(format!("{species} is an anemone: its polyps' dials evolve in the tank; it has no hatchery"))
        }
        Some(
            reef_core::coral::species::BodyPlan::StonyBranching
            | reef_core::coral::species::BodyPlan::StonyPlating
            | reef_core::coral::species::BodyPlan::SoftStalked,
        ) => Ok(HatchRoute::Coral),
        None => Err(format!("there is no coral species {species:?}")),
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Cmd::Layouts { seeds, length_cells, rock, out } => {
            let rocks = rock.rockwork(length_cells);
            rocks.validate()?;
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            for seed in seeds {
                let cfg = WorldConfig { length_cells, depth_m: 0.5, seed };
                cfg.validate().map_err(|e| e.to_string())?;
                let path = out.join(format!("layout-{seed}.png"));
                write_layout_png(&generate_layout_with(&cfg, &rocks), &path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                println!("{}", path.display());
            }
            Ok(())
        }
        Cmd::New { seed, length_cells, depth_m, rock, start_unix, out } => {
            let start = start_unix.unwrap_or_else(|| {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
            });
            let cfg = WorldConfig { length_cells, depth_m, seed };
            let world = World::create_with(cfg, &rock.rockwork(length_cells), Params::default_params(), start)
                .map_err(|e| e.to_string())?;
            save(&world, &out).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("created {} ({:.1} L)", out.display(), world.cfg.gross_litres());
            Ok(())
        }
        Cmd::Run { file, days, threads, log, no_feed, feed_share, out } => {
            run_forward(&file, days, threads, log.as_deref(), !no_feed, feed_share, &out)
        }
        Cmd::SeedCrab { out, days, run_in_days, crabs, epochs } => {
            let s = reef::seed_crab::Settings { run_in_days, days, crabs, epochs };
            println!("{}", reef::seed_crab::run(&out, &s)?);
            Ok(())
        }
        Cmd::SeedGramma { out, days, fish, epochs, person_only } => {
            println!("{}", reef::seed_gramma::run(&out, &reef::seed_gramma::Settings { days, fish, epochs, person_only })?);
            Ok(())
        }
        Cmd::SeedBerghia { out, days, slugs, epochs } => {
            println!("{}", reef::seed_berghia::run(&out, &reef::seed_berghia::Settings { days, slugs, epochs })?);
            Ok(())
        }
        Cmd::Hatch {
            species,
            generations,
            population,
            days,
            seed,
            threads,
            water,
            water_log,
            rising_water,
            steps,
            out,
            resume,
        } => {
            hatch_route(&species)?;
            let threads = match threads {
                Some(n) => n,
                None => std::thread::available_parallelism().map_or(1, |n| n.get()),
            };
            let (population, days) = (population.unwrap_or(32), days.unwrap_or(10));
            let mut tank = None;
            let mut course = None;
            let (held, water_from) = match &water {
                Some(path) => {
                    let world = open_world(path)?;
                    let held = reef::hatch::side_world::held_water_of(&world, water_log.as_deref())?;
                    if let Some(dir) = &water_log {
                        // the water of a tank that is not filling up, with its food as the day brings it
                        if !rising_water {
                            reef::hatch::side_world::level_of_log(dir)?;
                        }
                        let found = reef::hatch::side_world::day_course_of_log(dir, &world.clock)?;
                        let peak = found.pom.iter().map(|p| p[0]).fold(0.0, f64::max);
                        println!(
                            "the food follows the tank's day: particles {:.1} µmol C/L at their peak, {:.1} in the mean; prey {:.1} µmol C/L in the mean",
                            peak * 1e3,
                            found.mean_pom_c() * 1e3,
                            found.mean_prey_c() * 1e3
                        );
                        course = Some(found);
                    }
                    let index = world.corals.species.iter().position(|d| d.name == species);
                    let index = index.ok_or_else(|| format!("{} has no species {species:?}", path.display()))?;
                    let found = reef::hatch::Tank::of(&world, index)?;
                    println!(
                        "the tank's place for a frag: fine ({}, {}), {:.3} m/s, noon light {:.0}",
                        found.at.0, found.at.1, found.flow_m_s, found.noon_par
                    );
                    tank = Some(found);
                    let mut from = format!("the open water of {}", path.display());
                    if let Some(dir) = &water_log {
                        from += &format!(
                            ", its concentrations the mean of the last full tank day in {}, particles and drifting cells following that day",
                            dir.display()
                        );
                    }
                    (held, from)
                }
                None => {
                    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
                    let fresh = World::create(cfg, Params::default_params(), 0).map_err(|e| e.to_string())?;
                    (fresh.held_water(), "the water of a new small tank".to_string())
                }
            };
            let mut settings = reef::hatch::Settings::new(species, generations, population, days, seed, threads, held);
            settings.steps = steps;
            settings.tank = tank;
            settings.course = course;
            {
                let base = reef::hatch::base_world(&settings);
                let index = base.corals.species.iter().position(|d| d.name == settings.species);
                let site = reef::hatch::side_world::site_for(&base, index.unwrap_or(0), settings.tank.as_ref())?;
                println!(
                    "the hatchery's place: fine ({}, {}), {:.3} m/s, noon light {:.0}",
                    site.at.0, site.at.1, site.flow_m_s, site.noon_par
                );
            }
            if resume {
                let (done, best) = reef::hatch::stopped_at(&settings, &out)?;
                println!("taken up after generation {done}");
                settings.resume = Some((done, best));
            }
            let started = Instant::now();
            let stock = reef::hatch::hatch(&settings, &water_from, &out, &mut |g| {
                println!(
                    "generation {} of {generations}: best {:.4e}, median {:.4e} mol C, {} of {population} alive; the best laid down {:.3e} mol skeleton; polyps out {:.2} lit {:.2} dark, pulsing {:.2} lit {:.2} dark ({:.0} s)",
                    g.generation,
                    g.best,
                    g.median,
                    g.alive,
                    g.skeleton_gained,
                    g.behaviour.ext_lit,
                    g.behaviour.ext_dark,
                    g.behaviour.pulse_lit,
                    g.behaviour.pulse_dark,
                    started.elapsed().as_secs_f64()
                );
            })?;
            println!("wrote {} networks to {}", stock.len(), out.join("stock.bin").display());
            println!(
                "to use the stock, copy it to crates/reef-core/species/{}/stock.bin and build again",
                settings.species
            );
            Ok(())
        }
        Cmd::Migrate { file, out, settle_days, keep_params, threads } => {
            let opts = reef::migrate::MigrateOptions { settle_days, keep_params, threads };
            let verdict = reef::migrate::migrate(&file, &out, opts)?;
            print!("{}", reef::migrate::table(&verdict));
            println!("saved {}", out.display());
            if !verdict.settled {
                std::process::exit(2);
            }
            Ok(())
        }
        Cmd::Serve {
            data,
            world,
            listen,
            key_file,
            max_viewers,
            threads,
            keep_copies,
            keep_log_days,
            catch_up_hours,
            save_every_s,
            behind_proxy,
        } => reef::serve::serve(reef::serve::ServeOptions {
            data,
            world,
            listen,
            key_file,
            max_viewers,
            threads,
            keep_copies,
            keep_log_days,
            catch_up_hours,
            save_every_s,
            behind_proxy,
        }),
        Cmd::Experiment { which: ExperimentCmd::CoralRule { world, out, threads } } => {
            let pool = thread_pool(Some(threads))?;
            let report = pool.install(|| reef::experiment::coral_rule::run_files(&world, &out, threads))?;
            println!("fixed comparison: {} tank days, seeds {:?}", report.days, report.seeds);
            println!("saved {}", out.display());
            println!("Evidence only: the owner decides whether coral networks remain.");
            Ok(())
        }
        Cmd::Experiment { which: ExperimentCmd::Strata { file, out } } => {
            let strata = reef::experiment::strata::measure(&open_world(&file)?);
            reef::experiment::write_result(&strata, &out)?;
            print!("{}", reef::experiment::strata::table(&strata));
            println!("saved {}", out.display());
            Ok(())
        }
        Cmd::Experiment { which: ExperimentCmd::Swing { logs, from_day, to_day, clock_offset_hours, world, out } } => {
            use reef::experiment::swing::HourBasis;
            let basis = match (clock_offset_hours, world) {
                (Some(h), _) => HourBasis::Given(h),
                (None, Some(path)) => HourBasis::from_clock(&open_world(&path)?.clock, &path.display().to_string()),
                (None, None) => HourBasis::Step,
            };
            let swing = reef::experiment::swing::measure(&logs, from_day, to_day, &basis)?;
            reef::experiment::write_result(&swing, &out)?;
            print!("{}", reef::experiment::swing::table(&swing));
            println!("saved {}", out.display());
            Ok(())
        }
        Cmd::Experiment { which: ExperimentCmd::Succession { logs, every_days, out } } => {
            let succession = reef::experiment::succession::measure(&logs, every_days)?;
            reef::experiment::write_result(&succession, &out)?;
            print!("{}", reef::experiment::succession::table(&succession));
            println!("saved {}", out.display());
            Ok(())
        }
        Cmd::Info { file } => info(&file),
        Cmd::CheckData { dir } => check_data(&dir),
        Cmd::Bench { file, steps, threads } => bench(&file, steps, threads),
    }
}

/// Whether this program can serve the data directory `dir`: readable if it holds no live
/// file, or one of this program's file format. The installer asks this of a new version
/// before it replaces the old one.
fn check_data(dir: &Path) -> Result<(), String> {
    std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let live = reef::serve::store::live_file_in(dir);
    if !live.exists() {
        println!("readable: {} holds no tank", dir.display());
        return Ok(());
    }
    match reef::serve::store::load_current(&live) {
        Ok(_) => {
            println!("readable: {} is of this program's file format", live.display());
            Ok(())
        }
        Err(e) => Err(format!("this program cannot serve {}", reef::serve::store::load_error(&live, &e))),
    }
}

fn run_forward(
    file: &Path,
    days: f64,
    threads: Option<usize>,
    log_dir: Option<&Path>,
    feed: bool,
    feed_share: Option<f64>,
    out: &Path,
) -> Result<(), String> {
    if feed_share.is_some_and(|s| !(s.is_finite() && s >= 0.0)) {
        return Err("--feed-share must be a share of 0 or more".into());
    }
    if !(days.is_finite() && (0.0..=MAX_RUN_DAYS).contains(&days)) {
        return Err(format!("--days must be between 0 and {MAX_RUN_DAYS}"));
    }
    if same_file(file, out) {
        return Err("--out must not be the input file; a run never changes its input".into());
    }
    let mut world = open_world(file)?;
    let steps = (days * STEPS_PER_DAY as f64).floor() as u64;
    // Open the log and write to it before any work, so a log that cannot be written stops
    // the run at once.
    let mut log = match log_dir {
        Some(dir) => {
            let fail = |e: std::io::Error| format!("cannot write the log in {}: {e}", dir.display());
            let mut writer = LogWriter::open(dir).map_err(fail)?;
            writer.note(world.step, &format!("run of {steps} steps started")).map_err(fail)?;
            Some(writer)
        }
        None => None,
    };
    let pool = thread_pool(threads)?;
    // The run feeds a tank that holds living coral (`maintenance::evaluation_meal`); the
    // feeder comes back as the tank had it before the result is saved.
    let own_feeder = world.equip.feeder.clone();
    let own_share = world.params.equipment.feed_share_per_day;
    if let Some(share) = feed_share {
        world.params.equipment.feed_share_per_day = share;
    }
    let feeding = if feed {
        let line = maintenance::evaluation_line(&world);
        maintenance::evaluation_meal(&mut world, &own_feeder);
        line
    } else {
        // not fed means not fed: the tank's own meal times rest for the run too
        world.equip.feeder.times_s.clear();
        "feeding: none (--no-feed)".to_string()
    };
    println!("{feeding}");
    if let (Some(writer), Some(dir)) = (log.as_mut(), log_dir) {
        writer.note(world.step, &feeding).map_err(|e| format!("cannot write the log in {}: {e}", dir.display()))?;
    }
    let mut day_started = Instant::now();
    let mut steps_today = 0u64;
    pool.install(|| -> Result<(), String> {
        for _ in 0..steps {
            if feed && world.step.is_multiple_of(STEPS_PER_DAY) {
                maintenance::evaluation_meal(&mut world, &own_feeder);
            }
            let events = world.drain_events();
            if let Some(writer) = log.as_mut() {
                writer.record(&world, &events).map_err(|e| format!("writing the log failed: {e}"))?;
            }
            world.step();
            steps_today += 1;
            if world.step % STEPS_PER_DAY == 0 {
                check(&world)?;
                let ms = day_started.elapsed().as_secs_f64() * 1e3 / steps_today as f64;
                println!("{}", day_line(&world, ms));
                day_started = Instant::now();
                steps_today = 0;
            }
        }
        Ok(())
    })?;
    check(&world)?;
    world.equip.feeder = own_feeder;
    world.params.equipment.feed_share_per_day = own_share;
    save(&world, out).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("saved {} at step {}", out.display(), world.step);
    Ok(())
}

/// Stops a run whose world is no longer sound, before anything of it is saved.
fn check(world: &World) -> Result<(), String> {
    world
        .check_finite()
        .map_err(|problem| format!("step {}: the world went wrong: {problem}; nothing was saved", world.step))
}

/// Concentration in µmol per litre.
fn umol_l(world: &World, f: Field) -> f64 {
    world.conc_pool()[f as usize] * 1000.0
}

fn ph(world: &World) -> f64 {
    reef::migrate::ph(world)
}

fn day_line(world: &World, ms_per_step: f64) -> String {
    format!(
        "day {}: ammonia {:.2}, nitrite {:.2}, nitrate {:.2} µmol/L, pH {:.2}, {} strains, {:.2} ms/step",
        world.step / STEPS_PER_DAY,
        umol_l(world, Field::Tan),
        umol_l(world, Field::No2),
        umol_l(world, Field::No3),
        ph(world),
        world.reg.strains.len(),
        ms_per_step
    )
}

fn abilities_text(bits: u8) -> String {
    // one name per ability, in the order of `Ability::ALL`; the type makes a missing one a compile error
    let names: [&str; N_ABILITIES] =
        ["eat+O2", "NH3>NO2", "NO2>NO3", "eat+NO3", "light", "N2-fix", "graze", "silica shell"];
    Ability::ALL.iter().zip(names).filter(|(a, _)| bits & a.bit() != 0).map(|(_, n)| n).collect::<Vec<_>>().join(", ")
}

/// A species' needs in one line, as `reef info` prints them.
fn needs_text(n: &reef_core::coral::needs::Needs) -> String {
    let light = match (n.par_min, n.par_stress) {
        (None, _) => "light from: no light is enough".to_string(),
        (Some(lo), None) => format!("light from {lo:.0} µmol photons"),
        (Some(lo), Some(hi)) => format!("light from {lo:.0} µmol photons (stress above {hi:.0})"),
    };
    let current = match (n.flow_min, n.flow_grow) {
        (None, _) => "no current is enough".to_string(),
        (Some(live), None) => format!("current from {live:.2} m/s"),
        (Some(live), Some(grow)) => format!("current from {live:.2} m/s (grows from {grow:.2})"),
    };
    let saturation = n.omega_min.map_or(String::new(), |v| format!(", saturation above {v:.1}"));
    format!("needs: {light}, {current}, up to {:.0} °C{saturation}; feeds on {}", n.temp_max_c, n.feeds_on.join(", "))
}

fn info(file: &Path) -> Result<(), String> {
    let world = open_world(file)?;
    let cfg = &world.cfg;
    println!(
        "tank      {} x {} cells: {:.1} cm long, {:.1} cm tall, {:.1} cm deep, {:.1} L",
        cfg.length_cells,
        HEIGHT_CELLS,
        cfg.length_cells as f64 * CELL_M * 100.0,
        HEIGHT_CELLS as f64 * CELL_M * 100.0,
        cfg.depth_m * 100.0,
        cfg.gross_litres()
    );
    println!(
        "          seed {}, {} rock and sand cells, {} slots (a rock cell is a face, a back and an inside)",
        cfg.seed,
        world.grid.n_porous(),
        world.grid.n_slots()
    );
    println!(
        "          rock layer: {} rock and {} sand cells; front layer: {} rock and {} sand cells; {} slots in all",
        world.grid.n_inside(),
        world.grid.n_porous() - world.grid.n_inside(),
        world.front.n_inside(),
        world.front.n_porous() - world.front.n_inside(),
        world.n_slots()
    );
    println!(
        "          front water {:.1} cm, rock layer {:.1} cm, back water {:.1} cm; {:.1} L of open water",
        cfg.depth_m * FRONT_SHARE * 100.0,
        cfg.depth_m * ROCK_SHARE * 100.0,
        cfg.depth_m * BACK_SHARE * 100.0,
        world.volumes().pool_m3 * 1000.0
    );
    println!("time      step {}, tank day {:.2}", world.step, world.step as f64 / STEPS_PER_DAY as f64);
    let c = world.conc_pool();
    println!(
        "water     {:.1} °C, pH {:.2}, alkalinity {:.2} eq/m³, calcium {:.2} mol/m³, oxygen {:.0} µmol/L",
        world.temp_c,
        ph(&world),
        c[Field::Alk as usize],
        c[Field::Ca as usize],
        umol_l(&world, Field::O2)
    );
    println!(
        "nutrients ammonia {:.2}, nitrite {:.2}, nitrate {:.2}, phosphate {:.3} µmol/L",
        umol_l(&world, Field::Tan),
        umol_l(&world, Field::No2),
        umol_l(&world, Field::No3),
        umol_l(&world, Field::Po4)
    );
    let total: f64 = world.reg.strains.iter().map(|s| s.total_c()).sum();
    println!("life      {} strains, {:.3e} mol C in total (rock insides included)", world.reg.strains.len(), total);
    let mut strains: Vec<_> = world.reg.strains.iter().collect();
    strains.sort_by(|a, b| b.total_c().total_cmp(&a.total_c()));
    for s in strains.iter().take(12) {
        let parent = s.parent.map_or("seed".to_string(), |p| format!("from {p}"));
        println!("          #{:<5} {:<9} {:.3e} mol C  {}", s.id, parent, s.total_c(), abilities_text(s.abilities));
    }
    if strains.len() > 12 {
        println!("          ... and {} smaller ones", strains.len() - 12);
    }
    let colonies = &world.corals.colonies;
    println!(
        "corals    {} colonies, {} alive, {} patches of at most {}",
        colonies.len(),
        colonies.iter().filter(|c| c.alive).count(),
        world.corals.n_patches(),
        world.params.coral.max_patches
    );
    for c in colonies {
        println!(
            "          #{:<5} {:<24} {:<5} layer, {}, {} cells, tissue {:.3e} mol C, skeleton {:.3e} mol",
            c.id,
            world.corals.species[c.species as usize].name,
            format!("{:?}", c.layer).to_lowercase(),
            if c.alive { "alive" } else { "dead" },
            c.cells.len(),
            c.tissue_c(),
            c.skeleton_mol
        );
    }
    for sp in &world.corals.species {
        println!("species   {}, {} stock networks", sp.name, sp.stock.len());
        println!("          {}", needs_text(&sp.needs(&world.params)));
    }
    let inv = world.inventory();
    println!(
        "matter    C {:.6e}, N {:.6e}, P {:.6e}, O {:.6e}, Ca {:.6e} mol (in the tank, plus exported, minus imported)",
        inv.c, inv.n, inv.p, inv.o, inv.ca
    );
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    println!(
        "file      {} bytes, CRC-32 of the world {:08x}",
        bytes.len(),
        u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]])
    );
    Ok(())
}

fn bench(file: &Path, steps: u64, threads: Option<usize>) -> Result<(), String> {
    if steps == 0 {
        return Err("--steps must be at least 1".into());
    }
    let mut world = open_world(file)?;
    let pool = thread_pool(threads)?;
    let (mut total, mut worst) = (0.0f64, 0.0f64);
    pool.install(|| {
        for _ in 0..steps {
            let started = Instant::now();
            world.step();
            let ms = started.elapsed().as_secs_f64() * 1e3;
            total += ms;
            worst = worst.max(ms);
        }
    });
    println!(
        "{steps} steps on {} threads, {} strains: mean {:.2} ms, worst {:.2} ms per step",
        pool.current_num_threads(),
        world.reg.strains.len(),
        total / steps as f64,
        worst
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ability_has_a_name() {
        assert_eq!(abilities_text(Ability::Shell.bit()), "silica shell");
        let all = Ability::ALL.iter().fold(0u8, |bits, a| bits | a.bit());
        assert_eq!(abilities_text(all).split(", ").count(), Ability::ALL.len());
        // each single ability has exactly one name in both `info` and the experiments (no "+", no "no ability")
        for a in Ability::ALL {
            let group = reef::experiment::group_name(a.bit());
            assert!(!group.contains('+') && group != "no ability", "{group}");
            assert!(!abilities_text(a.bit()).contains(", "));
        }
    }

    #[test]
    fn new_makes_the_reference_tank_by_default() {
        let cli = Cli::try_parse_from(["reef", "new", "--seed", "7", "--out", "r.reef"]).unwrap();
        let Cmd::New { seed, length_cells, depth_m, .. } = cli.command else { panic!("not `new`") };
        let cfg = WorldConfig { length_cells, depth_m, seed };
        cfg.validate().unwrap();
        // as `reef info` prints it
        assert_eq!((cfg.length_cells, HEIGHT_CELLS), (216, 90));
        assert_eq!(format!("{:.1} L", cfg.gross_litres()), "454.9 L");
    }

    #[test]
    fn coral_rule_cli_refuses_a_missing_world_without_output() {
        let root = std::env::temp_dir().join(format!("reef-coral-rule-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let out = root.join("comparison.json");
        let cli = Cli::try_parse_from([
            "reef", "experiment", "coral-rule", "--world", root.join("missing.reef").to_str().unwrap(),
            "--out", out.to_str().unwrap(), "--threads", "1",
        ]).unwrap();
        assert!(run(cli).unwrap_err().contains("missing.reef"));
        assert!(!out.exists());
    }

    #[test]
    fn trochus_hatch_is_refused_before_water_or_output_io() {
        let root = std::env::temp_dir().join(format!("reef-rule-hatch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let missing = root.join("missing.reef");
        let out = root.join("out");
        let cli = Cli::try_parse_from([
            "reef", "hatch", "--species", "trochus", "--generations", "1", "--steps", "1",
            "--water", missing.to_str().unwrap(), "--out", out.to_str().unwrap(),
        ]).unwrap();
        assert_eq!(run(cli).unwrap_err(), "trochus is a rule species: its dials evolve in the tank; it has no hatchery");
        assert!(!out.exists());
        assert_eq!(hatch_route("pocillopora_damicornis"), Ok(HatchRoute::Coral));
        assert_eq!(hatch_route("montipora_capricornis"), Ok(HatchRoute::Coral));
        assert!(hatch_route("exaiptasia_diaphana").unwrap_err().contains("is an anemone"));
        let _ = std::fs::remove_dir_all(root);
    }
}
