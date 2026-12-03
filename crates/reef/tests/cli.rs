//! The `reef` program, driven the way a person would drive it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    let dir = std::env::temp_dir().join(format!("reef-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Creates the smallest tank as `a.reef` in `dir`.
fn small_world(dir: &Path) {
    let o = reef(
        dir,
        &["new", "--seed", "7", "--length-cells", "150", "--depth-m", "0.3", "--start-unix", "0", "--out", "a.reef"],
    );
    assert!(o.status.success(), "{}", stderr(&o));
}

#[test]
fn new_run_info() {
    let dir = temp_dir("new-run-info");
    small_world(&dir);
    assert!(dir.join("a.reef").exists());
    let o = reef(&dir, &["run", "a.reef", "--days", "0.01", "--log", "logs", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(dir.join("b.reef").exists());
    assert!(dir.join("logs/measurements-day-000000.jsonl").exists());
    let o = reef(&dir, &["info", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("step 86"), "0.01 days is 86.4 steps and rounds down:\n{text}");
    assert!(text.contains("72.9 L"), "{text}");
    assert!(text.contains("7 strains"), "{text}");
    let o = reef(&dir, &["info", "a.reef"]);
    assert!(stdout(&o).contains("step 0"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn run_prints_one_line_per_tank_day() {
    let dir = temp_dir("progress");
    small_world(&dir);
    let o = reef(&dir, &["run", "a.reef", "--days", "0.02", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(!dir.join("logs").exists(), "no log directory unless asked for");
    let o = reef(&dir, &["run", "a.reef", "--days", "1.01", "--threads", "2", "--out", "c.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    let days = text.lines().filter(|l| l.starts_with("day ")).count();
    assert_eq!(days, 1, "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn info_of_reference_tank_shows_its_volume() {
    let dir = temp_dir("reference");
    let o = reef(&dir, &["new", "--seed", "7", "--out", "r.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&reef(&dir, &["info", "r.reef"]));
    assert!(text.contains("454.9 L"), "{text}");
    assert!(text.contains("432 x 180"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unwritable_log_dir_fails_cleanly() {
    let dir = temp_dir("unwritable");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["run", "a.reef", "--days", "1", "--log", "/proc/nope", "--out", "b.reef"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("/proc/nope"), "{}", stderr(&o));
    assert!(!dir.join("b.reef").exists(), "nothing is written when the run cannot start");
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_to_overwrite_its_input() {
    let dir = temp_dir("overwrite");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    for out in ["a.reef", "./a.reef"] {
        let o = reef(&dir, &["run", "a.reef", "--days", "0.01", "--out", out]);
        assert_eq!(o.status.code(), Some(1), "--out {out}");
    }
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn layouts_writes_one_png_per_seed() {
    let dir = temp_dir("layouts");
    let o = reef(&dir, &["layouts", "--seeds", "1,2", "--length-cells", "150", "--out", "previews"]);
    assert!(o.status.success(), "{}", stderr(&o));
    for seed in [1, 2] {
        let path = dir.join(format!("previews/layout-{seed}.png"));
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let reader = dec.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (150, 180));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_input_is_an_error_not_a_crash() {
    let dir = temp_dir("bad");
    std::fs::write(dir.join("notes.txt"), b"this is not a world").unwrap();
    let o = reef(&dir, &["info", "notes.txt"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("not a reef world file"), "{}", stderr(&o));
    assert_eq!(reef(&dir, &["info", "missing.reef"]).status.code(), Some(1));
    // a tank outside the allowed sizes
    let o = reef(&dir, &["new", "--seed", "1", "--length-cells", "20", "--out", "tiny.reef"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(!dir.join("tiny.reef").exists());
    // a negative or absurd duration
    small_world(&dir);
    for days in ["-1", "nan", "1e12"] {
        let o = reef(&dir, &["run", "a.reef", "--days", days, "--out", "b.reef"]);
        assert_ne!(o.status.code(), Some(0), "--days {days} was accepted");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bench_reports_step_times() {
    let dir = temp_dir("bench");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["bench", "a.reef", "--steps", "20", "--threads", "1"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("mean") && text.contains("worst") && text.contains("ms"), "{text}");
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before, "bench never changes the file");
    std::fs::remove_dir_all(dir).unwrap();
}
