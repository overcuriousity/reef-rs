//! A tank's life cycle as the key holder drives it over HTTP: a server without a tank, a new
//! aquarium and its run-in, export and import, the archive.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use reef::serve::auth::Key;
use reef::serve::lifecycle::MAX_IMPORT_BYTES;
use reef::serve::runin::Rule;
use reef::serve::{RoundsServer, TestOptions, start_rounds_for_test};
use reef_core::{Params, World, WorldConfig};
use serde_json::{Value, json};

const KEY: &str = "reef-test-key-0123456789abcdef";
const WAIT: Duration = Duration::from_secs(30);

/// The smallest tank of seed 7, made once and cloned.
fn small_world() -> World {
    static MADE: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 }, Params::default_params(), 0).unwrap()
    })
    .clone()
}

/// A run-in rule with days of 6 steps and every day clear: run in after `min_days` days.
fn rule(min_days: u32) -> Rule {
    Rule {
        steps_per_day: 6,
        min_days,
        max_days: min_days.saturating_mul(2).max(4),
        need_clear_days: 1,
        tan_limit: f64::INFINITY,
        no2_limit: f64::INFINITY,
        bloom_fall: f64::INFINITY,
    }
}

async fn server(world: Option<World>, rule: Rule) -> RoundsServer {
    let opts = TestOptions { key: Some(Key::parse(KEY).unwrap()), run_in_rule: rule, ..TestOptions::default() };
    start_rounds_for_test(world, opts).await
}

