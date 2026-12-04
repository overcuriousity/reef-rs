//! `reef experiment`, driven the way a person would drive it.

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
    let dir = std::env::temp_dir().join(format!("reef-experiment-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A small tank, run for 200 steps, as `b.reef` in `dir`.
fn small_run(dir: &Path) {
    let o = reef(
        dir,
        &["new", "--seed", "7", "--length-cells", "150", "--depth-m", "0.3", "--start-unix", "0", "--out", "a.reef"],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let o = reef(dir, &["run", "a.reef", "--days", "0.0232", "--out", "b.reef"]);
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
    assert_eq!(v["step"], 200);
    assert_eq!(v["depth_bins"].as_array().unwrap().len(), 6);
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
fn strata_on_a_missing_file_is_an_error() {
    let dir = temp_dir("missing");
    let o = reef(&dir, &["experiment", "strata", "nothing.reef", "--out", "strata.json"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("nothing.reef"), "{}", stderr(&o));
    assert!(!dir.join("strata.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
