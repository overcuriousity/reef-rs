//! `reef serve`: a tank that runs in real time and is watched from browsers.

pub mod auth;
pub mod frame;
pub mod http;
pub mod inspect;
pub mod maintenance;
pub mod sim;
pub mod store;
pub mod wire;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use reef_core::World;
use reef_core::config::DT_S;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use self::http::{AppState, StreamOptions};
use self::inspect::Question;
use self::sim::{Finished, Request, SimHandle, SimOptions, TestClock};
use self::store::Store;

/// How a test server is set up. Build it as `TestOptions { field, ..TestOptions::default() }`,
/// so that options added later do not break callers.
#[derive(Clone, Debug)]
pub struct TestOptions {
    pub max_viewers: usize,
    pub send_timeout: Duration,
    pub broadcast_capacity: usize,
    /// The kernel's send buffer for each connection, in bytes; `None` leaves it to the kernel.
    /// Small, it makes a viewer that never reads stall at once.
    pub send_buffer: Option<u32>,
    /// The access key; `None` leaves the controls off, as a server without a key file.
    pub key: Option<auth::Key>,
    /// Seconds between saves of the live file, which also write out the log.
    pub save_every_s: u32,
    /// Questions each client address may ask per second of the public inspector routes.
    pub questions_per_s: usize,
    /// Name clients by `X-Forwarded-For`, as behind the reverse proxy.
    pub behind_proxy: bool,
}

impl Default for TestOptions {
    fn default() -> TestOptions {
        let stream = StreamOptions::default();
        TestOptions {
            max_viewers: 20,
            send_timeout: stream.send_timeout,
            broadcast_capacity: stream.broadcast_capacity,
            send_buffer: None,
            key: None,
            save_every_s: 600,
            questions_per_s: http::QUESTIONS_PER_S,
            behind_proxy: false,
        }
    }
}

/// A server on a free port of 127.0.0.1, with its own data directory and a clock that moves
/// only when told to.
pub struct TestServer {
    pub addr: SocketAddr,
    pub data_dir: PathBuf,
    pub clock: TestClock,
    pub sim: Arc<SimHandle>,
    /// The time of the limit on questions; moves only when told to.
    pub question_clock: Arc<http::ManualInstants>,
    app: AppState,
    stop: oneshot::Sender<()>,
    web: JoinHandle<()>,
    /// Last, so that it is dropped last: removes the data directory, also when a test panics.
    _dir: RemoveOnDrop,
}

/// Removes the data directory when dropped, once the simulation thread has ended. A server
/// dropped without `shutdown` (a test that panicked) still has its simulation running, and the
/// web side holding it: the guard asks it to shut down, waits for its exit save, and only then
/// removes the directory, so that nothing writes into it, or makes it again, afterwards.
struct RemoveOnDrop {
    dir: PathBuf,
    sim: Weak<SimHandle>,
    finished: Finished,
}

/// Longest wait for the simulation to end before the data directory is left behind.
const STOP_WAIT: Duration = Duration::from_secs(10);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        // after `shutdown` the thread has ended and nothing is left to ask
        if let Some(sim) = self.sim.upgrade() {
            // never waits; the reply is of no interest
            drop(sim.ask(Request::Shutdown));
        }
        if !self.finished.wait(STOP_WAIT) {
            eprintln!("test server: the simulation did not stop within {STOP_WAIT:?}; leaving {}", self.dir.display());
            return;
        }
        if let Err(e) = std::fs::remove_dir_all(&self.dir) {
            eprintln!("test server: cannot remove {}: {e}", self.dir.display());
        }
    }
}

impl TestServer {
    /// Viewers connected now.
    pub fn viewers(&self) -> usize {
        self.app.stream.viewers()
    }

    /// Stops the web side, then the simulation, and removes the data directory. A server dropped
    /// without this (a test that panicked) still removes its data directory.
    pub async fn shutdown(self) {
        // the data directory goes with the guard, once the simulation has stopped
        drop(self.stop().await);
    }

