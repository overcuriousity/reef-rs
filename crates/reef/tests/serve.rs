//! The server as viewers see it: the page, the state and the stream.

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reef::serve::{TestOptions, TestServer, start_for_test};
use reef_core::{Params, World, WorldConfig};
use serde_json::Value;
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
