//! `reef migrate`, driven the way a person would drive it.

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

fn fresh() -> World {
    World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 7 }, Params::default_params(), 0).unwrap()
}

/// A tank that is run in: a fresh tank is not, so the ammonia, nitrite and dead material it
/// starts with are removed, in the water and in the pores.
fn calm() -> World {
    let mut w = fresh();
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

#[test]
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

#[test]
fn the_input_file_is_never_changed() {
    let dir = temp_dir("input");
    save(&calm(), &dir.join("a.reef")).unwrap();
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "a.reef"]);
    assert_eq!(code(&o), 1);
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

fn with_version(dir: &Path, version: u32) {
    save(&fresh(), &dir.join("a.reef")).unwrap();
    let mut bytes = std::fs::read(dir.join("a.reef")).unwrap();
    bytes[8..12].copy_from_slice(&version.to_le_bytes());
    std::fs::write(dir.join("v.reef"), bytes).unwrap();
}

#[test]
fn a_newer_format_is_refused() {
    let dir = temp_dir("newer");
    let newer = save::VERSION + 1;
    with_version(&dir, newer);
    let o = reef(&dir, &["migrate", "v.reef", "--settle-days", "1", "--out", "b.reef"]);
    assert_eq!(code(&o), 1);
    let message = stderr(&o);
    assert!(message.contains(&newer.to_string()) && message.contains(&save::VERSION.to_string()), "{message}");
    assert!(!dir.join("b.reef").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_older_format_without_a_step_is_refused() {
    let dir = temp_dir("older");
    with_version(&dir, 1);
    let o = reef(&dir, &["migrate", "v.reef", "--settle-days", "1", "--out", "b.reef"]);
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("no upgrade from format 1"), "{}", stderr(&o));
    assert!(!dir.join("b.reef").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keep_params_keeps_them() {
    let dir = temp_dir("params");
    let mut w = calm();
    let mut p = Params::default_params();
    p.physics.surface_rock = 7.0;
    w.replace_params(p).unwrap();
    save(&w, &dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--keep-params", "--out", "kept.reef"]);
    assert!(o.status.code().is_some_and(|c| c == 0 || c == 2), "{}", stderr(&o));
    assert_eq!(load(&dir.join("kept.reef")).unwrap().params.physics.surface_rock, 7.0);
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "reset.reef"]);
    assert!(o.status.code().is_some_and(|c| c == 0 || c == 2), "{}", stderr(&o));
    let reset = load(&dir.join("reset.reef")).unwrap();
    assert_eq!(reset.params.physics.surface_rock, Params::default_params().physics.surface_rock);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_key_holders_water_changer_and_feeder_are_put_back() {
    let dir = temp_dir("changer");
    let mut w = calm();
    w.equip.changer.every_days = 3.0;
    w.equip.changer.fraction = 0.25;
    w.equip.feeder.times_s = vec![3600];
    let own = w.equip.changer.clone();
    let own_feeder = w.equip.feeder.clone();
    save(&w, &dir.join("a.reef")).unwrap();
    reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    let b = load(&dir.join("b.reef")).unwrap();
    assert_eq!(b.equip.changer, own);
    assert_eq!(b.equip.feeder, own_feeder);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_tank_that_cannot_settle_says_so() {
    let dir = temp_dir("lost");
    let mut w = calm();
    w.reg.strains.clear();
    let volume = w.grid.n_water() as f64 * w.cfg.cell_m3() * w.volume_factor;
    w.pool[Field::Tan as usize] += 1.0 * volume;
    save(&w, &dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    assert_eq!(code(&o), 2, "{}\n{}", stdout(&o), stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("NOT SETTLED"), "{text}");
    assert!(text.contains("note: no strain is alive"), "{text}");
    assert!(text.contains("note: ammonia reached"), "{text}");
    assert!(dir.join("b.reef").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_ammonia_excess_alone_is_named() {
    let dir = temp_dir("ammonia");
    let mut w = calm();
    let volume = w.grid.n_water() as f64 * w.cfg.cell_m3() * w.volume_factor;
    w.pool[Field::Tan as usize] += 1.0 * volume;
    save(&w, &dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    let text = stdout(&o);
    assert_eq!(code(&o), 2, "{text}\n{}", stderr(&o));
    assert!(text.contains("note: ammonia reached"), "{text}");
    assert!(!text.contains("no strain"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_output_carries_no_command_the_key_holder_did_not_give() {
    let dir = temp_dir("events");
    save(&calm(), &dir.join("a.reef")).unwrap();
    reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    let mut b = load(&dir.join("b.reef")).unwrap();
    let commands = b.drain_events().into_iter().filter(|e| matches!(e, reef_core::dynamics::Event::Command { .. }));
    assert_eq!(commands.count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zero_threads_is_refused_before_the_file_is_read() {
    let dir = temp_dir("threads");
    let o = reef(&dir, &["migrate", "missing.reef", "--threads", "0", "--out", "b.reef"]);
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("--threads must be at least 1"), "{}", stderr(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_event_pending_in_the_input_survives() {
    let dir = temp_dir("pending");
    let mut w = calm();
    w.apply(reef_core::Command::Feed { grams: 0.1 }).unwrap();
    save(&w, &dir.join("a.reef")).unwrap();
    reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--out", "b.reef"]);
    let mut b = load(&dir.join("b.reef")).unwrap();
    let texts: Vec<String> = b
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            reef_core::dynamics::Event::Command { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].contains("Feed"), "{texts:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_bad_parameter_set_is_an_error_before_anything_is_written() {
    let dir = temp_dir("bad-params");
    let mut w = calm();
    w.params.organic.lysis_pom = 0.5; // the lysis shares no longer sum to 1
    save(&w, &dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["migrate", "a.reef", "--settle-days", "1", "--keep-params", "--out", "b.reef"]);
    assert_eq!(code(&o), 1, "{}\n{}", stdout(&o), stderr(&o));
    assert!(stderr(&o).contains("organic.lysis_pom"), "{}", stderr(&o));
    assert!(!dir.join("b.reef").exists(), "nothing is written");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn migrating_a_format_2_tank_warns_about_clean_surfaces() {
    let dir = temp_dir("format2");
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
    assert_eq!(std::fs::read(&input).unwrap()[8..12], 2u32.to_le_bytes(), "the saved reference tank is format 2");
    let input = input.to_str().unwrap();
    // no settle days: the verdict is "not settled", but its notes are what this test reads
    let o = reef(&dir, &["migrate", input, "--settle-days", "0", "--out", "b.reef"]);
    assert_eq!(code(&o), 2, "{}\n{}", stdout(&o), stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("file format 2 upgraded to 3"), "{text}");
    assert!(text.to_lowercase().contains("rock surfaces start clean"), "{text}");
    assert!(text.contains("ammonia and nitrite to rise"), "{text}");
    let b = load(&dir.join("b.reef")).unwrap();
    assert!(b.grid.n_slots() > b.grid.n_porous());
    // a current file gets no such note
    save(&calm(), &dir.join("c.reef")).unwrap();
    let o = reef(&dir, &["migrate", "c.reef", "--settle-days", "0", "--out", "d.reef"]);
    assert!(!stdout(&o).to_lowercase().contains("rock surfaces start clean"), "{}", stdout(&o));
    std::fs::remove_dir_all(dir).unwrap();
}
