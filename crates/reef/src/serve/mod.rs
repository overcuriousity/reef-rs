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

/// What the server is made of, besides the world, the store and the clock.
#[derive(Clone)]
struct Settings {
    max_viewers: usize,
    key: Option<auth::Key>,
    behind_proxy: bool,
    sim: SimOptions,
    stream: StreamOptions,
}

/// Builds the server from a world loaded from `store`: the simulation thread, the state of the
/// web side and the routes. Used by `reef serve` and by the tests alike.
async fn assemble<C: sim::WallClock + Clone + Sync>(
    world: World,
    store: &Store,
    clock: C,
    settings: Settings,
    questions: http::QuestionLimit,
) -> (Arc<SimHandle>, AppState, axum::Router) {
    let (sim, hello) = spawn_sim(world, store, clock.clone(), &settings);
    let (app, router) = build_app(&sim, hello, store, clock, settings, questions).await;
    (sim, app, router)
}

/// Starts the simulation thread; returns it with the encoded hello message of its tank.
fn spawn_sim<C: sim::WallClock + Clone + Sync>(
    world: World,
    store: &Store,
    clock: C,
    settings: &Settings,
) -> (Arc<SimHandle>, Arc<String>) {
    let hello = Arc::new(wire::encode_hello(&frame::hello(&world, settings.max_viewers)));
    (Arc::new(sim::spawn(world, store.clone(), clock, settings.sim.clone())), hello)
}

/// Waits for the simulation's first answer, then builds the state of the web side and the routes.
async fn build_app<C: sim::WallClock + Clone + Sync>(
    sim: &Arc<SimHandle>,
    hello: Arc<String>,
    store: &Store,
    clock: C,
    settings: Settings,
    questions: http::QuestionLimit,
) -> (AppState, axum::Router) {
    // The thread publishes the world again when it starts, before it answers anything: once it
    // has answered, the fan-out begins at that frame and viewers see no step twice.
    let answered = sim.ask(Request::Inspect(Question::Cell { x: 0, y: 0 })).await;
    assert!(matches!(answered, Ok(Ok(_))), "the simulation answers: {answered:?}");
    let app = AppState::new(
        sim.clone(),
        hello,
        settings.max_viewers,
        store.clone(),
        settings.key,
        Arc::new(clock),
        settings.stream,
        questions,
        settings.behind_proxy,
    );
    let router = http::router(app.clone());
    (app, router)
}

/// Why the simulation could not be asked to stop and save.
#[derive(Debug, PartialEq)]
enum StopError {
    /// The request was not accepted or not answered before the deadline.
    Unanswered,
    /// The simulation answered that the exit save failed.
    SaveFailed(String),
}

/// Asks the simulation to shut down and returns once it has saved. A full queue answers `Busy`;
/// the request is made again after `pause` until it is accepted, and the whole is bounded by
/// `deadline`, so a simulation that cannot answer does not hold the process for ever.
async fn request_shutdown(
    ask: impl Fn() -> oneshot::Receiver<sim::Reply>,
    deadline: Duration,
    pause: Duration,
) -> Result<(), StopError> {
    let until = tokio::time::Instant::now() + deadline;
    loop {
        let remaining = until.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, ask()).await {
            Err(_) | Ok(Err(_)) => return Err(StopError::Unanswered),
            Ok(Ok(Ok(_))) => return Ok(()),
            Ok(Ok(Err(sim::ReplyError::Busy))) => {
                if remaining.is_zero() {
                    return Err(StopError::Unanswered);
                }
                tokio::time::sleep(pause.min(remaining)).await;
            }
            Ok(Ok(Err(e))) => return Err(StopError::SaveFailed(format!("{e:?}"))),
        }
    }
}

/// How long the simulation gets to take the request to shut down and answer it.
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(30);

/// Stops the simulation and waits for its exit save. If it does not take the request, closes
/// its request channel instead, which makes the thread save and stop all the same.
async fn stop_simulation(sim: Arc<SimHandle>) -> Result<(), String> {
    let finished = sim.finished();
    let asked = request_shutdown(|| sim.ask(Request::Shutdown), SHUTDOWN_DEADLINE, Duration::from_millis(50)).await;
    let outcome = match asked {
        Ok(()) => Ok(()),
        Err(StopError::SaveFailed(e)) => Err(format!("the exit save failed: {e}")),
        Err(StopError::Unanswered) => {
            eprintln!("reef: the simulation did not take the request to stop; closing its queue instead");
            close_queue(sim).await
        }
    };
    let ended = tokio::task::spawn_blocking(move || finished.wait(SAVE_WAIT)).await.unwrap_or(false);
    outcome?;
    if ended { Ok(()) } else { Err("the simulation did not stop in time".into()) }
}

