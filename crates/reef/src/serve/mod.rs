//! `reef serve`: a tank that runs in real time and is watched from browsers.

pub mod advice;
pub mod animals;
pub mod auth;
pub mod corals;
pub mod frame;
pub mod http;
pub mod inspect;
pub mod keeper;
pub mod lifecycle;
pub mod living;
pub mod maintenance;
pub mod pictures;
pub mod polyps;
pub mod runin;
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
use tokio::sync::{oneshot, watch};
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
    /// When a run-in ends; tests use days of a few steps.
    pub run_in_rule: runin::Rule,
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
            run_in_rule: runin::Rule::STANDARD,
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

    /// The gates on questions waiting for the simulation and on history reads, to fill them.
    pub fn gates(&self) -> (http::Gate, http::Gate) {
        (self.app.asking.clone(), self.app.reading.clone())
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
    let (app, router) = build_app(&sim, hello, store, clock, settings, questions).await.expect("the server starts");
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
) -> Result<(AppState, axum::Router), String> {
    // The thread publishes the world again when it starts, before it answers anything: once it
    // has answered, the fan-out begins at that frame and viewers see no step twice.
    let answered = sim.ask(Request::Inspect(Question::Cell { x: 0, y: 0 })).await;
    if !matches!(answered, Ok(Ok(_))) {
        return Err(format!(
            "the simulation stopped while the server started: {}",
            why_it_ended(&sim.finished()).await
        ));
    }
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
    Ok((app, router))
}

/// Why the simulation thread ended, once it has (waits a little for its record).
async fn why_it_ended(finished: &Finished) -> String {
    let _ = tokio::time::timeout(Duration::from_secs(10), finished.ended()).await;
    match finished.exit_save() {
        Err(e) => e,
        Ok(()) => "it ended on its own".into(),
    }
}

/// Longest wait for the simulation's exit save.
const SAVE_WAIT: Duration = Duration::from_secs(600);

/// Tells the simulation to stop and waits for its exit save.
async fn stop_simulation(sim: Arc<SimHandle>) -> Result<(), String> {
    let finished = sim.finished();
    // sets a flag: never waits, whatever the queue holds
    sim.stop();
    let ended = tokio::task::spawn_blocking({
        let finished = finished.clone();
        move || finished.wait(SAVE_WAIT)
    })
    .await
    .unwrap_or(false);
    if !ended {
        return Err(format!("the simulation did not stop within {SAVE_WAIT:?}"));
    }
    finished.exit_save().map_err(|e| format!("the exit save failed: {e}"))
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
    /// Tank days of the measurement log that are kept.
    pub keep_log_days: u64,
    pub catch_up_hours: u32,
    pub save_every_s: u32,
    pub behind_proxy: bool,
}

/// How long open connections get to finish once the server is told to stop.
const WEB_STOP_WAIT: Duration = Duration::from_secs(5);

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
        (Some(file), false) => Some(store::load_current(file).map_err(|e| store::load_error(file, &e))?),
        // without a tank the server starts all the same: one is made in the browser
        (None, _) => None,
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
    let listener = listener.into_std().map_err(|e| format!("cannot keep the listening socket: {e}"))?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|e| format!("cannot watch for SIGINT: {e}"))?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|e| format!("cannot watch for SIGTERM: {e}"))?;

    if let Some(world) = &first_world {
        let store = Store::open(&opts.data, opts.keep_copies)?;
        store.save_live(world).map_err(|e| {
            format!(
                "{e} (the data directory {} may now hold a partial start; look before starting again)",
                opts.data.display()
            )
        })?;
    }
    // The first signal asks the server to stop. Signals after it are caught and dropped: the
    // save is not to be cut short.
    let (stop_tx, stop) = watch::channel(false);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = interrupt.recv() => {}
                _ = terminate.recv() => {}
            }
            let _ = stop_tx.send(true);
        }
    });
    let settings = Settings {
        max_viewers: opts.max_viewers,
        key,
        behind_proxy: opts.behind_proxy,
        sim: SimOptions {
            threads: opts.threads,
            catch_up_hours: opts.catch_up_hours,
            save_every_s: opts.save_every_s,
            picture_gap: sim::PICTURE_GAP,
            // for the tests of a simulation that dies: the program's own tests set it
            panic_at_step: std::env::var("REEF_TEST_PANIC_AT_STEP").ok().and_then(|v| v.parse().ok()),
            run_in_rule: runin::Rule::STANDARD,
            solve_delay: std::time::Duration::ZERO,
        },
        stream: StreamOptions::default(),
    };
    let data = DataOptions { dir: opts.data, keep_copies: opts.keep_copies, keep_log_days: opts.keep_log_days };
    let questions = || http::QuestionLimit::new(http::QUESTIONS_PER_S, http::MAX_CLIENTS);
    run_rounds(listener, data, settings, sim::SystemClock, questions, stop, true).await
}