struct Answer {
    status: u16,
    headers: reqwest::header::HeaderMap,
    bytes: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

/// A request with a client of its own (the server builds its inner parts anew between rounds,
/// which ends kept connections). `key` says whether the access key is sent.
async fn request(addr: SocketAddr, method: &str, path: &str, key: bool, body: Option<Vec<u8>>) -> Answer {
    let client = reqwest::Client::new();
    let url = format!("http://{addr}{path}");
    let mut req = if method == "GET" { client.get(url) } else { client.post(url) };
    if key {
        req = req.header("authorization", format!("Bearer {KEY}"));
    }
    if let Some(body) = body {
        req = req.body(body);
    }
    let r = req.send().await.expect("the server answers");
    let (status, headers) = (r.status().as_u16(), r.headers().clone());
    Answer { status, headers, bytes: r.bytes().await.unwrap().to_vec() }
}

async fn get(addr: SocketAddr, path: &str, key: bool) -> Answer {
    request(addr, "GET", path, key, None).await
}

async fn post(addr: SocketAddr, path: &str, body: Value) -> Answer {
    request(addr, "POST", path, true, Some(body.to_string().into_bytes())).await
}

/// The first state that satisfies `pred`; panics after `WAIT`.
async fn state_where(addr: SocketAddr, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    let until = Instant::now() + WAIT;
    loop {
        let state = get(addr, "/api/state", false).await.json();
        if pred(&state) {
            return state;
        }
        assert!(Instant::now() < until, "the state never became {what}; last: {}", state["mode"]);
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

async fn live(addr: SocketAddr) -> Value {
    state_where(addr, "live", |s| s["mode"] == "Live").await
}

fn seed_of(server: &RoundsServer) -> u64 {
    reef_core::load(&server.data_dir.join("world.reef")).unwrap().cfg.seed
}

async fn archive(addr: SocketAddr) -> Vec<Value> {
    get(addr, "/api/restore", true).await.json()["archive"].as_array().cloned().unwrap_or_default()
}

const NEW_TANK: fn(u64) -> Value = |seed| json!({ "length_cells": 75, "depth_m": 0.3, "seed": seed });

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_without_a_tank_says_so() {
    let s = server(None, rule(2)).await;
    let state = get(s.addr, "/api/state", false).await;
    assert_eq!(state.status, 200);
    assert_eq!((state.json()["mode"].as_str(), state.json()["protocol"].as_u64()), (Some("NoTank"), Some(11)));
    let equipment = get(s.addr, "/api/equipment", false).await;
    assert_eq!((equipment.status, equipment.json()["error"].as_str()), (404, Some("no aquarium")));
    let page = get(s.addr, "/", false).await;
    assert_eq!(page.status, 200);
    assert!(String::from_utf8_lossy(&page.bytes).contains("<canvas"), "the page is served all the same");
    // the life cycle needs the key here too
    assert_eq!(request(s.addr, "POST", "/api/tank/new", false, Some(NEW_TANK(4).to_string().into())).await.status, 401);
    assert_eq!(get(s.addr, "/api/export", true).await.status, 404);
    let list = get(s.addr, "/api/restore", true).await.json();
    assert_eq!((list["copies"].as_array().map(Vec::len), list["archive"].as_array().map(Vec::len)), (Some(0), Some(0)));
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layout_is_a_picture_with_its_litres() {
    let s = server(None, rule(2)).await;
    let path = "/api/layout?length_cells=75&depth_m=0.3&seed=4";
    let picture = get(s.addr, path, true).await;
    assert_eq!(picture.status, 200);
    assert_eq!(picture.headers["content-type"], "image/png");
    let litres: f64 = picture.headers["x-reef-litres"].to_str().unwrap().parse().unwrap();
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 4 };
    assert!((litres - cfg.gross_litres()).abs() < 0.06, "{litres}");
    let decoder = png::Decoder::new(&picture.bytes[..]);
    let info = decoder.read_info().unwrap();
    assert_eq!(info.info().width, 75);
    // another seed is another rockscape
    assert_ne!(get(s.addr, "/api/layout?length_cells=75&depth_m=0.3&seed=5", true).await.bytes, picture.bytes);
    assert_eq!(get(s.addr, path, false).await.status, 401);
    assert_eq!(get(s.addr, "/api/layout?length_cells=10&depth_m=0.3&seed=4", true).await.status, 400);
    assert_eq!(get(s.addr, "/api/layout?length_cells=75", true).await.status, 400);
    // the rock can be chosen, within its range
    let rocky = get(s.addr, "/api/layout?length_cells=75&depth_m=0.3&seed=4&rocks=1&rock_height=0.9", true).await;
    assert_eq!(rocky.status, 200);
    assert_ne!(rocky.bytes, picture.bytes);
    assert_eq!(get(s.addr, "/api/layout?length_cells=75&depth_m=0.3&seed=4&rocks=25", true).await.status, 400);
    assert_eq!(get(s.addr, "/api/layout?length_cells=75&depth_m=0.3&seed=4&rock_height=0.95", true).await.status, 400);
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_tank_starts_its_run_in_and_goes_live() {
    let s = server(None, rule(2)).await;
    let made = post(s.addr, "/api/tank/new", NEW_TANK(4)).await;
    assert_eq!(made.status, 200, "{}", made.json());
    assert!(made.json()["archived"].is_null(), "there was no tank to archive");
    let state = live(s.addr).await;
    assert_eq!(state["step"], 12, "two run-in days of six steps");
    assert_eq!(seed_of(&s), 4);
    // a size the tank cannot have changes nothing
    let wrong = post(s.addr, "/api/tank/new", json!({ "length_cells": 10, "depth_m": 0.3, "seed": 4 })).await;
    assert_eq!(wrong.status, 400);
    assert!(archive(s.addr).await.is_empty());
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_aquarium_during_a_fast_forward_is_refused() {
    let s = server(Some(small_world()), rule(1)).await;
    let started = post(s.addr, "/api/fast-forward", json!({ "days": 9 })).await;
    assert_eq!(started.status, 202, "{}", started.json());
    let made = post(s.addr, "/api/tank/new", NEW_TANK(4)).await;
    assert_eq!(made.status, 409, "{}", made.json());
    assert_eq!(made.json()["error"], "fast forward in progress");
    assert!(archive(s.addr).await.is_empty(), "the tank under fast forward was not archived");
    assert_eq!(seed_of(&s), 7, "it is still the server's tank");
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_operation_is_refused_while_one_runs() {
    let s = server(Some(small_world()), rule(2)).await;
    live(s.addr).await;
    let (a, b) = tokio::join!(post(s.addr, "/api/tank/new", NEW_TANK(4)), post(s.addr, "/api/tank/new", NEW_TANK(5)));
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [200, 409], "{} / {}", a.json(), b.json());
    live(s.addr).await;
    assert_eq!(archive(s.addr).await.len(), 1, "the old tank was archived once");
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_export_imports_again() {
    let s = server(Some(small_world()), rule(2)).await;
    live(s.addr).await;
    assert_eq!(get(s.addr, "/api/export", false).await.status, 401);
    let file = get(s.addr, "/api/export", true).await;
    assert_eq!(file.status, 200);
    let name = file.headers["content-disposition"].to_str().unwrap().to_string();
    assert!(name.starts_with("attachment; filename=\"reef-") && name.ends_with("-day0.reef\""), "{name}");
    let back = request(s.addr, "POST", "/api/import", true, Some(file.bytes.clone())).await;
    assert_eq!(back.status, 200, "{}", back.json());
    assert!(back.json()["archived"].is_string() && back.json()["carried_over_from"].is_null(), "{}", back.json());
    live(s.addr).await;
    let entries = archive(s.addr).await;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["why"], "Import");
    assert_eq!(seed_of(&s), 7);
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_import_that_is_no_tank_changes_nothing() {
    let s = server(Some(small_world()), rule(2)).await;
    live(s.addr).await;
    let refused = request(s.addr, "POST", "/api/import", true, Some(b"not a tank".to_vec())).await;
    assert_eq!(refused.status, 400);
    assert!(refused.json()["error"].as_str().unwrap().contains("not a tank file"), "{}", refused.json());
    // half a tank file is no tank either
    let file = get(s.addr, "/api/export", true).await.bytes;
    let half = request(s.addr, "POST", "/api/import", true, Some(file[..file.len() / 2].to_vec())).await;
    assert_eq!(half.status, 400);
    assert!(archive(s.addr).await.is_empty(), "nothing was archived");
    assert_eq!(live(s.addr).await["mode"], "Live", "the tank still runs");
    assert_eq!(seed_of(&s), 7);
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_import_over_64_mb_is_refused() {
    let s = server(Some(small_world()), rule(2)).await;
    live(s.addr).await;
    let refused = request(s.addr, "POST", "/api/import", true, Some(vec![0; MAX_IMPORT_BYTES + 1])).await;
    assert!(refused.status == 413 || refused.status == 400, "{}", refused.status);
    assert!(archive(s.addr).await.is_empty());
    assert_eq!(seed_of(&s), 7);
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_abandoned_run_in_leaves_no_tank_and_can_be_restored_into_its_run_in() {
    // a run-in that cannot end before a day far off
    let s = server(None, rule(1_000_000)).await;
    assert_eq!(post(s.addr, "/api/run-in/abandon", json!({})).await.status, 409, "nothing to abandon yet");
    assert_eq!(post(s.addr, "/api/tank/new", NEW_TANK(4)).await.status, 200);
    // until it has a whole day behind it: a stopped run-in keeps whole days only
    let in_run_in = |st: &Value| st["mode"]["RunIn"]["failed"] == false && st["step"].as_u64() >= Some(12);
    let running = state_where(s.addr, "a run-in past its first day", in_run_in).await;
    assert!(running["mode"]["RunIn"]["day"].as_u64().unwrap() >= 2);
    // no file leaves during a run-in, no command is taken, and it cannot go live by request
    assert_eq!(get(s.addr, "/api/export", true).await.status, 409);
    assert_eq!(post(s.addr, "/api/command", json!({ "Feed": { "grams": 0.1 } })).await.status, 409);
    assert_eq!(post(s.addr, "/api/run-in/go-live", json!({})).await.status, 409);
    let file = get(s.addr, "/api/layout?length_cells=75&depth_m=0.3&seed=4", true).await;
    assert_eq!(file.status, 200, "the life cycle's questions are answered meanwhile");

    let gone = post(s.addr, "/api/run-in/abandon", json!({})).await;
    assert_eq!(gone.status, 200, "{}", gone.json());
    state_where(s.addr, "no tank", |st| st["mode"] == "NoTank").await;
    let entries = archive(s.addr).await;
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (entries[0]["why"].as_str(), entries[0]["run_in_unfinished"].as_bool()),
        (Some("AbandonedRunIn"), Some(true))
    );

    let id = entries[0]["id"].as_str().unwrap();
    assert_eq!(post(s.addr, "/api/restore", json!({ "archive": "none" })).await.status, 404);
    assert_eq!(post(s.addr, "/api/restore", json!({})).await.status, 400);
    let back = post(s.addr, "/api/restore", json!({ "archive": id })).await;
    assert_eq!(back.status, 200, "{}", back.json());
    let again = state_where(s.addr, "a run-in again", |st| st["mode"]["RunIn"].is_object()).await;
    assert!(again["step"].as_u64().unwrap() >= 6, "it goes on from where it was, not from step 0");
    assert!(archive(s.addr).await.is_empty(), "the entry left the archive");
    s.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restoring_an_archive_entry_brings_that_tank_back() {
    let s = server(Some(small_world()), rule(2)).await;
    live(s.addr).await;
    assert_eq!(post(s.addr, "/api/tank/new", NEW_TANK(4)).await.status, 200);
    state_where(s.addr, "the new tank, live", |st| st["mode"] == "Live" && st["step"] == 12).await;
    assert_eq!(seed_of(&s), 4);
    let entries = archive(s.addr).await;
    assert_eq!(entries[0]["why"], "NewAquarium");
    let back = post(s.addr, "/api/restore", json!({ "archive": entries[0]["id"] })).await;
    assert_eq!(back.status, 200, "{}", back.json());
    state_where(s.addr, "the old tank, live", |st| st["mode"] == "Live" && st["step"] == 0).await;
    assert_eq!(seed_of(&s), 7);
    let entries = archive(s.addr).await;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["why"], "Restore");
    s.shutdown().await.unwrap();
}
