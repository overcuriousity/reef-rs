//! The server as viewers and the key holder see it: the page, the state, the stream and the
//! controls.

use std::path::Path;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reef::serve::auth::{self, Key};
use reef::serve::http;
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

/// The smallest tank. Making a tank takes a second or two, so it is made once and cloned.
fn small_world() -> World {
    static MADE: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 }, Params::default_params(), 0).unwrap()
    })
    .clone()
}

/// The smallest tank with a dense film of uneven thickness on every rock surface and sand cell:
/// its films picture hardly compresses, so that the full state is some 25 kB and a viewer with
/// small socket buffers stalls on it.
fn filmed_world() -> World {
    let mut w = small_world();
    let n = w.grid.n_porous();
    let area = w.cfg.face_m2_of(reef_core::config::Layer::Rock);
    let mut x: u64 = 1;
    for s in w.reg.strains.iter_mut().filter(|s| s.pigment != reef_core::strain::Pigment::None) {
        for c in &mut s.pore_c[..n] {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *c = (x >> 40) as f64 / (1u64 << 24) as f64 * 0.05 * area;
        }
    }
    w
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
    for _ in 0..frame["pictures"].as_array().unwrap().len() {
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
    let page = r.text().await.unwrap();
    assert!(page.contains(r#"<canvas id="tank">"#), "the view is the main page");
    assert!(page.contains(r#"src="js/main.js""#));
    // the diagnostic page, under its own name, reads protocol 4 and shows a rock cell's inside
    let r = reqwest::get(format!("http://{}/diag.html", server.addr)).await.unwrap();
    assert_eq!(r.status(), 200);
    let page = r.text().await.unwrap();
    assert!(page.contains("stream"));
    assert!(page.contains("const PROTOCOL = 4;"), "the page checks for protocol 4");
    assert!(page.contains("c.inside"), "the page shows the inside");
    let r = reqwest::get(format!("http://{}/no-such-file.js", server.addr)).await.unwrap();
    assert_eq!(r.status(), 404);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_says_protocol_6() {
    let server = start(TestOptions::default()).await;
    let mut ws = connect(&server).await;
    let hello = next_text(&mut ws).await;
    assert_eq!(hello["t"], "hello");
    assert_eq!(hello["protocol"], 6);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_gets_hello_then_full_state() {
    let server = start(TestOptions { max_viewers: 7, ..TestOptions::default() }).await;
    let mut ws = connect(&server).await;
    let hello = next_text(&mut ws).await;
    assert_eq!(hello["t"], "hello");
    assert_eq!(hello["protocol"], 6);
    assert_eq!(hello["max_viewers"], 7);
    let frame = next_text(&mut ws).await;
    assert_eq!(frame["t"], "frame");
    assert_eq!(frame["step"], 0);
    // the frame says which pictures follow, kinds, films, light, coral shapes, coral state and
    // current, and they do, in that order
    assert_eq!(frame["pictures"], json!([6, 1, 2, 3, 4, 5]));
    let mut tags = Vec::new();
    for _ in 0..6 {
        match next_msg(&mut ws).await {
            Message::Binary(b) => tags.push(b[0]),
            other => panic!("expected a picture, got {other:?}"),
        }
    }
    assert_eq!(tags, [6, 1, 2, 3, 4, 5]);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_joining_later_still_gets_the_pictures() {
    let server = start(TestOptions::default()).await;
    let mut first = connect(&server).await;
    let mut step = joined(&mut first).await;
    // frames that carry neither picture: films come every sixty steps, and at midnight the
    // light does not change
    for _ in 0..3 {
        server.clock.advance(10);
        let frame = next_text(&mut first).await;
        assert_eq!(frame["step"].as_u64().unwrap(), step + 1);
        assert_eq!(frame["pictures"], json!([]));
        step += 1;
    }
    let mut late = connect(&server).await;
    let hello = next_text(&mut late).await;
    assert_eq!(hello["t"], "hello");
    let frame = next_text(&mut late).await;
    assert_eq!(frame["step"].as_u64().unwrap(), step);
    assert_eq!(frame["pictures"], json!([6, 1, 2, 3, 4, 5]));
    let mut tags = Vec::new();
    for _ in 0..6 {
        match next_msg(&mut late).await {
            Message::Binary(b) => tags.push(b[0]),
            other => panic!("expected a picture, got {other:?}"),
        }
    }
    assert_eq!(tags, [6, 1, 2, 3, 4, 5]);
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

/// Reads messages until the server closes the connection; returns the close code and reason.
async fn close_of<S>(ws: &mut WebSocketStream<S>) -> (u16, String)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    loop {
        match timeout(WAIT, ws.next()).await.expect("the server closes within the wait") {
            Some(Ok(Message::Close(Some(frame)))) => return (u16::from(frame.code), frame.reason.to_string()),
            Some(Ok(Message::Close(None))) => panic!("closed without a code"),
            Some(Ok(_)) => {}
            other => panic!("the stream ended without a close frame: {other:?}"),
        }
    }
}

/// A viewer that got a seat: its first message is hello.
async fn seated(url: &str) -> Option<Ws> {
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.ok()?;
    (next_text(&mut ws).await["t"] == "hello").then_some(ws)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn viewers_above_the_cap_are_told_and_closed_with_1013() {
    let server = start(TestOptions { max_viewers: 2, ..TestOptions::default() }).await;
    let url = format!("ws://{}/stream", server.addr);
    // two at once, then a third: the count is taken on the upgrade
    let (a, b) = tokio::join!(tokio_tungstenite::connect_async(&url), tokio_tungstenite::connect_async(&url));
    let (_a, _b) = (a.unwrap(), b.unwrap());
    // the third is upgraded, so that a browser can read why: one message, then the close
    let (mut third, response) = tokio_tungstenite::connect_async(&url).await.expect("the upgrade succeeds");
    assert_eq!(response.status(), 101);
    assert_eq!(next_text(&mut third).await, json!({ "t": "full", "retry_after_s": 30 }));
    assert_eq!(close_of(&mut third).await.0, 1013);
    assert_eq!(server.viewers(), 2, "the refused viewer took no seat");
    // a request for the stream that is no upgrade is answered 503 while it is full
    let r = reqwest::get(format!("http://{}/stream", server.addr)).await.unwrap();
    assert_eq!(r.status(), 503);
    assert_eq!(r.headers()["retry-after"], "30");
    // a seat that is given up can be taken again
    drop(_a);
    let mut again = None;
    for _ in 0..100 {
        if let Some(ws) = seated(&url).await {
            again = Some(ws);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(again.is_some(), "the seat was not given back");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_for_the_stream_that_is_no_upgrade_is_refused_but_not_503_while_seats_are_free() {
    let server = start(TestOptions::default()).await;
    let r = reqwest::get(format!("http://{}/stream", server.addr)).await.unwrap();
    assert!(r.status().is_client_error(), "{}", r.status());
    assert_eq!(server.viewers(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lagging_viewer_is_closed_with_4001() {
    // A viewer stuck in sending the full state, with a long send timeout so that only lagging can end it,
    // and room for one frame in the channel.
    let server = start_for_test(
        filmed_world(),
        TestOptions {
            send_timeout: Duration::from_secs(120),
            broadcast_capacity: 1,
            send_buffer: Some(4096),
            ..TestOptions::default()
        },
    )
    .await;
    let mut slow = connect_stalled(&server).await;
    // frames go out to the reading viewer meanwhile, more than the channel holds for the slow one
    let mut ws = connect(&server).await;
    let mut step = joined(&mut ws).await;
    for _ in 0..4 {
        tick(&server, &mut ws, step).await;
        step += 1;
    }
    // the slow one now reads: hello, the full state, then the close
    assert_eq!(close_of(&mut slow).await, (4001, "lagging".to_string()));
    // the reading viewer is still there
    tick(&server, &mut ws, step).await;
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn viewers_are_closed_with_1001_when_the_simulation_stops() {
    let server = start(TestOptions::default()).await;
    let mut ws = connect(&server).await;
    joined(&mut ws).await;
    server.sim.stop();
    assert_eq!(close_of(&mut ws).await, (1001, "stopped".to_string()));
    // the simulation is gone: the server is dropped, not shut down through it
    drop(server);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_that_never_reads_is_dropped_and_harms_nobody() {
    // the stall depends on a full state far larger than the small buffers: the films of the
    // filmed tank compress badly
    let full = filmed_world();
    let encoded = reef::serve::wire::encode(&reef::serve::frame::Frame::of(
        &full,
        None,
        reef::serve::frame::Mode::Live,
        Vec::new(),
    ));
    let bytes = encoded.text.len() + encoded.pictures.iter().map(|(_, b)| b.len()).sum::<usize>();
    assert!(bytes > 16 * 1024, "the full state of the filmed tank is only {bytes} bytes");
    // Small socket buffers on both ends, so that the full state of a filmed tank fills them, and a shorter time to
    // wait for a send: the viewer that never reads stalls at once instead of after megabytes,
    // and is closed after two seconds instead of ten. Two seconds leave the reading viewer,
    // which shares the small send buffer, a wide margin on a busy machine.
    let server = start_for_test(
        filmed_world(),
        TestOptions { send_timeout: Duration::from_secs(2), send_buffer: Some(4096), ..TestOptions::default() },
    )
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

/// A viewer whose socket takes nothing, with buffers so small that the full state of a filmed
/// tank fills them.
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
    // send timeout can close this viewer, stuck in sending the full state.
    let wait = Duration::from_secs(1);
    let server = start_for_test(
        filmed_world(),
        TestOptions { send_timeout: wait, broadcast_capacity: 1000, send_buffer: Some(4096), ..TestOptions::default() },
    )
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
    assert_eq!(v["pictures"], json!([]));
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
async fn cut_stalk_needs_the_key() {
    let server = start(keyed()).await;
    let cut = json!({ "CutStalk": { "id": 0, "stalk": 0 } });
    let (status, body) = post(&server, "/api/command", None, cut.clone()).await;
    assert_eq!(status, 401, "{body}");
    // with the key it reaches the tank, which has no colony 0 to cut
    let (status, body) = post(&server, "/api/command", Some(KEY), cut).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["error"], "refused: there is no colony 0", "{body}");
    server.shutdown().await;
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
    assert_eq!(body["saved"], true, "{body}");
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
async fn a_fast_forward_through_the_api_is_checked_and_answered_when_it_starts() {
    let server = start(keyed()).await;
    for days in [0u64, 3651, 1 << 40] {
        let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": days })).await;
        assert_eq!(status, 422, "{days}: {body}");
        assert_eq!(body["error"], "days must be between 1 and 3650");
    }
    // answered when it starts, not when it ends: after the answer to nine days, far more steps
    // than any machine runs in the time of a few requests, the first frames show it under way
    // (the answer can come before the first frame of the fast forward is out)
    let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 9 })).await;
    assert_eq!(status, 202, "{body}");
    assert_eq!(body, json!({ "days": 9 }));
    let deadline = Instant::now() + WAIT;
    let s = loop {
        let s = state(&server).await;
        if s["mode"].get("FastForward").is_some() {
            break s;
        }
        assert!(Instant::now() < deadline, "the fast forward of nine days did not start");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let ff = &s["mode"]["FastForward"];
    assert!(ff["done"].as_u64().unwrap() < ff["total"].as_u64().unwrap(), "{s}");
    assert_eq!(ff["total"], 9 * STEPS_PER_DAY);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "long: a fast forward of a whole real day through the API ends in live running a day later"]
async fn fast_forward_through_the_api() {
    let server = start(keyed()).await;
    for days in [0u64, 3651, 1 << 40] {
        let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": days })).await;
        assert_eq!(status, 422, "{days}: {body}");
        assert_eq!(body["error"], "days must be between 1 and 3650");
    }
    let start_step = tank_step(&server);
    let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 1 })).await;
    assert_eq!(status, 202, "{body}");
    assert_eq!(body, json!({ "days": 1 }));
    // gives up when the tank stops moving, not on a slow machine; and in any case after a
    // generous overall limit
    let overall = Instant::now() + Duration::from_secs(30 * 60);
    let mut deadline = Instant::now() + Duration::from_secs(600);
    let mut last_step = start_step;
    let mut seen_fast_forward = false;
    let end = loop {
        let s = state(&server).await;
        let step = s["step"].as_u64().unwrap();
        if step != last_step {
            last_step = step;
            deadline = Instant::now() + Duration::from_secs(600);
        }
        if s["mode"].get("FastForward").is_some() {
            seen_fast_forward = true;
        } else if s["mode"] == "Live" && s["step"].as_u64().unwrap() > start_step {
            break s;
        }
        assert!(Instant::now() < deadline, "the fast forward did not end");
        assert!(Instant::now() < overall, "the fast forward did not end within 30 minutes");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert!(seen_fast_forward, "the state never showed the fast forward");
    assert_eq!(end["step"].as_u64().unwrap(), start_step + STEPS_PER_DAY);
    // answered when it starts, not when it ends: after the answer to nine days, far more steps
    // than any machine runs in the time of a few requests, the first frames show it under way
    // (the answer can come before the first frame of the fast forward is out)
    let (status, _) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 9 })).await;
    assert_eq!(status, 202);
    let s = loop {
        let s = state(&server).await;
        if s["mode"].get("FastForward").is_some() {
            break s;
        }
        assert!(Instant::now() < deadline, "the fast forward of nine days did not start");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let ff = &s["mode"]["FastForward"];
    assert!(ff["done"].as_u64().unwrap() < ff["total"].as_u64().unwrap(), "{s}");
    assert_eq!(ff["total"], 9 * STEPS_PER_DAY);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fast_forward_longer_than_the_copies_kept_is_422() {
    // the test server keeps ten copies
    let server = start(keyed()).await;
    let (status, body) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 10 })).await;
    assert_eq!(status, 422, "{body}");
    assert!(body["error"].as_str().unwrap().contains("at most 9 days"), "{body}");
    assert_eq!(state(&server).await["mode"], "Live");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_fast_forward_is_409() {
    let server = start(keyed()).await;
    let (status, _) = post(&server, "/api/fast-forward", Some(KEY), json!({ "days": 9 })).await;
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
    // a copy of day 0, as the server makes at midnight, and one of day 1 of a timeline that a
    // rollback to day 0 abandons
    let store = Store::open(&server.data_dir, 10).unwrap();
    store.save_copy(&small_world()).unwrap();
    let mut later = small_world();
    later.step = STEPS_PER_DAY;
    store.save_copy(&later).unwrap();
    let (status, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(status, 200);
    let copies = body.as_array().unwrap();
    assert_eq!(copies.len(), 2);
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
    // the later copy is set aside and no longer listed
    let (_, body) = control(&server, "GET", "/api/copies", Some(KEY), None).await;
    assert_eq!(body.as_array().unwrap().iter().map(|c| c["day"].as_u64().unwrap()).collect::<Vec<_>>(), vec![0]);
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
    assert!(body.get("inside").is_none());
    // a rock cell: the surface, then its inside in the same form
    let w = small_world();
    let (rx, ry) = w.grid.slot_xy(w.grid.inside_pairs()[0].0 as usize);
    let (status, body) = get(&server, &format!("/api/cell?x={rx}&y={ry}")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["kind"], "rock");
    assert!(body["pore"]["O2"].is_number() && body["strains"].is_array(), "{body}");
    assert!(body["inside"]["pore"]["O2"].is_number() && body["inside"]["strains"].is_array(), "{body}");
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
        "/api/colony/abc",
        "/api/patch?layer=sideways&x=1&y=1",
        "/api/patch?layer=rock&x=1",
        "/api/patch?x=1&y=1",
        "/api/species/pulsing_xenia/fit?layer=sideways&x=1&y=1",
        "/api/species/pulsing_xenia/fit?layer=rock&x=a&y=1",
        "/api/species/pulsing_xenia/fit?layer=rock&x=1",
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
async fn species_sheets_and_fits_are_answered() {
    let server = start(many_questions()).await;
    let (status, list) = get(&server, "/api/species").await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list[1]["name"], "pulsing_xenia");
    let (status, sheet) = get(&server, "/api/species/pulsing_xenia").await;
    assert_eq!(status, 200, "{sheet}");
    assert!(sheet["checks"].is_array() && sheet["places"]["standable"].is_number(), "{sheet}");
    let (status, fit) = get(&server, "/api/species/pulsing_xenia/fit?layer=front&x=3&y=1").await;
    assert_eq!(status, 200, "{fit}");
    assert_eq!(fit["can_place"], false);
    assert!(fit["reason"].is_string(), "{fit}");
    assert!(fit["snapped"].is_null() && fit["cells"] == json!([]), "{fit}");
    assert_eq!(get(&server, "/api/species/a_stranger").await.0, 404);
    assert_eq!(get(&server, "/api/species/a_stranger/fit?layer=rock&x=1&y=1").await.0, 404);
    assert_eq!(get(&server, "/api/species/pulsing_xenia/fit?layer=rock&x=100000&y=1").await.0, 404);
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
    assert_eq!(get(&server, "/api/lens?x=0&y=0&w=4&h=4").await.0, 429);
    assert_eq!(get(&server, "/api/equipment").await.0, 429);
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
async fn questions_beyond_the_gates_are_503() {
    let server = start(many_questions()).await;
    let (asking, reading) = server.gates();
    // every place for a question waiting on the simulation taken
    let held: Vec<_> = (0..http::MAX_ASKING).map(|_| asking.enter().expect("a place")).collect();
    let r = reqwest::get(format!("http://{}/api/cell?x=0&y=0", server.addr)).await.unwrap();
    assert_eq!(r.status(), 503);
    assert_eq!(r.headers()["retry-after"], "1");
    assert_eq!(get(&server, "/api/strain/1").await.0, 503);
    assert_eq!(get(&server, "/api/lens?x=0&y=0&w=4&h=4").await.0, 503);
    assert_eq!(get(&server, "/api/equipment").await.0, 503);
    drop(held);
    assert_eq!(get(&server, "/api/lens?x=0&y=0&w=4&h=4").await.0, 200);
    assert_eq!(get(&server, "/api/equipment").await.0, 200);
    assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 200);
    // every place for a history read taken
    let held: Vec<_> = (0..http::MAX_READING).map(|_| reading.enter().expect("a place")).collect();
    assert_eq!(get(&server, "/api/history?field=ph&from_day=0&to_day=0").await.0, 503);
    assert_eq!(get(&server, "/api/cell?x=0&y=0").await.0, 200, "reads do not take the questions' places");
    drop(held);
    assert_eq!(get(&server, "/api/history?field=ph&from_day=0&to_day=0").await.0, 200);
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
    assert_eq!(get(&server, "/api/lens?x=0&y=0&w=4&h=4").await.0, 200);
    assert_eq!(get(&server, "/api/equipment").await.0, 200);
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

// ---- what the view needs: the lens, the equipment, the page's files ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_lens_route_answers() {
    let server = start(many_questions()).await;
    let w = small_world();
    let ((px, py), _) = a_porous_and_a_water_cell();
    let (x, y) = (px.saturating_sub(2), py.saturating_sub(2));
    let (status, body) = get(&server, &format!("/api/lens?x={x}&y={y}&w=5&h=4")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((body["x"].as_u64(), body["y"].as_u64()), (Some(x as u64), Some(y as u64)));
    assert_eq!((body["w"].as_u64(), body["h"].as_u64()), (Some(5), Some(4)));
    let cells = body["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 20);
    for (i, c) in cells.iter().enumerate() {
        let porous = w.grid.slot(x + i % 5, y + i / 5).is_some();
        assert_eq!(c.is_array(), porous, "cell {i}: {c}");
        assert!(c.is_array() || c.is_null());
        assert!(c.as_array().is_none_or(|l| l.len() <= 3));
    }
    // clipped to the tank
    let (status, body) = get(&server, &format!("/api/lens?x={}&y=0&w=48&h=48", w.grid.w - 3)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["w"], 3);
    assert_eq!(body["cells"].as_array().unwrap().len(), 3 * 48);
    // outside, oversized, malformed
    assert_eq!(get(&server, &format!("/api/lens?x={}&y=0&w=4&h=4", w.grid.w)).await.0, 404);
    assert_eq!(get(&server, "/api/lens?x=0&y=100000&w=4&h=4").await.0, 404);
    for path in [
        "/api/lens?x=0&y=0&w=49&h=4",
        "/api/lens?x=0&y=0&w=4&h=49",
        "/api/lens?x=0&y=0&w=0&h=4",
        "/api/lens?x=0&y=0&w=4",
        "/api/lens?x=-1&y=0&w=4&h=4",
        "/api/lens?x=a&y=0&w=4&h=4",
        "/api/lens",
    ] {
        let (status, body) = get(&server, path).await;
        assert_eq!(status, 400, "{path}: {body}");
    }
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_equipment_route_answers() {
    let server = start(keyed()).await;
    let (status, body) = get(&server, "/api/equipment").await;
    assert_eq!(status, 200, "{body}");
    for k in ["heater", "skimmer", "doser", "feeder", "changer", "lamp_caps", "schedule", "lamp"] {
        assert!(!body[k].is_null(), "{k}: {body}");
    }
    assert_eq!(body["utc_offset_minutes"], 0);
    assert_eq!(body["fast_forward"], false);
    let (status, body) =
        post(&server, "/api/command", Some(KEY), json!({ "SetWaterChanger": { "every_days": 3.0, "fraction": 0.2 } }))
            .await;
    assert_eq!(status, 200, "{body}");
    let (status, _) = post(&server, "/api/command", Some(KEY), json!({ "SetUtcOffset": { "minutes": 60 } })).await;
    assert_eq!(status, 200);
    // public: no key needed, and none in the answer (`control` checks every body for it)
    let (status, body) = get(&server, "/api/equipment").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["changer"]["every_days"], 3.0);
    assert_eq!(body["changer"]["fraction"], 0.2);
    assert_eq!(body["utc_offset_minutes"], 60);
    assert_eq!(body["fast_forward"], false);
    // the next frame carries the new offset
    server.clock.advance(10);
    wait_for_step(&server, 1).await;
    // `/api/state` is made by the fan-out from the frames channel, a moment after the frame
    let deadline = Instant::now() + WAIT;
    let mut now = state(&server).await;
    while now["step"] != 1 {
        assert!(Instant::now() < deadline, "the state stayed at step {}", now["step"]);
        tokio::time::sleep(Duration::from_millis(10)).await;
        now = state(&server).await;
    }
    assert_eq!(now["utc_offset_minutes"], 60);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn asking_the_lens_does_not_change_the_tank() {
    let (server, twin) = (start(many_questions()).await, start(TestOptions::default()).await);
    let ((px, py), _) = a_porous_and_a_water_cell();
    for i in 0..20 {
        let path = if i % 2 == 0 {
            format!("/api/lens?x={}&y={}&w=48&h=48", px.saturating_sub(i), py.saturating_sub(i))
        } else {
            "/api/equipment".to_string()
        };
        let (status, body) = get(&server, &path).await;
        assert_eq!(status, 200, "{path}: {body}");
    }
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scripts_and_styles_have_their_content_types() {
    let server = start(TestOptions::default()).await;
    for (path, kind) in [("/js/main.js", "text/javascript"), ("/style.css", "text/css")] {
        let r = reqwest::get(format!("http://{}{path}", server.addr)).await.unwrap();
        assert_eq!(r.status(), 200, "{path}");
        assert!(r.headers()["content-type"].to_str().unwrap().starts_with(kind), "{path}");
    }
    // sent as written: an HTTP client would resolve the dots itself
    for path in ["/js/no-such.js", "/js/", "/js/../style.css", "/../Cargo.toml", "/js/%2e%2e/style.css"] {
        assert_eq!(raw_status(&server, path).await, 404, "{path}");
    }
    server.shutdown().await;
}

/// The status of a GET for `path` exactly as written.
async fn raw_status(server: &TestServer, path: &str) -> u16 {
    let mut tcp = TcpStream::connect(server.addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: reef\r\nConnection: close\r\n\r\n");
    tcp.write_all(request.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    timeout(WAIT, tcp.read_to_end(&mut reply)).await.expect("an answer").unwrap();
    let reply = String::from_utf8_lossy(&reply);
    reply.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("no status in {reply}"))
}

// ---- the soak on two cores -------------------------------------------------------------------

/// What one soak viewer saw, counted from the moment the tank settled into live pacing.
#[derive(Default)]
struct Seen {
    text_bytes: u64,
    binary_bytes: u64,
    longest_gap: Duration,
    /// Frames counted.
    frames: u64,
    last_step: u64,
    /// The stream ended or failed before the viewer was told to stop.
    dropped: bool,
}

fn env_number(name: &str, default: u64) -> u64 {
    match std::env::var(name) {
        Ok(v) => v.parse().unwrap_or_else(|_| panic!("{name} must be a whole number, got {v:?}")),
        Err(_) => default,
    }
}

/// The first line of /proc/`pid`/status that starts with `key`, as a number of kB; 0 when it
/// cannot be read (the caller asserts that it was).
fn proc_kb(pid: u32, key: &str) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix(key))
        .and_then(|rest| rest.trim_start_matches(':').split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

/// `HH:MM` UTC of a Unix time.
fn utc_time_of_day(unix_s: i64) -> String {
    let s = unix_s.rem_euclid(86400);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

fn machine() -> String {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = cpuinfo
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map_or("unknown", |(_, v)| v.trim())
        .to_string();
    let online = cpuinfo.lines().filter(|l| l.starts_with("processor")).count();
    let allowed = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!("{model}, {online} cores ({allowed} allowed to this process)")
}

/// One viewer: reads everything until told to stop. Counts start when `settled` is set.
async fn soak_viewer(
    url: String,
    settled: std::sync::Arc<std::sync::OnceLock<Instant>>,
    mut stop: tokio::sync::watch::Receiver<bool>,
) -> Seen {
    let mut seen = Seen::default();
    let Ok((mut ws, _)) = tokio_tungstenite::connect_async(url).await else {
        seen.dropped = true;
        return seen;
    };
    let mut last_frame: Option<Instant> = None;
    loop {
        tokio::select! {
            _ = stop.changed() => {
                // the time since the last frame counts too
                if let Some(last) = last_frame {
                    seen.longest_gap = seen.longest_gap.max(Instant::now() - last);
                }
                return seen;
            }
            msg = ws.next() => {
                let now = Instant::now();
                let counting = settled.get().is_some_and(|s| now >= *s);
                match msg {
                    Some(Ok(Message::Text(t))) => {
                        if counting {
                            seen.text_bytes += t.len() as u64;
                        }
                        if let Ok(v) = serde_json::from_str::<Value>(&t)
                            && v["t"] == "frame"
                        {
                            seen.last_step = v["step"].as_u64().unwrap_or(seen.last_step);
                            if counting {
                                if let Some(last) = last_frame {
                                    seen.longest_gap = seen.longest_gap.max(now - last);
                                }
                                last_frame = Some(now);
                                seen.frames += 1;
                            }
                        }
                    }
                    Some(Ok(Message::Binary(b))) => {
                        if counting {
                            seen.binary_bytes += b.len() as u64;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => {
                        seen.dropped = true;
                        return seen;
                    }
                }
            }
        }
    }
}

/// Run with `taskset -c 0,1 cargo test -p reef --release --test serve -- --ignored two_cores --nocapture`.
/// `REEF_SOAK_SECONDS` (default 600) and `REEF_SOAK_VIEWERS` (default 300, at least 1) shorten it
/// for a trial.
///
/// Starts the built `reef serve` as a process, so that the memory read is the server's and the
/// viewers' memory is not in it, on the reference tank, two simulation threads, the system clock.
/// The viewers run in this process, on the same cores as the server under `taskset`.
#[test]
#[ignore]
fn two_cores_three_hundred_viewers() {
    let seconds = env_number("REEF_SOAK_SECONDS", 600);
    let viewers = env_number("REEF_SOAK_VIEWERS", 300) as usize;
    assert!(viewers >= 1, "REEF_SOAK_VIEWERS must be at least 1");
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
    assert!(world.exists(), "{} is missing", world.display());
    let data = std::env::temp_dir().join(format!("reef-soak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    // The reference file's clock stands about three weeks ahead of real time (it was run ahead
    // offline). Started as it is, the server would move it back by whole days and first catch up
    // what is left, between nothing and a day of steps depending on the hour, which on two cores
    // can take longer than this test waits. For a live-paced measurement that does not depend on
    // the hour, a scratch copy of the tank, unchanged but for its clock, is started a few steps
    // behind real time: within the start rule (no move), it catches up those steps and runs live.
    let behind_s: i64 = 25;
    let started = std::env::temp_dir().join(format!("reef-soak-{}.reef", std::process::id()));
    {
        let mut tank = reef_core::load(&world).expect("the reference tank loads");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        tank.clock.start_unix_s = now - tank.step as i64 * 10 - behind_s;
        reef_core::save(&tank, &started).expect("the scratch copy is written");
    }

    let spawned = Instant::now();
    let mut server = std::process::Command::new(env!("CARGO_BIN_EXE_reef"));
    // the server dies with this test's thread, also when the test fails before it stops it
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            server.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    let mut child = server
        .args(["serve", "--listen", "127.0.0.1:0", "--threads", "2", "--max-viewers"])
        .arg((viewers + 10).to_string())
        .arg("--data")
        .arg(&data)
        .arg("--world")
        .arg(&started)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("reef serve starts");
    let pid = child.id();
    let mut line = String::new();
    // kept open until the end: the server must not meet a closed pipe
    let mut out = std::io::BufReader::new(child.stdout.take().expect("piped"));
    {
        use std::io::BufRead;
        out.read_line(&mut line).expect("the server says where it listens");
    }
    let addr = line
        .split_whitespace()
        .nth(2)
        .and_then(|u| u.strip_prefix("http://"))
        .unwrap_or_else(|| panic!("unexpected first line of the server: {line:?}"))
        .trim_end_matches(',')
        .to_string();
    let listening_after = spawned.elapsed();

    let result =
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(async {
            let url = format!("ws://{addr}/stream");
            let settled = std::sync::Arc::new(std::sync::OnceLock::<Instant>::new());
            let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
            let tasks: Vec<_> = (0..viewers)
                .map(|_| tokio::spawn(soak_viewer(url.clone(), settled.clone(), stop_rx.clone())))
                .collect();

            // The settling is watched on a viewer of its own: live pacing is two gaps of about
            // ten seconds in a row, in mode Live.
            let (mut probe, _) = tokio_tungstenite::connect_async(&url).await.expect("the probe connects");
            let (mut last, mut slow_gaps) = (None::<Instant>, 0);
            let give_up = Instant::now() + Duration::from_secs(40 * 60);
            let (first_step, first_at) = loop {
                let msg = timeout(Duration::from_secs(60), probe.next()).await.expect("a frame within a minute");
                let t = match msg {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(_)) => continue,
                    other => panic!("the probe's stream ended before live pacing: {other:?}"),
                };
                let v: Value = serde_json::from_str(&t).unwrap();
                if v["t"] != "frame" {
                    continue;
                }
                let now = Instant::now();
                assert!(now < give_up, "the tank did not settle into live pacing");
                let live = v["mode"] == "Live" && v["behind_s"] == 0;
                match last {
                    Some(l) if live && now - l >= Duration::from_secs(8) => slow_gaps += 1,
                    _ => slow_gaps = 0,
                }
                last = Some(now);
                if slow_gaps >= 2 {
                    settled.set(now).expect("set once");
                    break (v["step"].as_u64().unwrap(), now);
                }
            };
            let startup = spawned.elapsed() - (Instant::now() - first_at);

            // the run proper: the probe keeps reading, the server's memory is sampled each second
            let end = first_at + Duration::from_secs(seconds);
            let (mut rss_peak_kb, mut last_step) = (0u64, first_step);
            let mut probe_gap = Duration::ZERO;
            let mut probe_dropped = false;
            let mut last_frame = first_at;
            // the tank's time of day and lamp levels, at the first and the last frame of the run
            let mut tank: Vec<(i64, Value)> = Vec::new();
            let mut sample = tokio::time::interval(Duration::from_secs(1));
            loop {
                tokio::select! {
                    _ = tokio::time::sleep_until(tokio::time::Instant::from_std(end)) => break,
                    _ = sample.tick() => rss_peak_kb = rss_peak_kb.max(proc_kb(pid, "VmRSS")),
                    msg = probe.next() => match msg {
                        Some(Ok(Message::Text(t))) => {
                            let v: Value = serde_json::from_str(&t).unwrap();
                            if v["t"] == "frame" {
                                let now = Instant::now();
                                probe_gap = probe_gap.max(now - last_frame);
                                last_frame = now;
                                last_step = v["step"].as_u64().unwrap();
                                let seen = (v["unix_s"].as_i64().unwrap(), v["lamp"].clone());
                                if tank.len() < 2 { tank.push(seen) } else { tank[1] = seen }
                            }
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => {
                            probe_dropped = true;
                            break;
                        }
                    },
                }
            }
            // the time since the probe's last frame counts too
            probe_gap = probe_gap.max(Instant::now() - last_frame);
            let _ = stop_tx.send(true);
            let mut seen = Vec::new();
            for t in tasks {
                seen.push(t.await.expect("a viewer task does not panic"));
            }
            (seen, first_step, last_step, startup, rss_peak_kb, probe_gap, probe_dropped, tank)
        });
    let (seen, first_step, last_step, startup, rss_peak_kb, probe_gap, probe_dropped, tank) = result;
    let hwm_kb = proc_kb(pid, "VmHWM");

    // stop the server as a service manager does, and see that it saved and exited cleanly
    let _ = std::process::Command::new("kill").args(["-TERM", &pid.to_string()]).status();
    let status = child.wait().expect("the server ends");
    drop(out);
    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_file(&started);

    let advanced = last_step - first_step;
    let dropped = seen.iter().filter(|s| s.dropped).count() + usize::from(probe_dropped);
    let fewest_frames = seen.iter().map(|s| s.frames).min().unwrap_or(0);
    let minutes = seconds as f64 / 60.0;
    let per_viewer = |f: fn(&Seen) -> u64| seen.iter().map(f).sum::<u64>() as f64 / seen.len() as f64 / minutes;
    let longest = seen.iter().map(|s| s.longest_gap).max().unwrap_or_default().max(probe_gap);

    // the step time, from the bench on the same tank and the same cores once the server is gone
    let bench = std::process::Command::new(env!("CARGO_BIN_EXE_reef"))
        .args(["bench", "--steps", "50", "--threads", "2"])
        .arg(&world)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();

    println!("machine:            {}", machine());
    println!("viewers:            {viewers} (+1 probe), duration {seconds} s from the first live frame");
    println!("start:              the tank's clock set {behind_s} s behind real time (a scratch copy), caught up live");
    println!("cores:              the viewers run on the same cores as the server: CPU use is not the server's alone");
    if let (Some(first), Some(last)) = (tank.first(), tank.last()) {
        println!(
            "tank time:          {} to {} UTC, lamp levels {} to {}",
            utc_time_of_day(first.0),
            utc_time_of_day(last.0),
            first.1,
            last.1
        );
    }
    println!(
        "start-up:           listening after {:.1} s, live pacing after {:.1} s",
        listening_after.as_secs_f64(),
        startup.as_secs_f64()
    );
    println!("steps advanced:     {advanced} (from step {first_step} to {last_step})");
    println!(
        "step time:          {}",
        if bench.trim().is_empty() {
            "not measured".to_string()
        } else {
            format!("not measured during the soak; `reef bench` on the same tank afterwards: {}", bench.trim())
        }
    );
    println!("text per viewer:    {:.0} bytes per minute", per_viewer(|s| s.text_bytes));
    println!("binary per viewer:  {:.0} bytes per minute", per_viewer(|s| s.binary_bytes));
    println!(
        "server memory:      peak {:.1} MiB resident (sampled {:.1} MiB), read from /proc/{pid}/status",
        hwm_kb as f64 / 1024.0,
        rss_peak_kb as f64 / 1024.0
    );
    println!("longest frame gap:  {:.1} s at any viewer", longest.as_secs_f64());
    println!("viewers dropped:    {dropped}");
    println!("fewest frames:      {fewest_frames} at one viewer");
    println!("server exit:        {status}");

    let expect = seconds / 10;
    assert!(
        (expect.saturating_sub(1)..=expect + 1).contains(&advanced),
        "the tank advanced {advanced} steps in {seconds} s; expected {expect} +- 1"
    );
    assert_eq!(dropped, 0, "viewers were dropped");
    // every viewer saw frames all along, not only a few at the start
    let at_least = (seconds / 10).saturating_sub(1);
    for (i, s) in seen.iter().enumerate() {
        assert!(
            s.frames >= at_least || s.last_step + 1 >= last_step,
            "viewer {i} counted {} frames (at least {at_least}) and stopped at step {} of {last_step}",
            s.frames,
            s.last_step
        );
    }
    assert!(hwm_kb > 0 && rss_peak_kb > 0, "the server's memory was not read");
    assert!(hwm_kb < 1024 * 1024, "the server held {hwm_kb} kB");
    assert!(longest < Duration::from_secs(15), "a viewer waited {longest:?} for a frame");
    assert!(status.success(), "the server did not exit cleanly: {status}");
}