/// Drops the last hold on the simulation's request channel: the thread then saves and stops.
async fn close_queue(mut sim: Arc<SimHandle>) -> Result<(), String> {
    // connection tasks may still be letting go of the handle
    for _ in 0..500 {
        match Arc::try_unwrap(sim) {
            Ok(handle) => {
                drop(handle);
                return Ok(());
            }
            Err(shared) => {
                sim = shared;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    }
    Err("the simulation could not be stopped: its request queue is still in use".into())
}

/// How `reef serve` is set up.
#[derive(Clone, Debug)]
pub struct ServeOptions {
    pub data: PathBuf,
    /// A world to start the tank from; only for a data directory that holds none.
    pub world: Option<PathBuf>,
    pub listen: SocketAddr,
    pub key_file: Option<PathBuf>,
    pub max_viewers: usize,
    pub threads: usize,
    pub keep_copies: usize,
    pub catch_up_hours: u32,
    pub save_every_s: u32,
    pub behind_proxy: bool,
}

/// How long open connections get to finish once the server is told to stop.
const WEB_STOP_WAIT: Duration = Duration::from_secs(5);
/// Longest wait for the simulation's exit save.
const SAVE_WAIT: Duration = Duration::from_secs(600);

/// Runs the server until SIGINT or SIGTERM, then saves and returns.
pub fn serve(opts: ServeOptions) -> Result<(), String> {
    if opts.threads == 0 {
        return Err("--threads must be at least 1".into());
    }
    let key = auth::load(opts.key_file.as_deref())?;
    // Everything that can be refused is refused before the data directory is touched.
    let first_world = match (&opts.world, store::holds_tank(&opts.data)) {
        (Some(_), true) => {
            return Err(format!(
                "{} already holds a tank; --world is only for the first start, so leave it out",
                opts.data.display()
            ));
        }
        (None, false) => {
            return Err(format!(
                "{} holds no tank; give --world FILE to start one, or --data of a directory that has one",
                opts.data.display()
            ));
        }
        (Some(file), false) => Some(reef_core::load(file).map_err(|e| format!("{}: {e}", file.display()))?),
        (None, true) => None,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the runtime: {e}"))?;
    runtime.block_on(run_server(opts, key, first_world))
}

async fn run_server(opts: ServeOptions, key: Option<auth::Key>, first_world: Option<World>) -> Result<(), String> {
    use tokio::signal::unix::{SignalKind, signal};
    let listener = tokio::net::TcpListener::bind(opts.listen)
        .await
        .map_err(|e| format!("cannot listen on {}: {e}", opts.listen))?;
    let addr = listener.local_addr().map_err(|e| format!("cannot read the listening address: {e}"))?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|e| format!("cannot watch for SIGINT: {e}"))?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|e| format!("cannot watch for SIGTERM: {e}"))?;

    let store = Store::open(&opts.data, opts.keep_copies)?;
    if let Some(world) = &first_world {
        store.save_live(world).map_err(|e| {
            format!("{e} (the data directory {} may now hold a partial start; look before starting again)", opts.data.display())
        })?;
    }
    let (world, note) = store.load_live()?;
    if let Some(note) = note {
        eprintln!("reef: {note}");
        // the simulation keeps the log from here on; this line is the first in it
        match reef_core::LogWriter::open(&store.log_dir()).and_then(|mut log| log.note(world.step, &note)) {
            Ok(()) => {}
            Err(e) => eprintln!("reef: cannot write that to the log: {e}"),
        }
    }
    let (day, step) = (world.step / reef_core::config::STEPS_PER_DAY, world.step);
    let settings = Settings {
        max_viewers: opts.max_viewers,
        key: key.clone(),
        behind_proxy: opts.behind_proxy,
        sim: SimOptions { threads: opts.threads, catch_up_hours: opts.catch_up_hours, save_every_s: opts.save_every_s },
        stream: StreamOptions::default(),
    };
    let questions = http::QuestionLimit::new(http::QUESTIONS_PER_S, http::MAX_CLIENTS);
    let (sim, hello) = spawn_sim(world, &store, sim::SystemClock, &settings);
    // a signal while the simulation starts up stops it all the same
    let built = tokio::select! {
        built = build_app(&sim, hello, &store, sim::SystemClock, settings, questions) => Some(built),
        _ = interrupt.recv() => None,
        _ = terminate.recv() => None,
    };
    let Some((app, router)) = built else {
        return stop_simulation(sim).await;
    };

    let (stop, stopped) = oneshot::channel::<()>();
    let mut web = tokio::spawn(async move {
        axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(async {
                let _ = stopped.await;
            })
            .await
    });
    {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        let controls = if key.is_some() { "on" } else { "off" };
        let _ = writeln!(out, "listening on http://{addr}, tank day {day}, step {step}, controls {controls}");
        let _ = out.flush();
    }

    let mut web_result = None;
    tokio::select! {
        _ = interrupt.recv() => {}
        _ = terminate.recv() => {}
        done = &mut web => web_result = Some(done),
    }
    // Signals that come now are caught and dropped: the save is not to be cut short.
    let _ = stop.send(());
    if web_result.is_none() {
        // viewers that keep their connection open must not hold up the save
        match tokio::time::timeout(WEB_STOP_WAIT, &mut web).await {
            Ok(done) => web_result = Some(done),
            Err(_) => web.abort(),
        }
    }
    drop(app);
    let saved = stop_simulation(sim).await;
    saved?;
    match web_result {
        Some(Err(e)) => Err(format!("the web server failed: {e}")),
        Some(Ok(Err(e))) => Err(format!("the web server failed: {e}")),
        _ => Ok(()),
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
    let settings = Settings {
        max_viewers: opts.max_viewers,
        key: opts.key.clone(),
        behind_proxy: opts.behind_proxy,
        sim: SimOptions { threads: 2, catch_up_hours: 48, save_every_s: opts.save_every_s },
        stream: StreamOptions { broadcast_capacity: opts.broadcast_capacity, send_timeout: opts.send_timeout },
    };
    let question_clock = Arc::new(http::ManualInstants::new());
    let questions = http::QuestionLimit::with_manual_clock(opts.questions_per_s, question_clock.clone());
    let (sim, app, router) = assemble(world, &store, clock.clone(), settings, questions).await;

    let socket = tokio::net::TcpSocket::new_v4().expect("a socket can be made");
    if let Some(bytes) = opts.send_buffer {
        // connections accepted from the listener take its send buffer
        socket.set_send_buffer_size(bytes).expect("the send buffer can be set");
    }
    socket.bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("a free port");
    let listener = socket.listen(64).expect("the socket listens");
    let addr = listener.local_addr().expect("the listener has an address");
    let (stop, stopped) = oneshot::channel::<()>();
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use reef_core::{Params, WorldConfig};

    use super::*;

    fn small_world() -> World {
        World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 5 }, Params::default_params(), 0).unwrap()
    }

    fn busy() -> oneshot::Receiver<sim::Reply> {
        let (tx, rx) = oneshot::channel();
        let _ = tx.send(Err(sim::ReplyError::Busy));
        rx
    }

    #[tokio::test(flavor = "current_thread")]
    async fn shutdown_is_asked_again_while_the_queue_is_full_and_the_exit_save_happens() {
        let server = start_for_test(small_world(), TestOptions::default()).await;
        server.clock.advance(30);
        let mut frames = server.sim.frames();
        tokio::time::timeout(Duration::from_secs(60), frames.wait_for(|f| f.step > 0))
            .await
            .expect("the tank steps")
            .expect("the thread runs");
        // the tank steps to the new time; the live file still holds step 0
        let store = Store::open(&server.data_dir, 10).unwrap();
        let tries = Cell::new(0);
        let result = request_shutdown(
            || {
                tries.set(tries.get() + 1);
                if tries.get() <= 5 { busy() } else { server.sim.ask(Request::Shutdown) }
            },
            Duration::from_secs(30),
            Duration::from_millis(5),
        )
        .await;
        assert_eq!(result, Ok(()));
        assert_eq!(tries.get(), 6);
        assert!(server.sim.finished().wait(Duration::from_secs(30)));
        let saved = store.load_live().unwrap().0;
        assert!(saved.step > 0, "the exit save holds the steps made since the start");
        // the simulation has ended already; dropping the server removes the data directory
        drop(server);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_queue_that_stays_full_ends_in_unanswered_not_a_long_wait() {
        let started = Instant::now();
        let result = request_shutdown(busy, Duration::from_millis(100), Duration::from_millis(5)).await;
        assert_eq!(result, Err(StopError::Unanswered));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