/// The data directory and what is kept in it.
#[derive(Clone, Debug)]
struct DataOptions {
    dir: PathBuf,
    keep_copies: usize,
    keep_log_days: u64,
}

/// A round's share of the listening socket. Once `closed` turns true it takes no connection
/// more: those that come in wait on the socket for the next round. The web server's own
/// shutdown signal is not enough for this, because it reaches the accepting loop through a task
/// of its own: a viewer that sent its next request at once on the answer to a life-cycle
/// operation could be taken by the ending round and then dropped unanswered.
struct RoundListener {
    inner: tokio::net::TcpListener,
    closed: watch::Receiver<bool>,
}

impl axum::serve::Listener for RoundListener {
    type Io = tokio::net::TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            // The closing is looked at first on every wake-up. A connection made after `closed`
            // turned true is therefore never taken, even if it is already waiting.
            tokio::select! {
                biased;
                _ = async { drop(self.closed.wait_for(|c| *c).await) } => std::future::pending::<()>().await,
                taken = self.inner.accept() => match taken {
                    Ok(taken) => return taken,
                    // as axum does for a plain listener: the socket is fine, the moment was not
                    Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
                },
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.inner.local_addr()
    }
}

/// Stops a round's web side: asks it to finish, and cuts it off after `WEB_STOP_WAIT`.
async fn end_web(
    stop: oneshot::Sender<()>,
    web: &mut JoinHandle<std::io::Result<()>>,
) -> Option<Result<std::io::Result<()>, tokio::task::JoinError>> {
    let _ = stop.send(());
    match tokio::time::timeout(WEB_STOP_WAIT, &mut *web).await {
        Ok(done) => Some(done),
        Err(_) => {
            // viewers that keep their connection open must not hold up what comes next
            web.abort();
            None
        }
    }
}

