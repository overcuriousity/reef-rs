//! Carrying a tank to the current rules and judging whether it settles.

use std::path::Path;

use reef_core::carbonate::solve;
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::save::{self, SaveError};
use reef_core::{Params, World};

use crate::serve::maintenance;

/// Total ammonia over the last two settle days must stay below this, mol/m³.
const TAN_LIMIT: f64 = 3.0e-3;
/// Nitrite likewise.
const NO2_LIMIT: f64 = 1.0e-3;
const DRIFT_LIMIT: f64 = 1e-9;
/// What the upgrade from format 2 does to a tank's rock; see `World::from_v2`.
const CLEAN_SURFACES: &str = "Rock surfaces start clean: all films, nitrifiers included, were moved to the rock insides. \
     Expect ammonia and nitrite to rise for days to weeks until the surfaces are grown over again from the open water.";

pub struct MigrateOptions {
    pub settle_days: u32,
    pub keep_params: bool,
    pub threads: Option<usize>,
}

/// Water readings of a tank; concentrations in mol/m³.
#[derive(Clone, Debug)]
pub struct Readings {
    pub tan: f64,
    pub no2: f64,
    pub no3: f64,
    pub ph: f64,
    pub strains: usize,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub from_version: u32,
    pub settled: bool,
    pub before: Readings,
    pub after: Readings,
    pub drift: f64,
    pub notes: Vec<String>,
}

/// pH on the total scale of the open water.
pub fn ph(world: &World) -> f64 {
    let c = world.conc_pool();
    let p = &world.params.physics;
    solve(c[Field::Dic as usize], c[Field::Alk as usize], c[Field::Ca as usize], world.temp_c, p.salinity, p.rho_sw)
        .ph_total
}

pub fn readings(world: &World) -> Readings {
    let c = world.conc_pool();
    Readings {
        tan: c[Field::Tan as usize],
        no2: c[Field::No2 as usize],
        no3: c[Field::No3 as usize],
        ph: ph(world),
        strains: world.reg.strains.len(),
    }
}

fn load_error(path: &Path, e: SaveError) -> String {
    let name = path.display();
    match e {
        SaveError::UnsupportedVersion(v) if v > save::VERSION => {
            format!("{name}: format {v} is newer than this program's format {}; use a newer reef", save::VERSION)
        }
        SaveError::UnsupportedVersion(v) => {
            format!("{name}: no upgrade from format {v} to format {}", save::VERSION)
        }
        e => format!("{name}: {e}"),
    }
}

/// Carries the tank in `input` to the current format and rules, lets it settle, and writes the
/// result to `out` whether or not it settled. The input file is never changed.
pub fn migrate(input: &Path, out: &Path, opts: MigrateOptions) -> Result<Verdict, String> {
    let mut pool = rayon::ThreadPoolBuilder::new();
    if let Some(n) = opts.threads {
        if n == 0 {
            return Err("--threads must be at least 1".into());
        }
        pool = pool.num_threads(n);
    }
    let pool = pool.build().map_err(|e| format!("cannot start worker threads: {e}"))?;
    if let (Ok(a), Some(name)) = (input.canonicalize(), out.file_name()) {
        let dir = match out.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => ".".into(),
        };
        if dir.canonicalize().is_ok_and(|d| d.join(name) == a) {
            return Err("--out must not be the input file; a migration never changes its input".into());
        }
    }
    let (mut world, from_version) = save::load_any(input).map_err(|e| load_error(input, e))?;
    let mut notes = Vec::new();
    if from_version != save::VERSION {
        notes.push(format!("file format {from_version} upgraded to {}", save::VERSION));
    }
    if from_version == 2 {
        notes.push(CLEAN_SURFACES.into());
    }
    let before = readings(&world);
    if !opts.keep_params {
        world.replace_params(Params::default_params()).map_err(|e| format!("the current parameters: {e}"))?;
        notes.push("parameters replaced by the current defaults".into());
    }

    // Settle under the fast-forward rules; the key holder's own settings come back after.
    // They are set directly, not through commands, so no action the key holder never took is
    // recorded.
    let own = maintenance::fast_forward_rules(&mut world);
    let start = world.inventory();
    let steps = opts.settle_days as u64 * STEPS_PER_DAY;
    let window_from = world.step + steps.saturating_sub(2 * STEPS_PER_DAY);
    let (mut max_tan, mut max_no2) = (0.0f64, 0.0f64);
    pool.install(|| {
        for _ in 0..steps {
            world.step();
            if world.step > window_from {
                let c = world.conc_pool();
                max_tan = max_tan.max(c[Field::Tan as usize]);
                max_no2 = max_no2.max(c[Field::No2 as usize]);
            }
        }
    });
    maintenance::restore(&mut world, own);
    // As a fast forward does: the clock goes back by the days run, so the tank sits at the
    // input's tank time and the time of day is unchanged.
    world.shift_clock(-(opts.settle_days as i64) * 86400);
    notes.push(format!(
        "{} settle days run under the fast-forward rules, not logged; clock moved back {} days",
        opts.settle_days, opts.settle_days
    ));

    let finite = world.check_finite();
    let drift = world.drift_since(start);
    let after = readings(&world);
    let (settled, judged) = judge(finite, drift, after.strains, steps, max_tan, max_no2);
    notes.extend(judged);

    save::save(&world, out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(Verdict { from_version, settled, before, after, drift, notes })
}

