//! `reef migrate`, driven the way a person would drive it. What a migration does is tested on
//! the library (`reef::migrate`); here the program's own part: the table it prints, the file it
//! writes and its exit code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::{Params, World, WorldConfig, load, save};

fn reef(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_reef")).current_dir(dir).args(args).output().expect("the program starts")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("reef-migrate-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A tank that is run in: a fresh tank is not, so the ammonia, nitrite and dead material it
/// starts with are removed, in the water and in the pores.
fn calm() -> World {
    let mut w =
        World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 }, Params::default_params(), 0).unwrap();
    use Field::*;
    for f in [Tan, No2, DomLC, DomLN, DomLP, DomRC, DomRN, DomRP, PomC, PomN, PomP] {
        w.pool[f as usize] = 0.0;
        w.pore.f[f as usize].fill(0.0);
    }
    w
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

/// The smallest tank of format 7, six steps old, written by the program of the previous
/// release (master at commit e361680: `reef new --seed 7 --length-cells 75 --depth-m 0.3
/// --start-unix 0`, then `reef run --days 0.0007`). Its parameters hold the old feeding share
/// of 0.02.
fn tiny_v7() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-v7.reef")
}

/// The one normal test of `reef migrate` through the program: a tank of the previous release
/// is carried to format 8 with its own parameters and no settle days, so nothing is stepped
/// and the verdict is "not settled", exit code 2.
#[test]
fn migrate_carries_a_format_7_tank_prints_the_verdict_saves_and_exits_2_when_not_settled() {
    let dir = temp_dir("program");
    std::fs::copy(tiny_v7(), dir.join("a.reef")).unwrap();
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    assert_eq!(before[8..12], 7u32.to_le_bytes(), "the fixture is of format 7");
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "0", "--keep-params", "--out", "b.reef"]);
    let text = stdout(&o);
    assert_eq!(
        code(&o),
        2,
        "{text}
{}",
        stderr(&o)
    );
    assert!(text.contains("before") && text.contains("after") && text.contains("ammonia"), "{text}");
    assert!(text.contains("note: file format 7 upgraded to 9"), "{text}");
    assert!(text.contains("the current computed in three dimensions, once"), "{text}");
    assert!(!text.contains("feeding share"), "{text}");
    assert!(text.contains("note: no settle days were run"), "{text}");
    assert!(text.contains("NOT SETTLED: the tank is lost or still unsettled"), "{text}");
    assert!(
        text.ends_with(
            "saved b.reef
"
        ),
        "{text}"
    );
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before, "the input is not changed");
    let out = std::fs::read(dir.join("b.reef")).unwrap();
    assert_eq!(out[8..12], reef_core::save::VERSION.to_le_bytes());
    let b = load(&dir.join("b.reef")).unwrap();
    assert_eq!(b.step, 6);
    assert!(b.current.fits(b.grid.w, b.grid.h) && b.plume.is_empty() && b.plumes);
    assert_eq!(b.params.equipment.feed_share_per_day, 0.02, "kept as the format 7 tank held it");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "long: a run-in tank settles for three real days under the current rules, and the program says so with exit code 0"]
fn a_current_file_migrates_and_settles() {
    let dir = temp_dir("settles");
    let w = calm();
    let start = w.step;
    save(&w, &dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "3", "--out", "b.reef"]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    assert!(stdout(&o).contains("settled: the tank recovered under the current rules"), "{}", stdout(&o));
    let b = load(&dir.join("b.reef")).unwrap();
    assert_eq!(b.step, start + 3 * STEPS_PER_DAY);
    // the clock went back by the days settled, as after a fast forward: the output sits at the
    // input's tank time
    assert_eq!(b.clock.start_unix_s, w.clock.start_unix_s - 3 * 86400);
    let tank_time = |w: &World| w.clock.start_unix_s + w.step as i64 * 10;
    assert_eq!(tank_time(&b), tank_time(&w));
    assert!(stdout(&o).contains("clock moved back 3 days"), "{}", stdout(&o));
    std::fs::remove_dir_all(dir).unwrap();
}