/// Serves on `listener` until `stop` turns true, in rounds. A round serves the tank of the data
/// directory, or says that there is none. When a key holder asks for an operation of the
/// tank's life cycle (`keeper::Op`), the round ends: the simulation is stopped and saved, the
/// operation is applied to the data directory (`keeper::apply`) and answered, and the next
/// round builds simulation, state and routes anew on the same socket. `announce` prints the
/// listening line and the clock's move of the first round, as `reef serve` does.
async fn run_rounds<C: sim::WallClock + Clone + Sync>(
    listener: std::net::TcpListener,
    data: DataOptions,
    settings: Settings,
    clock: C,
    questions: impl Fn() -> http::QuestionLimit,
    mut stop: watch::Receiver<bool>,
    mut announce: bool,
) -> Result<(), String> {
    use std::io::Write;
    listener.set_nonblocking(true).map_err(|e| format!("cannot use the listening socket: {e}"))?;
    let addr = listener.local_addr().map_err(|e| format!("cannot read the listening address: {e}"))?;
    let throttle = Arc::new(auth::Throttle::new(Arc::new(clock.clone())));
    let controls = if settings.key.is_some() { "on" } else { "off" };
    loop {
        if *stop.borrow() {
            return Ok(());
        }
        lifecycle::recover(&data.dir)?;
        let (ops, mut ops_rx) = keeper::Ops::new();
        let (over_tx, over) = watch::channel(false);
        // set before an operation is answered: what comes after the answer goes to the next round
        let (close_tx, closed) = watch::channel(false);
        let round_listener = listener
            .try_clone()
            .and_then(tokio::net::TcpListener::from_std)
            .map_err(|e| format!("cannot use the listening socket: {e}"))?;
        // `tap_io` changes nothing; through it, axum gives the handlers the peer's address
        let round_listener = axum::serve::ListenerExt::tap_io(RoundListener { inner: round_listener, closed }, |_| {});
        let keeper = |tank, living_cache| keeper::Keeper {
            key: settings.key.clone(),
            throttle: throttle.clone(),
            ops: ops.clone(),
            dir: data.dir.clone(),
            tank,
            living_cache,
            clock: Arc::new(clock.clone()),
            over: over.clone(),
        };
        let (web_stop, web_stopped) = oneshot::channel::<()>();
        let serve = |router: axum::Router| {
            tokio::spawn(async move {
                axum::serve(round_listener, router.into_make_service_with_connect_info::<SocketAddr>())
                    .with_graceful_shutdown(async {
                        let _ = web_stopped.await;
                    })
                    .await
            })
        };

        if !store::holds_tank(&data.dir) {
            let mut web = serve(keeper::no_tank_router(keeper(None, None)));
            if std::mem::take(&mut announce) {
                let mut out = std::io::stdout().lock();
                let _ = writeln!(out, "listening on http://{addr}, no aquarium yet, controls {controls}");
                let _ = out.flush();
            }
            let asked = tokio::select! {
                _ = stop.changed() => None,
                done = &mut web => return Err(format!("the web server ended: {done:?}")),
                asked = ops_rx.recv() => asked,
            };
            let again = asked.is_some();
            if let Some((op, reply)) = asked {
                let _ = close_tx.send(true);
                let _ = reply.send(keeper::apply(&data.dir, op, clock.now_unix_s()));
            }
            let _ = over_tx.send(true);
            end_web(web_stop, &mut web).await;
            if again {
                continue;
            }
            return Ok(());
        }

        let store = Store::open(&data.dir, data.keep_copies)?.with_keep_log_days(data.keep_log_days);
        let (world, note) = store.load_live()?;
        if let Some(note) = note {
            eprintln!("reef: {note}");
            // the simulation keeps the log from here on; this line is the first in it
            match reef_core::LogWriter::open(&store.log_dir()).and_then(|mut log| log.note(world.step, &note)) {
                Ok(()) => {}
                Err(e) => eprintln!("reef: cannot write that to the log: {e}"),
            }
        }
        if announce {
            report_clock_shift(&world, settings.sim.catch_up_hours);
        }
        let (day, step) = (world.step / reef_core::config::STEPS_PER_DAY, world.step);
        let (sim, hello) = spawn_sim(world, &store, clock.clone(), &settings);
        // a signal while the simulation starts up stops it all the same
        let built = tokio::select! {
            built = build_app(&sim, hello, &store, clock.clone(), settings.clone(), questions()) => Some(built),
            _ = stop.changed() => None,
        };
        let (app, router) = match built {
            Some(Ok(built)) => built,
            Some(Err(e)) => return Err(e),
            None => return stop_simulation(sim).await,
        };
        let router = router.merge(keeper::routes(keeper(
            Some((sim.clone(), store.clone())),
            Some(app.living_cache.clone()),
        )));
        let finished = sim.finished();
        let mut web = serve(router);
        if std::mem::take(&mut announce) {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "listening on http://{addr}, tank day {day}, step {step}, controls {controls}");
            let _ = out.flush();
        }

        let mut web_result = None;
        let mut died = false;
        let mut asked = None;
        tokio::select! {
            _ = stop.changed() => {}
            done = &mut web => web_result = Some(done),
            // a simulation that ends by itself (it panicked) ends the server: never serve a dead tank
            _ = finished.ended() => died = true,
            op = ops_rx.recv() => asked = op,
        }
        if let Some((op, reply)) = asked {
            // The simulation is stopped and saved first; then the files are changed.
            if let Err(e) = stop_simulation(sim.clone()).await {
                let _ = reply.send(Err((axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.clone())));
                let _ = over_tx.send(true);
                end_web(web_stop, &mut web).await;
                return Err(e);
            }
            let _ = close_tx.send(true);
            let _ = reply.send(keeper::apply(&data.dir, op, clock.now_unix_s()));
            let _ = over_tx.send(true);
            end_web(web_stop, &mut web).await;
            drop(app);
            continue;
        }
        let _ = over_tx.send(true);
        if web_result.is_none() {
            web_result = end_web(web_stop, &mut web).await;
        }
        drop(app);
        if died {
            return Err(format!("the simulation stopped unexpectedly: {}", why_it_ended(&finished).await));
        }
        stop_simulation(sim).await?;
        return match web_result {
            Some(Err(e)) => Err(format!("the web server failed: {e}")),
            Some(Ok(Err(e))) => Err(format!("the web server failed: {e}")),
            _ => Ok(()),
        };
    }
}

