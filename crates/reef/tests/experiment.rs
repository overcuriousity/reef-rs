//! `reef experiment`, driven the way a person would drive it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use reef_core::config::STEPS_PER_DAY;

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
    let dir = std::env::temp_dir().join(format!("reef-experiment-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Puts the smallest tank into `dir` as `a.reef`. It is made by `reef new` once per run of these
/// tests, as making a tank takes a second or two, and copied for each test.
fn small_world(dir: &Path) {
    static MADE: OnceLock<PathBuf> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let template = temp_dir("template");
        let new = ["new", "--seed", "7", "--length-cells", "75", "--depth-m", "0.3", "--start-unix", "0"];
        let o = reef(&template, &[&new[..], &["--out", "a.reef"]].concat());
        assert!(o.status.success(), "{}", stderr(&o));
        template.join("a.reef")
    });
    std::fs::copy(made, dir.join("a.reef")).unwrap();
}

/// The smallest tank, run for 8 steps, as `b.reef` in `dir`.
fn small_run(dir: &Path) {
    small_world(dir);
    let o = reef(dir, &["run", "a.reef", "--days", "0.001", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
}

#[test]
fn strata_writes_its_result() {
    let dir = temp_dir("strata");
    small_run(&dir);
    let o = reef(&dir, &["experiment", "strata", "b.reef", "--out", "strata.json"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("strata.json")).unwrap()).unwrap();
    assert_eq!(v["step"], 8);
    let places: Vec<&str> = v["places"].as_array().unwrap().iter().map(|p| p["place"].as_str().unwrap()).collect();
    assert_eq!(places, reef::experiment::strata::PLACES);
    assert!(v["rock_vs_sand"].is_object());
    assert!(!v["groups"].as_array().unwrap().is_empty());
    assert!(stdout(&o).contains("ammonia oxidiser"), "{}", stdout(&o));
    // the same world gives the same file
    let first = std::fs::read(dir.join("strata.json")).unwrap();
    let o = reef(&dir, &["experiment", "strata", "b.reef", "--out", "again.json"]);
    assert!(o.status.success());
    assert_eq!(first, std::fs::read(dir.join("again.json")).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "a saved 3 mm tank is refused until file format 4 merges it onto 6 mm cells (stage 2 Task 3)"]
fn strata_measures_an_upgraded_format_2_tank() {
    // the saved reference tank is format 2: on loading, all of its rock biomass goes inside
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
    assert_eq!(std::fs::read(&input).unwrap()[8..12], 2u32.to_le_bytes(), "the saved reference tank is format 2");
    let dir = temp_dir("strata-format-2");
    let o = reef(&dir, &["experiment", "strata", input.to_str().unwrap(), "--out", "strata.json"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("strata.json")).unwrap()).unwrap();
    let places = v["places"].as_array().unwrap();
    assert!(places[1]["slots"].as_u64().unwrap() > 0, "the tank has rock insides");
    // the attached carbon of the rock is inside: the groups' shares there are not zero
    let inside: f64 = v["groups"].as_array().unwrap().iter().map(|g| g["by_place"][1].as_f64().unwrap()).sum();
    assert!(inside > 0.0, "{}", stdout(&o));
    for line in ["rock surface", "rock inside", "rock inside behind films", "sand 10+"] {
        assert!(stdout(&o).lines().any(|l| l.starts_with(line)), "no row {line}:\n{}", stdout(&o));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strata_on_a_missing_file_is_an_error() {
    let dir = temp_dir("missing");
    let o = reef(&dir, &["experiment", "strata", "nothing.reef", "--out", "strata.json"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("nothing.reef"), "{}", stderr(&o));
    assert!(!dir.join("strata.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

/// The smallest tank run for 86 steps (0.01 days) with a measurement log in `log/`, so a log as
/// the program writes it: 15 `chem` rows, a row every six steps, and `strains` rows at steps 0
/// and 60, all in the file of day 0. Made once, shared by the tests that read it (they only write
/// result files of their own into it).
fn logged_run() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = temp_dir("logged");
        small_world(&dir);
        let o = reef(&dir, &["run", "a.reef", "--days", "0.01", "--log", "log", "--out", "b.reef"]);
        assert!(o.status.success(), "{}", stderr(&o));
        std::fs::remove_file(dir.join("a.reef")).unwrap();
        std::fs::remove_file(dir.join("b.reef")).unwrap();
        dir
    })
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn swing_writes_its_result() {
    let dir = logged_run();
    let o = reef(dir, &["experiment", "swing", "log", "--from-day", "0", "--to-day", "1", "--out", "swing.json"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let v = read_json(&dir.join("swing.json"));
    let days = v["days"].as_array().unwrap();
    // the log holds 86 steps of day 0 only: day 1 is named as missing, and the run finishes
    assert_eq!(days.len(), 1);
    assert_eq!(days[0]["chem_rows"], 15, "a row every six steps, from step 0");
    // a whole day of such rows is a complete day; how a complete day is measured is the unit
    // tests' (`swing::tests`)
    assert!(STEPS_PER_DAY as usize / 6 >= reef::experiment::swing::MIN_ROWS);
    assert_eq!(days[0]["complete"], false);
    assert!(days[0]["o2_max"].as_f64().unwrap() >= days[0]["o2_min"].as_f64().unwrap());
    assert_eq!(v["missing_days"], serde_json::json!([1]));
    assert_eq!(v["complete_days"], 0);
    assert!(v["mean_o2_swing"].is_null());
    assert!(stdout(&o).contains("O2 swing mean"), "{}", stdout(&o));
    // the same log gives the same file
    let first = std::fs::read(dir.join("swing.json")).unwrap();
    let o = reef(dir, &["experiment", "swing", "log", "--from-day", "0", "--to-day", "1", "--out", "swing-again.json"]);
    assert!(o.status.success());
    assert_eq!(first, std::fs::read(dir.join("swing-again.json")).unwrap());
    // several directories are read as one log: the same directory twice changes nothing
    let o = reef(
        dir,
        &["experiment", "swing", "log", "log", "--from-day", "0", "--to-day", "1", "--out", "swing-twice.json"],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(first, std::fs::read(dir.join("swing-twice.json")).unwrap());
}

#[test]
fn swing_on_a_missing_log_is_an_error() {
    let dir = temp_dir("swing-missing");
    let o = reef(&dir, &["experiment", "swing", "nothing", "--from-day", "0", "--to-day", "1", "--out", "swing.json"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("nothing"), "{}", stderr(&o));
    assert!(!dir.join("swing.json").exists());
    let o = reef(&dir, &["experiment", "swing", "nothing", "--from-day", "5", "--to-day", "1", "--out", "swing.json"]);
    assert!(!o.status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn succession_writes_its_result() {
    let dir = logged_run();
    let o = reef(dir, &["experiment", "succession", "log", "--every-days", "1", "--out", "succession.json"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let v = read_json(&dir.join("succession.json"));
    let periods = v["periods"].as_array().unwrap();
    assert_eq!(periods.len(), 1);
    assert_eq!(periods[0]["end_day"], 1);
    assert!(periods[0]["living"].as_u64().unwrap() > 0);
    assert!(periods[0]["carbon_by_pigment"]["None"].is_number());
    assert!(v["first_day_dominant"].as_object().unwrap().contains_key("Brown"));
    assert!(stdout(&o).contains("ammonia oxidiser"), "{}", stdout(&o));
    let first = std::fs::read(dir.join("succession.json")).unwrap();
    let o = reef(dir, &["experiment", "succession", "log", "--every-days", "1", "--out", "succession-again.json"]);
    assert!(o.status.success());
    assert_eq!(first, std::fs::read(dir.join("succession-again.json")).unwrap());
}

#[test]
fn succession_on_a_missing_log_is_an_error() {
    let dir = temp_dir("succession-missing");
    let o = reef(&dir, &["experiment", "succession", "nothing", "--every-days", "7", "--out", "s.json"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("nothing"), "{}", stderr(&o));
    assert!(!dir.join("s.json").exists());
    let o = reef(&dir, &["experiment", "succession", "nothing", "--every-days", "0", "--out", "s.json"]);
    assert!(!o.status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn swing_hours_follow_the_world_clock_or_the_given_offset() {
    let dir = logged_run();
    // a world whose clock starts at 05:00 (UTC offset 0): the hours move by 5
    small_world(dir);
    let mut w5 = reef_core::load(&dir.join("a.reef")).unwrap();
    w5.clock.start_unix_s = 18000;
    reef_core::save(&w5, &dir.join("w5.reef")).unwrap();
    std::fs::remove_file(dir.join("a.reef")).unwrap();
    let swing = |extra: &[&str], out: &str| {
        let mut args = vec!["experiment", "swing", "log", "--from-day", "0", "--to-day", "0", "--out", out];
        args.extend_from_slice(extra);
        reef(dir, &args)
    };
    let o = swing(&[], "sw-step.json");
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("not the lamp's hour") && !stdout(&o).contains("tank hour"), "{}", stdout(&o));
    let step = read_json(&dir.join("sw-step.json"));
    assert_eq!(step["offset_source"], "none");
    assert!(step["clock_offset_hours"].is_null());

    let o = swing(&["--world", "w5.reef"], "sw-world.json");
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("w5.reef"), "{}", stdout(&o));
    let world = read_json(&dir.join("sw-world.json"));
    assert_eq!(world["offset_source"], "world file");
    assert_eq!(world["clock_offset_hours"], 5.0);
    let h0 = step["days"][0]["o2_max_hour"].as_f64().unwrap();
    let h1 = world["days"][0]["o2_max_hour"].as_f64().unwrap();
    assert!((h1 - (h0 + 5.0).rem_euclid(24.0)).abs() < 1e-9, "{h0} {h1}");

    let o = swing(&["--clock-offset-hours", "5"], "sw-given.json");
    assert!(o.status.success(), "{}", stderr(&o));
    let given = read_json(&dir.join("sw-given.json"));
    assert_eq!(given["offset_source"], "given");
    assert_eq!(given["days"], world["days"]);

    // both together is an error and writes nothing
    let o = swing(&["--world", "w5.reef", "--clock-offset-hours", "5"], "sw-both.json");
    assert!(!o.status.success());
    assert!(!dir.join("sw-both.json").exists());
    // a missing world file is an error naming it
    let o = swing(&["--world", "nowhere.reef"], "sw-nowhere.json");
    assert!(!o.status.success());
    assert!(stderr(&o).contains("nowhere.reef"), "{}", stderr(&o));
}