    /// Stops the server as `shutdown` does and returns the tank it saved.
    pub async fn shutdown_and_load(self) -> World {
        let data_dir = self.data_dir.clone();
        let _dir = self.stop().await;
        let store = Store::open(&data_dir, 10).expect("the data directory is there");
        store.load_live().expect("the live file loads").0
    }

    /// Stops the web side, then the simulation; returns the guard of the data directory.
    async fn stop(self) -> RemoveOnDrop {
        let TestServer { sim, app, stop, web, _dir, .. } = self;
        let _ = stop.send(());
        web.await.expect("the web side ends cleanly");
        drop(app);
        let reply = sim.ask(Request::Shutdown).await.expect("the simulation answers");
        assert!(reply.is_ok(), "shutdown failed: {reply:?}");
        // the last connection tasks may still be letting go of the state
        let mut sim = sim;
        let deadline = Instant::now() + Duration::from_secs(10);
        let handle = loop {
            match Arc::try_unwrap(sim) {
                Ok(handle) => break handle,
                Err(shared) if Instant::now() < deadline => {
                    sim = shared;
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Err(_) => panic!("the simulation handle is still held"),
            }
        };
        tokio::task::spawn_blocking(move || handle.join()).await.expect("the simulation thread ends cleanly");
        _dir
    }
}

/// Starts a server on `world` for a test.
pub async fn start_for_test(world: World, opts: TestOptions) -> TestServer {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let data_dir = std::env::temp_dir().join(format!(
        "reef-serve-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&data_dir);
    let store = Store::open(&data_dir, 10).expect("the data directory can be made");
    store.save_live(&world).expect("the live file can be written");

    // the clock stands at the world's step: nothing is due until it is moved
    let clock = TestClock::new(world.clock.start_unix_s + world.step as i64 * DT_S as i64);
    let hello = Arc::new(wire::encode_hello(&frame::hello(&world, opts.max_viewers)));
    let sim_opts = SimOptions { threads: 2, catch_up_hours: 48, save_every_s: opts.save_every_s };
    let sim = Arc::new(sim::spawn(world, store.clone(), clock.clone(), sim_opts));
    // The thread publishes the world again when it starts, before it answers anything: once it
    // has answered, the fan-out begins at that frame and viewers see no step twice.
    let answered = sim.ask(Request::Inspect(Question::Cell { x: 0, y: 0 })).await;
    assert!(matches!(answered, Ok(Ok(_))), "the simulation answers: {answered:?}");
    let stream = StreamOptions { broadcast_capacity: opts.broadcast_capacity, send_timeout: opts.send_timeout };
    let question_clock = Arc::new(http::ManualInstants::new());
    let app = AppState::new(
        sim.clone(),
        hello,
        opts.max_viewers,
        store.clone(),
        opts.key.clone(),
        Arc::new(clock.clone()),
        stream,
        http::QuestionLimit::with_manual_clock(opts.questions_per_s, question_clock.clone()),
        opts.behind_proxy,
    );

    let socket = tokio::net::TcpSocket::new_v4().expect("a socket can be made");
    if let Some(bytes) = opts.send_buffer {
        // connections accepted from the listener take its send buffer
        socket.set_send_buffer_size(bytes).expect("the send buffer can be set");
    }
    socket.bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("a free port");
    let listener = socket.listen(64).expect("the socket listens");
    let addr = listener.local_addr().expect("the listener has an address");
    let (stop, stopped) = oneshot::channel::<()>();
    let router = http::router(app.clone());
    let web = tokio::spawn(async move {
        axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(async {
                let _ = stopped.await;
            })
            .await
            .expect("the server runs");
    });
    let _dir = RemoveOnDrop { dir: data_dir.clone(), sim: Arc::downgrade(&sim), finished: sim.finished() };
    TestServer { addr, data_dir, clock, sim, question_clock, app, stop, web, _dir }
}