/// Whether the tank settled, and the reasons it did not, from what the settling run measured.
fn judge(
    finite: Result<(), String>,
    drift: f64,
    strains: usize,
    steps: u64,
    max_tan: f64,
    max_no2: f64,
) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    if let Err(problem) = finite {
        notes.push(format!("not finite: {problem}"));
    }
    if !(drift < DRIFT_LIMIT) {
        notes.push(format!("matter drifted by {drift:.3e}"));
    }
    if strains == 0 {
        notes.push("no strain is alive".into());
    }
    if steps == 0 {
        notes.push("no settle days were run".into());
    }
    if !(max_tan < TAN_LIMIT) {
        notes.push(format!("ammonia reached {:.2} µmol/L in the last two days", max_tan * 1000.0));
    }
    if !(max_no2 < NO2_LIMIT) {
        notes.push(format!("nitrite reached {:.2} µmol/L in the last two days", max_no2 * 1000.0));
    }
    (notes.is_empty(), notes)
}

/// The verdict as a before/after table, ending with the plain answer.
pub fn table(v: &Verdict) -> String {
    let row = |name: &str, b: f64, a: f64| format!("{name:<10}{b:>12.2}{a:>12.2}\n");
    let mut s = format!("{:<10}{:>12}{:>12}\n", "", "before", "after");
    s += &row("ammonia", v.before.tan * 1000.0, v.after.tan * 1000.0);
    s += &row("nitrite", v.before.no2 * 1000.0, v.after.no2 * 1000.0);
    s += &row("nitrate", v.before.no3 * 1000.0, v.after.no3 * 1000.0);
    s += &row("pH", v.before.ph, v.after.ph);
    s += &format!("{:<10}{:>12}{:>12}\n", "strains", v.before.strains, v.after.strains);
    s += "(ammonia, nitrite, nitrate in µmol/L)\n";
    for n in &v.notes {
        s += &format!("note: {n}\n");
    }
    s += if v.settled {
        "settled: the tank recovered under the current rules\n"
    } else {
        "NOT SETTLED: the tank is lost or still unsettled\n"
    };
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> (bool, Vec<String>) {
        judge(Ok(()), 0.0, 3, 10, 1.0e-3, 1.0e-4)
    }

    #[test]
    fn a_quiet_tank_settles() {
        assert_eq!(ok(), (true, vec![]));
    }

    #[test]
    fn drift_over_the_limit_fails() {
        let (settled, notes) = judge(Ok(()), 1e-6, 3, 10, 1.0e-3, 1.0e-4);
        assert!(!settled && notes.len() == 1 && notes[0].contains("drifted"), "{notes:?}");
    }

    #[test]
    fn nan_readings_fail() {
        for (drift, tan, no2) in [(f64::NAN, 0.0, 0.0), (0.0, f64::NAN, 0.0), (0.0, 0.0, f64::NAN)] {
            assert!(!judge(Ok(()), drift, 3, 10, tan, no2).0);
        }
        let (settled, notes) = judge(Err("pool".into()), 0.0, 3, 10, 0.0, 0.0);
        assert!(!settled && notes[0].contains("not finite"), "{notes:?}");
    }

    #[test]
    fn nitrite_over_the_limit_names_nitrite_only() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 10, 1.0e-3, 2.0e-3);
        assert!(!settled && notes.len() == 1 && notes[0].contains("nitrite"), "{notes:?}");
    }

    #[test]
    fn ammonia_over_the_limit_names_ammonia_only() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 10, 5.0e-3, 0.0);
        assert!(!settled && notes.len() == 1 && notes[0].contains("ammonia"), "{notes:?}");
    }

    #[test]
    fn zero_steps_fail() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 0, 0.0, 0.0);
        assert!(!settled && notes.iter().any(|n| n.contains("no settle days")), "{notes:?}");
    }

    #[test]
    fn no_strain_fails() {
        let (settled, notes) = judge(Ok(()), 0.0, 0, 10, 0.0, 0.0);
        assert!(!settled && notes.iter().any(|n| n.contains("no strain")), "{notes:?}");
    }
}