/// A server for a test that runs in rounds as `reef serve` does, on a free port of 127.0.0.1,
/// with its own data directory and a clock that moves only when told to.
pub struct RoundsServer {
    pub addr: SocketAddr,
    pub data_dir: PathBuf,
    pub clock: TestClock,
    stop: watch::Sender<bool>,
    task: JoinHandle<Result<(), String>>,
}

impl RoundsServer {
    /// Stops the server, removes its data directory, and says how it ended.
    pub async fn shutdown(self) -> Result<(), String> {
        let _ = self.stop.send(true);
        let ended = self.task.await.expect("the server's task ends");
        let _ = std::fs::remove_dir_all(&self.data_dir);
        ended
    }
}

/// Starts a server in rounds for a test, on `world` or without a tank.
pub async fn start_rounds_for_test(world: Option<World>, opts: TestOptions) -> RoundsServer {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let data_dir = std::env::temp_dir().join(format!(
        "reef-rounds-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&data_dir);
    let mut start_s = 0;
    if let Some(world) = &world {
        // set for live running already, so that the tests see the tank as they made it
        lifecycle::install(&data_dir, world, None, true).expect("the tank can be put there");
        start_s = world.clock.start_unix_s + world.step as i64 * DT_S as i64;
    } else {
        std::fs::create_dir_all(&data_dir).expect("the data directory can be made");
    }
    let clock = TestClock::new(start_s);
    let settings = Settings {
        max_viewers: opts.max_viewers,
        key: opts.key.clone(),
        behind_proxy: opts.behind_proxy,
        sim: SimOptions {
            threads: 2,
            catch_up_hours: 48,
            save_every_s: opts.save_every_s,
            picture_gap: sim::PICTURE_GAP,
            panic_at_step: None,
            run_in_rule: opts.run_in_rule,
            solve_delay: std::time::Duration::ZERO,
        },
        stream: StreamOptions { broadcast_capacity: opts.broadcast_capacity, send_timeout: opts.send_timeout },
    };
    let listener = std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("a free port");
    let addr = listener.local_addr().expect("the listener has an address");
    let (stop, stopped) = watch::channel(false);
    let data = DataOptions { dir: data_dir.clone(), keep_copies: 10, keep_log_days: store::KEEP_LOG_DAYS };
    let per_s = opts.questions_per_s;
    let task = tokio::spawn({
        let clock = clock.clone();
        async move {
            let questions = move || http::QuestionLimit::new(per_s, http::MAX_CLIENTS);
            run_rounds(listener, data, settings, clock, questions, stopped, false).await
        }
    });
    RoundsServer { addr, data_dir, clock, stop, task }
}

/// Says on standard error how the simulation will move the tank's clock at this start, if it
/// moves it at all (`sim::clock_shift`); the simulation logs the same.
fn report_clock_shift(world: &World, catch_up_hours: u32) {
    use self::sim::WallClock;
    let lag = sim::SystemClock.now_unix_s() - (world.clock.start_unix_s + world.step as i64 * DT_S as i64);
    let shift = sim::clock_shift(lag, catch_up_hours);
    let hours_left = (lag - shift) as f64 / 3600.0;
    let days = |s: i64| s as f64 / 86400.0;
    if shift < 0 && lag - shift < 0 {
        eprintln!(
            "reef: the tank's clock is {:.2} days ahead of real time (it was run ahead offline); \
             it is moved back {} whole days and waits the {} s it is still ahead",
            days(-lag),
            -shift / 86400,
            shift - lag
        );
    } else if shift < 0 {
        eprintln!(
            "reef: the tank's clock is {:.2} days ahead of real time (it was run ahead offline); \
             it is moved back {} whole days and catches up the {hours_left:.1} hours left",
            days(-lag),
            -shift / 86400
        );
    } else if shift > 0 {
        eprintln!(
            "reef: the tank is {:.2} days behind real time; its clock is moved on {} whole days \
             and it catches up the {hours_left:.1} hours left",
            days(lag),
            shift / 86400
        );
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
        sim: SimOptions {
            threads: 2,
            catch_up_hours: 48,
            save_every_s: opts.save_every_s,
            picture_gap: sim::PICTURE_GAP,
            panic_at_step: None,
            run_in_rule: opts.run_in_rule,
            solve_delay: std::time::Duration::ZERO,
        },
        stream: StreamOptions { broadcast_capacity: opts.broadcast_capacity, send_timeout: opts.send_timeout },
    };
    let question_clock = Arc::new(http::ManualInstants::new());
    let questions = http::QuestionLimit::with_manual_clock(opts.questions_per_s, question_clock.clone());
    let (sim, app, router) = assemble(world, &store, clock.clone(), settings, questions).await;
    // The page tries a typed key on the list of copies (`GET api/restore`), which the keeper's
    // routes answer in the program; this server has no rounds and keeps no copies, and answers
    // the key's holder with an empty list.
    let router = {
        let held = Arc::new((opts.key.clone(), auth::Throttle::new(Arc::new(clock.clone()))));
        router.route(
            "/api/restore",
            axum::routing::get(move |headers: axum::http::HeaderMap| {
                let held = held.clone();
                async move {
                    match http::check_key(held.0.as_ref(), &held.1, &headers) {
                        Ok(()) => axum::response::IntoResponse::into_response(axum::Json(
                            serde_json::json!({ "copies": [], "archive": [] }),
                        )),
                        Err(refused) => refused,
                    }
                }
            }),
        )
    };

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
    use axum::serve::Listener;

    use super::*;

    fn shared_socket() -> (std::net::TcpListener, SocketAddr) {
        let socket = std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        socket.set_nonblocking(true).unwrap();
        let addr = socket.local_addr().unwrap();
        (socket, addr)
    }

    fn round_listener(socket: &std::net::TcpListener, closed: watch::Receiver<bool>) -> RoundListener {
        RoundListener { inner: tokio::net::TcpListener::from_std(socket.try_clone().unwrap()).unwrap(), closed }
    }

    #[tokio::test]
    async fn a_round_takes_connections_until_it_is_closed() {
        let (socket, addr) = shared_socket();
        let (_close, closed) = watch::channel(false);
        let mut round = round_listener(&socket, closed);
        let _client = tokio::net::TcpStream::connect(addr).await.unwrap();
        let taken = tokio::time::timeout(Duration::from_secs(5), round.accept()).await;
        assert!(taken.is_ok(), "an open round takes the connection");
    }

    #[tokio::test]
    async fn a_connection_after_the_closing_waits_for_the_next_round() {
        let (socket, addr) = shared_socket();
        let (close, closed) = watch::channel(false);
        let mut old = round_listener(&socket, closed);
        // the old round is already waiting for a connection when it is closed
        let waiting = tokio::spawn(async move { old.accept().await.1 });
        tokio::task::yield_now().await;
        close.send(true).unwrap();
        let client = tokio::net::TcpStream::connect(addr).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!waiting.is_finished(), "the closed round took a connection");
        let (_next_close, next_closed) = watch::channel(false);
        let mut next = round_listener(&socket, next_closed);
        let (_, from) =
            tokio::time::timeout(Duration::from_secs(5), next.accept()).await.expect("the next round takes it");
        assert_eq!(from, client.local_addr().unwrap());
        waiting.abort();
    }
}
