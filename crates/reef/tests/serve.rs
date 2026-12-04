//! The server as viewers and the key holder see it: the page, the state, the stream and the
//! controls.

use std::path::Path;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reef::serve::auth::{self, Key};
use reef::serve::store::Store;
use reef::serve::{TestOptions, TestServer, start_for_test};
use reef_core::config::STEPS_PER_DAY;
use reef_core::{Params, World, WorldConfig};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const WAIT: Duration = Duration::from_secs(20);

fn small_world() -> World {
    World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 7 }, Params::default_params(), 0).unwrap()
}

async fn start(opts: TestOptions) -> TestServer {
    start_for_test(small_world(), opts).await
}

async fn connect(server: &TestServer) -> Ws {
    let (ws, _) =
        tokio_tungstenite::connect_async(format!("ws://{}/stream", server.addr)).await.expect("the upgrade succeeds");
    ws
}

async fn next_msg(ws: &mut Ws) -> Message {
    match timeout(WAIT, ws.next()).await {
        Ok(Some(Ok(m))) => m,
        Ok(other) => panic!("the stream ended: {other:?}"),
        Err(_) => panic!("no message within {WAIT:?}"),
    }
}

/// The next text message, as JSON; binary messages before it are skipped.
async fn next_text(ws: &mut Ws) -> Value {
    loop {
        if let Message::Text(t) = next_msg(ws).await {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

/// Reads hello and the full state that follows it; returns the step of that state.
async fn joined(ws: &mut Ws) -> u64 {
    let hello = next_text(ws).await;
    assert_eq!(hello["t"], "hello");
    let frame = next_text(ws).await;
    assert_eq!(frame["t"], "frame");
    for _ in 0..2 {
        assert!(matches!(next_msg(ws).await, Message::Binary(_)));
    }
    frame["step"].as_u64().unwrap()
}

/// One step of tank time, and the frame it brings, which must be the step after `step`.
async fn tick(server: &TestServer, ws: &mut Ws, step: u64) {
    server.clock.advance(10);
    let frame = next_text(ws).await;
    assert_eq!(frame["t"], "frame");
    assert_eq!(frame["step"].as_u64().unwrap(), step + 1, "frames come in order, none missing");
}

fn tank_step(server: &TestServer) -> u64 {
    server.sim.frames().borrow().step
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_is_served() {
    let server = start(TestOptions::default()).await;
    let r = reqwest::get(format!("http://{}/", server.addr)).await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"].to_str().unwrap().starts_with("text/html"));
    assert_eq!(r.headers()["cache-control"], "no-cache");
    assert!(r.text().await.unwrap().contains("stream"));
    let r = reqwest::get(format!("http://{}/no-such-file.js", server.addr)).await.unwrap();
    assert_eq!(r.status(), 404);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_gets_hello_then_full_state() {
    let server = start(TestOptions { max_viewers: 7, ..TestOptions::default() }).await;
    let mut ws = connect(&server).await;
    let hello = next_text(&mut ws).await;
    assert_eq!(hello["t"], "hello");
    assert_eq!(hello["protocol"], 1);
    assert_eq!(hello["max_viewers"], 7);
    let frame = next_text(&mut ws).await;
    assert_eq!(frame["t"], "frame");
    assert_eq!(frame["step"], 0);
    // the frame says which pictures follow, and both do
    assert_eq!(frame["films"], true);
    assert_eq!(frame["light"], true);
    let mut tags = Vec::new();
    for _ in 0..2 {
        match next_msg(&mut ws).await {
            Message::Binary(b) => tags.push(b[0]),
            other => panic!("expected a picture, got {other:?}"),
        }
    }
    tags.sort();
    assert_eq!(tags, [1, 2]);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_joining_later_still_gets_films_and_light() {
    let server = start(TestOptions::default()).await;
    let mut first = connect(&server).await;
    let mut step = joined(&mut first).await;
    // frames that carry neither picture: films come every sixty steps, and at midnight the
    // light does not change
    for _ in 0..3 {
        server.clock.advance(10);
        let frame = next_text(&mut first).await;
        assert_eq!(frame["step"].as_u64().unwrap(), step + 1);
        assert_eq!((frame["films"].as_bool(), frame["light"].as_bool()), (Some(false), Some(false)));
        step += 1;
    }
    let mut late = connect(&server).await;
    let hello = next_text(&mut late).await;
    assert_eq!(hello["t"], "hello");
    let frame = next_text(&mut late).await;
    assert_eq!(frame["step"].as_u64().unwrap(), step);
    assert_eq!((frame["films"].as_bool(), frame["light"].as_bool()), (Some(true), Some(true)));
    let mut tags = Vec::new();
    for _ in 0..2 {
        match next_msg(&mut late).await {
            Message::Binary(b) => tags.push(b[0]),
            other => panic!("expected a picture, got {other:?}"),
        }
    }
    tags.sort();
    assert_eq!(tags, [1, 2]);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn frames_follow_the_tank() {
    let server = start(TestOptions::default()).await;
    let mut ws = connect(&server).await;
    let mut step = joined(&mut ws).await;
    // 30 s, as three steps of 10 s: the tank thins frames out when it catches up
    for _ in 0..3 {
        tick(&server, &mut ws, step).await;
        step += 1;
    }
    assert_eq!(step, 3);
    assert_eq!(tank_step(&server), 3);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn viewers_above_the_cap_are_refused() {
    let server = start(TestOptions { max_viewers: 2, ..TestOptions::default() }).await;
    let url = format!("ws://{}/stream", server.addr);
    // two at once, then a third: the count is taken on the upgrade
    let (a, b) = tokio::join!(tokio_tungstenite::connect_async(&url), tokio_tungstenite::connect_async(&url));
    let (_a, _b) = (a.unwrap(), b.unwrap());
    match tokio_tungstenite::connect_async(&url).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => {
            assert_eq!(r.status(), 503);
            assert_eq!(r.headers()["retry-after"], "30");
        }
        other => panic!("expected 503, got {other:?}"),
    }
    assert_eq!(server.viewers(), 2);
    // a seat that is given up can be taken again
    drop(_a);
    let mut again = None;
    for _ in 0..100 {
        if let Ok(ok) = tokio_tungstenite::connect_async(&url).await {
            again = Some(ok);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(again.is_some(), "the seat was not given back");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_that_never_reads_is_dropped_and_harms_nobody() {
    // Small socket buffers on both ends, so that hello alone fills them, and a shorter time to
    // wait for a send: the viewer that never reads stalls at once instead of after megabytes,
    // and is closed after two seconds instead of ten. Two seconds leave the reading viewer,
    // which shares the small send buffer, a wide margin on a busy machine.
    let server =
        start(TestOptions { send_timeout: Duration::from_secs(2), send_buffer: Some(4096), ..TestOptions::default() })
            .await;
    let mut stalled = connect_stalled(&server).await;

    let mut ws = connect(&server).await;
    let start_step = joined(&mut ws).await;
    let mut step = start_step;
    for _ in 0..30 {
        tick(&server, &mut ws, step).await;
        step += 1;
    }
    assert_eq!(step, start_step + 30);
    assert_eq!(tank_step(&server), start_step + 30);

    // the stalled viewer's task has ended, and the reading one is still there
    let deadline = Instant::now() + WAIT;
    while server.viewers() != 1 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(server.viewers(), 1);
    // and its connection is closed: what was buffered drains, then the stream ends
    let closed = timeout(WAIT, async {
        while let Some(m) = stalled.next().await {
            if m.is_err() {
                break;
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "the stalled viewer's connection is still open");
    server.shutdown().await;
}

/// A viewer whose socket takes nothing, with buffers so small that hello alone fills them.
async fn connect_stalled(server: &TestServer) -> WebSocketStream<TcpStream> {
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(4096).unwrap();
    let tcp = socket.connect(server.addr).await.unwrap();
    let (ws, _) = tokio_tungstenite::client_async(format!("ws://{}/stream", server.addr), tcp)
        .await
        .expect("the upgrade succeeds");
    ws
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_send_that_does_not_finish_in_time_closes_the_viewer() {
    // The clock does not move, so no frame is published and the channel cannot lag: only the
    // send timeout can close this viewer, stuck in sending hello.
    let wait = Duration::from_secs(1);
    let server = start(TestOptions {
        send_timeout: wait,
        broadcast_capacity: 1000,
        send_buffer: Some(4096),
        ..TestOptions::default()
    })
    .await;
    let began = Instant::now();
    let _stalled = connect_stalled(&server).await;
    let deadline = Instant::now() + WAIT;
    while server.viewers() != 0 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(server.viewers(), 0, "the viewer was not closed");
    // not at once, as on an error: after the time given to a send
    assert!(began.elapsed() >= wait / 2, "closed after {:?}", began.elapsed());
    assert_eq!(tank_step(&server), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dropped_server_removes_its_data_directory() {
    let server = start(TestOptions::default()).await;
    let dir = server.data_dir.clone();
    assert!(dir.exists());
    // as when a test panics before `shutdown`
    drop(server);
    assert!(!dir.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn state_is_available_without_a_socket() {
    let server = start(TestOptions::default()).await;
    let r = reqwest::get(format!("http://{}/api/state", server.addr)).await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"].to_str().unwrap().starts_with("application/json"));
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["t"], "frame");
    assert_eq!(v["step"], 0);
    assert!(v["readings"]["ph"].is_number());
    // no pictures come with it
    assert_eq!((v["films"].as_bool(), v["light"].as_bool()), (Some(false), Some(false)));
    server.shutdown().await;
}

// ---- the access key and the controls ----

const KEY: &str = "reef-test-key-0123456789abcdef";

fn keyed() -> TestOptions {
    TestOptions { key: Some(Key::parse(KEY).unwrap()), ..TestOptions::default() }
}

/// A control request; `key` is sent as a bearer token when given. Returns the status and the
/// body as JSON (`Null` when it is not JSON).
async fn control(
    server: &TestServer,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: Option<String>,
) -> (u16, Value) {
    let client = reqwest::Client::new();
    let url = format!("http://{}{path}", server.addr);
    let mut req = match method {
        "GET" => client.get(url),
        _ => client.post(url),
    };
    if let Some(key) = key {
        req = req.header("authorization", format!("Bearer {key}"));
    }
    if let Some(body) = body {
        req = req.header("content-type", "application/json").body(body);
    }
    let r = req.send().await.expect("the server answers");
    let status = r.status().as_u16();
    let text = r.text().await.unwrap();
    assert!(!text.contains(KEY), "the key is in a response: {text}");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn post(server: &TestServer, path: &str, key: Option<&str>, body: Value) -> (u16, Value) {
    control(server, "POST", path, key, Some(body.to_string())).await
}

/// The rows of the measurement log, all days.
fn log_rows(dir: &Path) -> Vec<Value> {
    let mut names: Vec<_> = std::fs::read_dir(dir.join("log")).unwrap().flatten().map(|e| e.path()).collect();
    names.sort();
    names
        .iter()
        .flat_map(|p| std::fs::read_to_string(p).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>())
        .filter_map(|l| serde_json::from_str(&l).ok())
        .collect()
}

/// Waits until `pred` holds for some row of the log.
async fn wait_for_log(server: &TestServer, pred: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(row) = log_rows(&server.data_dir).into_iter().find(|r| pred(r)) {
            return row;
        }
        assert!(Instant::now() < deadline, "no such row in the log within {WAIT:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn state(server: &TestServer) -> Value {
    reqwest::get(format!("http://{}/api/state", server.addr)).await.unwrap().json().await.unwrap()
}

/// Waits until the tank is at `step`.
async fn wait_for_step(server: &TestServer, step: u64) {
    let deadline = Instant::now() + WAIT;
    while tank_step(server) != step {
        assert!(Instant::now() < deadline, "the tank stayed at step {}", tank_step(server));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn controls_need_the_key() {
    let server = start(keyed()).await;
    let twin = start(keyed()).await;
    let feed = json!({ "Feed": { "grams": 0.1 } });
    let wrong = "reef-test-key-0123456789abcdeX";
    let refused = [
        post(&server, "/api/command", None, feed.clone()).await,
        post(&server, "/api/command", Some(wrong), feed).await,
        post(&server, "/api/fast-forward", None, json!({ "days": 1 })).await,
        post(&server, "/api/rollback", Some(""), json!({ "day": 0 })).await,
        control(&server, "GET", "/api/copies", Some(wrong), None).await,
    ];
    for (status, body) in refused {
        assert_eq!(status, 401, "{body}");
        assert_eq!(body["error"], "the right access key is needed", "{body}");
    }
    // a scheme other than Bearer is no key either; the controls are closed by now
    let r = reqwest::Client::new()
        .get(format!("http://{}/api/copies", server.addr))
        .header("authorization", format!("Basic {KEY}"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 429);
    // nothing reached the tank: it is byte for byte the untouched twin
    let (a, b) = (server.shutdown_and_load().await, twin.shutdown_and_load().await);
    assert_eq!(a.step, 0);
    assert!(a.to_bytes() == b.to_bytes(), "the tank changed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_key_file_controls_are_off_but_viewing_works() {
    let server = start(TestOptions::default()).await;
    let answers = [
        post(&server, "/api/command", Some(KEY), json!({ "Feed": { "grams": 0.1 } })).await,
        post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 1 })).await,
        post(&server, "/api/rollback", Some(KEY), json!({ "day": 0 })).await,
        control(&server, "GET", "/api/copies", Some(KEY), None).await,
        control(&server, "GET", "/api/copies", None, None).await,
    ];
    for (status, body) in answers {
        assert_eq!(status, 401, "{body}");
        assert_eq!(body["error"], "controls are disabled: no access key is set");
    }
    assert_eq!(state(&server).await["t"], "frame");
    let mut ws = connect(&server).await;
    assert_eq!(joined(&mut ws).await, 0);
    server.shutdown().await;
}

#[test]
fn a_short_key_is_refused_at_start() {
    let dir = std::env::temp_dir().join(format!("reef-serve-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // no key file: controls are off, and that is no error
    assert!(auth::load(None).unwrap().is_none());
    let short = "a-short-key-0123456789x";
    std::fs::write(dir.join("short"), format!("{short}\n")).unwrap();
    let e = auth::load(Some(&dir.join("short"))).unwrap_err();
    assert!(e.contains("at least 24 characters"), "{e}");
    assert!(!e.contains(short), "the key is in the error: {e}");
    // a key file that is named but missing is an error too, not controls off
    let e = auth::load(Some(&dir.join("missing"))).unwrap_err();
    assert!(e.contains("cannot read the key file"), "{e}");
    std::fs::write(dir.join("good"), format!("  {KEY}\n")).unwrap();
    assert!(auth::load(Some(&dir.join("good"))).unwrap().unwrap().matches(KEY));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn feeding_through_the_api_is_logged() {
    // saved, and the log written out, every second
    let server = start(TestOptions { save_every_s: 1, ..keyed() }).await;
    let (status, body) = post(&server, "/api/command", Some(KEY), json!({ "Feed": { "grams": 0.1 } })).await;
    assert_eq!(status, 200, "{body}");
    let step = body["step"].as_u64().expect("the step of the command");
    assert_eq!(step, 0);
    // the event is logged with the next step
    server.clock.advance(10);
    let row = wait_for_log(&server, |r| {
        r["kind"] == "event" && r["event"]["Command"]["text"].as_str().is_some_and(|t| t.starts_with("Feed"))
    })
    .await;
    assert_eq!(row["step"], step);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_absurd_command_is_422_and_changes_nothing() {
    let server = start(keyed()).await;
    let twin = start(keyed()).await;
    let (status, body) = post(&server, "/api/command", Some(KEY), json!({ "Feed": { "grams": 1e9 } })).await;
    assert_eq!(status, 422, "{body}");
    assert!(body["error"].as_str().unwrap().contains("must be between"), "{body}");
    // not a command at all
    let (status, body) = post(&server, "/api/command", Some(KEY), json!({ "Flood": {} })).await;
    assert_eq!(status, 400, "{body}");
    let (status, _) = control(&server, "POST", "/api/command", Some(KEY), Some("{".into())).await;
    assert_eq!(status, 400);
    let (a, b) = (server.shutdown_and_load().await, twin.shutdown_and_load().await);
    assert!(a.to_bytes() == b.to_bytes(), "the tank changed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrong_keys_are_throttled() {
    let server = start(keyed()).await;
    for i in 0..auth::MAX_WRONG {
        let (status, _) = control(&server, "GET", "/api/copies", Some(&format!("wrong-key-{i}")), None).await;
        assert_eq!(status, 401);
    }
    // closed to wrong keys
    let (status, body) = control(&server, "GET", "/api/copies", Some("wrong-key-6"), None).await;
    assert_eq!(status, 429, "{body}");
    let (status, _) = post(&server, "/api/command", None, json!({ "Feed": { "grams": 0.1 } })).await;
    assert_eq!(status, 429);
    // but not to the right key
    let (status, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = post(&server, "/api/command", Some(KEY), json!({ "Feed": { "grams": 0.1 } })).await;
    assert_eq!(status, 200, "{body}");
    // viewing is not throttled
    assert_eq!(state(&server).await["t"], "frame");
    server.clock.advance(61);
    let (status, body) = control(&server, "GET", "/api/copies", Some("wrong-key-7"), None).await;
    assert_eq!(status, 401, "{body}");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_key_holder_cannot_be_locked_out() {
    let server = start(keyed()).await;
    for _ in 0..20 {
        let (status, _) = control(&server, "GET", "/api/copies", None, None).await;
        assert!(status == 401 || status == 429, "{status}");
    }
    let (status, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(status, 200, "{body}");
    // spaces around the key still present it
    let r = reqwest::Client::new()
        .get(format!("http://{}/api/copies", server.addr))
        .header("authorization", format!("Bearer   {KEY}  "))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fast_forward_through_the_api() {
    let server = start(keyed()).await;
    for days in [0u64, 3651, 1 << 40] {
        let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": days })).await;
        assert_eq!(status, 422, "{days}: {body}");
        assert_eq!(body["error"], "days must be between 1 and 3650");
    }
    let start_step = tank_step(&server);
    let asked = Instant::now();
    let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 1 })).await;
    assert_eq!(status, 202, "{body}");
    assert_eq!(body, json!({ "days": 1 }));
    // answered at once, long before a day of steps is done
    assert!(asked.elapsed() < Duration::from_secs(2), "answered after {:?}", asked.elapsed());
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut seen_fast_forward = false;
    let end = loop {
        let s = state(&server).await;
        if s["mode"].get("FastForward").is_some() {
            seen_fast_forward = true;
        } else if s["mode"] == "Live" && s["step"].as_u64().unwrap() > start_step {
            break s;
        }
        assert!(Instant::now() < deadline, "the fast forward did not end");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert!(seen_fast_forward, "the state never showed the fast forward");
    assert_eq!(end["step"].as_u64().unwrap(), start_step + STEPS_PER_DAY);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_fast_forward_is_409() {
    let server = start(keyed()).await;
    let (status, _) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 30 })).await;
    assert_eq!(status, 202);
    let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 1 })).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"], "fast forward in progress");
    // and the other controls wait for it too
    let (status, _) = post(&server, "/api/command", Some(KEY), json!({ "Feed": { "grams": 0.1 } })).await;
    assert_eq!(status, 409);
    let (status, _) = post(&server, "/api/rollback", Some(KEY), json!({ "day": 0 })).await;
    assert_eq!(status, 409);
    // the copies are listed meanwhile
    let (status, _) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(status, 200);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rollback_through_the_api() {
    let server = start(keyed()).await;
    let (status, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!((status, body), (200, json!([])));
    // a copy of day 0, as the server makes at midnight
    Store::open(&server.data_dir, 10).unwrap().save_copy(&small_world()).unwrap();
    let (status, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(status, 200);
    let copies = body.as_array().unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0]["day"], 0);
    assert!(copies[0]["bytes"].as_u64().unwrap() > 0);

    server.clock.advance(30);
    wait_for_step(&server, 3).await;
    let (status, body) = post(&server, "/api/rollback", Some(KEY), json!({ "day": 0 })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!({ "step": 0 }));
    wait_for_log(&server, |r| {
        r["kind"] == "note"
            && r["text"].as_str().is_some_and(|t| t.starts_with("Rollback { day: 0 }: from step 3 to step 0"))
    })
    .await;
    // a day without a copy
    let (status, body) = post(&server, "/api/rollback", Some(KEY), json!({ "day": 5 })).await;
    assert_eq!(status, 422, "{body}");
    assert!(body["error"].as_str().unwrap().contains("day-000005"), "{body}");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn oversized_bodies_are_413() {
    let server = start(keyed()).await;
    // the most a body may be: 16 KiB, here a command padded with spaces
    let command = json!({ "Feed": { "grams": 0.1 } }).to_string();
    let fits = format!("{command}{}", " ".repeat(16 * 1024 - command.len()));
    let (status, body) = control(&server, "POST", "/api/command", Some(KEY), Some(fits.clone())).await;
    assert_eq!(status, 200, "{body}");
    let over = format!("{fits} ");
    let (status, _) = control(&server, "POST", "/api/command", Some(KEY), Some(over.clone())).await;
    assert_eq!(status, 413);
    // the limit comes before the key: a stranger cannot make the server read a large body
    let (status, _) = control(&server, "POST", "/api/command", None, Some(over.clone())).await;
    assert_eq!(status, 413);
    // a body of no stated length is cut off at the limit too
    let mut tcp = TcpStream::connect(server.addr).await.unwrap();
    let head = format!(
        "POST /api/command HTTP/1.1\r\nhost: {}\r\nauthorization: Bearer {KEY}\r\ncontent-type: application/json\r\n\
         transfer-encoding: chunked\r\nconnection: close\r\n\r\n{:x}\r\n",
        server.addr,
        over.len()
    );
    tcp.write_all(head.as_bytes()).await.unwrap();
    tcp.write_all(over.as_bytes()).await.unwrap();
    let _ = tcp.write_all(b"\r\n0\r\n\r\n").await;
    let mut answer = Vec::new();
    let _ = timeout(WAIT, tcp.read_to_end(&mut answer)).await.expect("the server answers");
    let answer = String::from_utf8_lossy(&answer);
    assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
    server.shutdown().await;
}

// ---- the public inspector routes ----

async fn get(server: &TestServer, path: &str) -> (u16, Value) {
    control(server, "GET", path, None, None).await
}

/// Options that leave room for as many questions as a test asks.
fn many_questions() -> TestOptions {
    TestOptions { questions_per_s: 10_000, ..TestOptions::default() }
}

/// A sand or rock cell and a water cell of the small world.
fn a_porous_and_a_water_cell() -> ((usize, usize), (usize, usize)) {
    let w = small_world();
    let porous = w.grid.slot_xy(0);
    let water = (0..w.grid.w)
        .flat_map(|x| (0..w.grid.h).map(move |y| (x, y)))
        .find(|&(x, y)| w.grid.slot(x, y).is_none())
        .expect("the tank has water");
    (porous, water)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cells_are_answered_publicly() {
    let server = start(TestOptions::default()).await;
    let ((px, py), (wx, wy)) = a_porous_and_a_water_cell();
    let (status, body) = get(&server, &format!("/api/cell?x={px}&y={py}")).await;
    assert_eq!(status, 200, "{body}");
    assert!(matches!(body["kind"].as_str(), Some("rock" | "sand")), "{body}");
    assert!(body["pore"].is_object() && body["strains"].is_array());
    let (status, body) = get(&server, &format!("/api/cell?x={wx}&y={wy}")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["kind"], "water");
    assert!(body["light"].is_array());
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cell_outside_the_tank_is_404() {
    let server = start(TestOptions::default()).await;
    let (status, _) = get(&server, "/api/cell?x=100000&y=0").await;
    assert_eq!(status, 404);
    let (status, _) = get(&server, "/api/cell?x=0&y=100000").await;
    assert_eq!(status, 404);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn malformed_questions_are_400() {
    let server = start(many_questions()).await;
    for path in [
        "/api/cell",
        "/api/cell?x=1",
        "/api/cell?x=a&y=1",
        "/api/cell?x=-1&y=1",
        "/api/strain/abc",
        "/api/strain/-3",
        "/api/history?field=ph",
        "/api/history?field=ph&from_day=x&to_day=1",
        "/api/history?field=ph&from_day=-1&to_day=1",
    ] {
        let (status, body) = get(&server, path).await;
        assert_eq!(status, 400, "{path}: {body}");
    }
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_strain_is_answered_and_an_unknown_one_is_404() {
    let server = start(TestOptions::default()).await;
    let id = small_world().reg.strains[0].id;
    let (status, body) = get(&server, &format!("/api/strain/{id}")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["id"], id);
    assert!(body["descent"].is_array() && body["weights"].is_object());
    let (status, _) = get(&server, "/api/strain/4000000000").await;
    assert_eq!(status, 404);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_extinct_strain_is_404() {
    // a strain that lived, and is removed from the registry as the tank does when it dies out
    let mut world = small_world();
    let gone = world.reg.strains.remove(0).id;
    let living = world.reg.strains[0].id;
    let server = start_for_test(world, TestOptions::default()).await;
    assert_eq!(get(&server, &format!("/api/strain/{living}")).await.0, 200);
    let (status, body) = get(&server, &format!("/api/strain/{gone}")).await;
    assert_eq!(status, 404, "{body}");
    // and one that never was
    assert_eq!(get(&server, "/api/strain/999999").await.0, 404);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_is_answered_from_the_log() {
    let server = start(TestOptions::default()).await;
    server.clock.advance(10 * 20);
    wait_for_step(&server, 20).await;
    let (status, body) = get(&server, "/api/history?field=ph&from_day=0&to_day=0").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["field"], "ph");
    assert!(body["points"].is_array());
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_of_an_unknown_field_is_400() {
    let server = start(TestOptions::default()).await;
    let (status, _) = get(&server, "/api/history?field=nonsense&from_day=0&to_day=1").await;
    assert_eq!(status, 400);
    let (status, _) = get(&server, "/api/history?field=ph&from_day=3&to_day=1").await;
    assert_eq!(status, 400);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_over_sixty_days_is_400() {
    let server = start(TestOptions::default()).await;
    let (status, _) = get(&server, "/api/history?field=ph&from_day=0&to_day=60").await;
    assert_eq!(status, 400);
    let (status, _) = get(&server, "/api/history?field=ph&from_day=0&to_day=59").await;
    assert_eq!(status, 200);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn questions_are_limited_per_client() {
    let server = start(TestOptions::default()).await;
    for _ in 0..4 {
        let (status, _) = get(&server, "/api/cell?x=0&y=0").await;
        assert_eq!(status, 200);
    }
    // across the routes, the fifth within a second
    let r = reqwest::get(format!("http://{}/api/strain/1", server.addr)).await.unwrap();
    assert_eq!(r.status(), 429);
    assert!(r.headers().contains_key("retry-after"));
    // the page and the state are not questions
    assert_eq!(reqwest::get(format!("http://{}/api/state", server.addr)).await.unwrap().status(), 200);
    server.question_clock.advance(Duration::from_millis(999));
    assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 429);
    server.question_clock.advance(Duration::from_millis(1));
    for _ in 0..4 {
        assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 200);
    }
    assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 429);
    server.shutdown().await;
}

/// The status of a question from a client that names itself `forwarded` to a proxy.
async fn forwarded(server: &TestServer, forwarded: &str) -> u16 {
    reqwest::Client::new()
        .get(format!("http://{}/api/cell?x=0&y=0", server.addr))
        .header("x-forwarded-for", forwarded)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn behind_a_proxy_each_forwarded_client_has_its_own_budget() {
    let server = start(TestOptions { behind_proxy: true, ..TestOptions::default() }).await;
    for who in ["198.51.100.1", "198.51.100.2"] {
        for _ in 0..4 {
            assert_eq!(forwarded(&server, who).await, 200, "{who}");
        }
        assert_eq!(forwarded(&server, who).await, 429, "{who}");
    }
    // no header: the peer, which has not asked yet
    assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 200);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_forged_forwarded_address_does_not_buy_a_new_budget() {
    let server = start(TestOptions { behind_proxy: true, ..TestOptions::default() }).await;
    // the client sends a different forged address each time; the proxy appends the real one
    for i in 0..4 {
        assert_eq!(forwarded(&server, &format!("1.2.3.{i}, 203.0.113.9")).await, 200);
    }
    assert_eq!(forwarded(&server, "1.2.3.99, 203.0.113.9").await, 429);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_option_the_header_is_ignored() {
    let server = start(TestOptions::default()).await;
    for i in 0..4 {
        assert_eq!(forwarded(&server, &format!("198.51.100.{i}")).await, 200);
    }
    assert_eq!(forwarded(&server, "198.51.100.200").await, 429);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn questions_pass_neither_key_nor_throttle() {
    let server = start(keyed()).await;
    for i in 0..auth::MAX_WRONG + 1 {
        let (status, _) = control(&server, "GET", "/api/copies", Some(&format!("wrong-key-{i}")), None).await;
        assert!(status == 401 || status == 429);
    }
    // the throttle on wrong keys is closed, and questions are still answered without a key
    let (status, _) = get(&server, "/api/cell?x=0&y=0").await;
    assert_eq!(status, 200);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inspecting_does_not_change_the_tank() {
    let (server, twin) = (start(many_questions()).await, start(TestOptions::default()).await);
    let ((px, py), (wx, wy)) = a_porous_and_a_water_cell();
    let id = small_world().reg.strains[0].id;
    for i in 0..20 {
        let path = match i % 4 {
            0 => format!("/api/cell?x={px}&y={py}"),
            1 => format!("/api/cell?x={wx}&y={wy}"),
            2 => format!("/api/strain/{id}"),
            _ => "/api/history?field=ph&from_day=0&to_day=2".to_string(),
        };
        let (status, body) = get(&server, &path).await;
        assert_eq!(status, 200, "{path}: {body}");
    }
    // the same before and after ten steps of tank time, so the questions left nothing behind
    let (before, twin_before) = (tank_step(&server), tank_step(&twin));
    assert_eq!(before, twin_before);
    server.clock.advance(100);
    twin.clock.advance(100);
    wait_for_step(&server, before + 10).await;
    wait_for_step(&twin, before + 10).await;
    let (a, b) = (server.shutdown_and_load().await, twin.shutdown_and_load().await);
    assert_eq!(a.step, before + 10);
    assert!(a.to_bytes() == b.to_bytes(), "the tank changed");
}
