//! The simulation thread: it alone owns the world.
//!
//! The web side reaches it only through [`SimHandle`]: requests go into one bounded queue and
//! are carried out between steps, and the state after each step is published as a [`Frame`].
//! Nothing here ever waits for the web side.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reef_core::config::{DT_S, STEPS_PER_DAY};
use reef_core::{Command, Event, LogWriter, World};
use serde_json::{Value, json};
use tokio::sync::{oneshot, watch};

use reef_core::fields::Field;

use super::frame::{Frame, Mode};
use super::inspect::{self, InspectError, Known, Question};
use super::lifecycle::{RunInState, read_server_json, write_server_json};
use super::maintenance::{self, FastForwardPlan, Saved};
use super::pictures::{TAG_KINDS, TAG_SHAPES};
use super::runin::{DayMean, Rule, Verdict, day_ended};
use super::store::Store;

/// Requests waiting for the thread; more are answered `Busy` at once.
const QUEUE: usize = 64;
pub const MAX_FAST_FORWARD_DAYS: u32 = 3650;
/// Least time between frames while catching up or fast forwarding.
const FRAME_GAP: Duration = Duration::from_millis(500);
/// Least time between frames that carry pictures while catching up or fast forwarding.
pub const PICTURE_GAP: Duration = Duration::from_secs(5);
/// Longest wait between looks at the clock.
const MAX_WAIT: Duration = Duration::from_secs(1);
const STEP_S: i64 = DT_S as i64;
const DAY_S: i64 = 86400;
/// A tank ahead of the clock by at most this many seconds waits for it; further ahead, it was
/// run ahead offline and its clock is moved back by whole days (see `clock_shift`).
pub const AHEAD_TOLERANCE_S: i64 = 600;
/// The record that the equipment was set for live running, beside the live file.
const ADOPTED: &str = "server.json";

/// Where the time comes from: the real clock, or a test's.
pub trait WallClock: Send + 'static {
    fn now_unix_s(&self) -> i64;

    /// How long to wait before looking again for the moment `due_unix_s`. A clock that does not
    /// run by itself is looked at often.
    fn wait_for(&self, _due_unix_s: i64) -> Duration {
        Duration::from_millis(20)
    }
}

#[derive(Clone)]
pub struct SystemClock;

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

impl WallClock for SystemClock {
    fn now_unix_s(&self) -> i64 {
        since_epoch().as_secs() as i64
    }

    fn wait_for(&self, due_unix_s: i64) -> Duration {
        Duration::from_secs(due_unix_s.max(0) as u64).saturating_sub(since_epoch()).min(MAX_WAIT)
    }
}

/// A clock that moves only when told to; clones share the time.
#[derive(Clone, Debug, Default)]
pub struct TestClock(Arc<AtomicI64>);

impl TestClock {
    pub fn new(unix_s: i64) -> TestClock {
        TestClock(Arc::new(AtomicI64::new(unix_s)))
    }

    pub fn advance(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }

    pub fn set(&self, unix_s: i64) {
        self.0.store(unix_s, Ordering::SeqCst);
    }
}

impl WallClock for TestClock {
    fn now_unix_s(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Debug)]
pub enum Request {
    Command(Command),
    /// Whole tank days, 1 to 3650.
    FastForward {
        days: u32,
        /// The keeper's choices of feeding and water change.
        plan: FastForwardPlan,
    },
    Rollback {
        day: u64,
    },
    Inspect(Question),
    /// Write the live file now.
    Save,
    /// After a failed run-in: go live with the tank as it is.
    GoLive,
    Shutdown,
}

/// Why a request was not carried out.
#[derive(Clone, Debug, PartialEq)]
pub enum ReplyError {
    /// The queue is full.
    Busy,
    NotFound(String),
    BadRequest(String),
    /// A fast forward is running, or one was asked for while one runs.
    Conflict(String),
    Failed(String),
}

impl std::fmt::Display for ReplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplyError::Busy => write!(f, "busy"),
            ReplyError::NotFound(m) | ReplyError::BadRequest(m) | ReplyError::Conflict(m) | ReplyError::Failed(m) => {
                write!(f, "{m}")
            }
        }
    }
}

pub type Reply = Result<Value, ReplyError>;

type Msg = (Request, oneshot::Sender<Reply>);

#[derive(Clone, Debug)]
pub struct SimOptions {
    /// Worker threads for stepping; 0 for one per core.
    pub threads: usize,
    /// Outages up to this long are caught up step by step; longer ones move the clock by whole
    /// days and catch up the rest, which is less than a day.
    pub catch_up_hours: u32,
    /// Seconds between saves of the live file.
    pub save_every_s: u32,
    /// Least time between frames that carry pictures outside live pacing; `PICTURE_GAP`.
    pub picture_gap: Duration,
    /// For tests only: the thread panics when the tank is about to step from this step.
    pub panic_at_step: Option<u64>,
    /// When a run-in ends (`runin::Rule::STANDARD`; tests use short days).
    pub run_in_rule: Rule,
    /// For tests only: the solve of the day's water beside the tank waits this long first.
    pub solve_delay: Duration,
}

/// The web side's end: requests in, frames out.
pub struct SimHandle {
    requests: SyncSender<Msg>,
    frames: watch::Receiver<Arc<Frame>>,
    thread: JoinHandle<()>,
    finished: Finished,
    /// Set by `stop`; the thread looks at it wherever it looks at its queue.
    stop: Arc<AtomicBool>,
}

/// Set once the simulation thread has ended, after its last save, also when it panicked, and
/// holds how the exit save went. Clones share it; it outlives the handle.
#[derive(Clone, Debug)]
pub struct Finished {
    done: Arc<(Mutex<bool>, Condvar)>,
    /// The same, for those who await it.
    ended: Arc<watch::Sender<bool>>,
    /// How the exit save went; `None` until the thread has recorded it.
    exit: Arc<Mutex<Option<Result<(), String>>>>,
}

impl Default for Finished {
    fn default() -> Finished {
        Finished { done: Arc::default(), ended: Arc::new(watch::channel(false).0), exit: Arc::default() }
    }
}

impl Finished {
    /// How the thread's exit save went. After a panic, or if the thread ended without saving,
    /// an error saying so. Meaningful once `wait` has returned true.
    pub fn exit_save(&self) -> Result<(), String> {
        let exit = self.exit.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        exit.clone().unwrap_or_else(|| Err("the simulation thread ended without its exit save".to_string()))
    }

    /// Records the outcome of the exit save: `None` for a save that went well.
    fn record_exit(&self, failure: Option<String>) {
        let mut exit = self.exit.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *exit = Some(failure.map_or(Ok(()), Err));
    }

    /// Returns once the thread has ended.
    pub async fn ended(&self) {
        let mut ended = self.ended.subscribe();
        // the sender lives as long as `self`
        let _ = ended.wait_for(|ended| *ended).await;
    }

    /// Waits at most `timeout` for the thread to end; whether it has.
    pub fn wait(&self, timeout: Duration) -> bool {
        let (done, ended) = &*self.done;
        let done = done.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (done, _) =
            ended.wait_timeout_while(done, timeout, |done| !*done).unwrap_or_else(|poisoned| poisoned.into_inner());
        *done
    }

    fn set(&self) {
        let (done, ended) = &*self.done;
        *done.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        ended.notify_all();
        self.ended.send_replace(true);
    }
}

/// Sets `Finished` when dropped: at the end of the thread, however it ends.
struct SetOnDrop(Finished);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

impl SimHandle {
    /// Queues a request. Never waits: a full queue is answered `Busy` at once.
    pub fn ask(&self, request: Request) -> oneshot::Receiver<Reply> {
        let (tx, rx) = oneshot::channel();
        match self.requests.try_send((request, tx)) {
            Ok(()) => {}
            Err(TrySendError::Full((_, tx))) => {
                let _ = tx.send(Err(ReplyError::Busy));
            }
            Err(TrySendError::Disconnected((_, tx))) => {
                let _ = tx.send(Err(ReplyError::Failed("the simulation has stopped".into())));
            }
        }
        rx
    }

    /// Asks the thread to save and end, as `Request::Shutdown` does, but without the queue: it
    /// never blocks or fails, whatever the queue holds and however many handles there are. The
    /// thread sees it between steps, and within a second when it is waiting for the next one.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// The flag set when the thread has ended.
    pub fn finished(&self) -> Finished {
        self.finished.clone()
    }

    /// The latest frame, and every one after it.
    pub fn frames(&self) -> watch::Receiver<Arc<Frame>> {
        self.frames.clone()
    }

    /// Waits for the thread to end. Without a `Shutdown` before, closing the queue ends it:
    /// it saves and stops. A panic on the thread is passed on.
    pub fn join(self) {
        let SimHandle { requests, frames, thread, .. } = self;
        drop(requests);
        drop(frames);
        if let Err(panic) = thread.join() {
            std::panic::resume_unwind(panic);
        }
    }
}

/// How far to move a tank's clock, in seconds, when it is `lag` seconds behind real time
/// (negative: ahead), so that the time of day never jumps:
/// - ahead by at most `AHEAD_TOLERANCE_S`: nothing; the tank waits for the clock;
/// - ahead by more: the tank was run ahead offline; back by the fewest whole days that bring
///   it to at most `AHEAD_TOLERANCE_S` ahead: then it is between that far ahead (it waits) and
///   less than a day less that behind (it catches up);
/// - behind by at most `catch_up_hours`: nothing; it is caught up step by step;
/// - behind by more: forward by whole days; the rest, less than a day, is caught up.
pub fn clock_shift(lag: i64, catch_up_hours: u32) -> i64 {
    if lag < -AHEAD_TOLERANCE_S {
        let beyond = -lag - AHEAD_TOLERANCE_S;
        -((beyond + DAY_S - 1) / DAY_S * DAY_S)
    } else if lag <= catch_up_hours as i64 * 3600 {
        0
    } else {
        lag / DAY_S * DAY_S
    }
}

/// Starts the simulation thread on `world`, which was loaded from `store`.
pub fn spawn(world: World, store: Store, clock: impl WallClock, opts: SimOptions) -> SimHandle {
    spawn_on(world, store, clock, opts, mpsc::sync_channel(QUEUE))
}

/// `spawn` with the request queue given, which may already hold requests.
fn spawn_on(
    world: World,
    store: Store,
    clock: impl WallClock,
    opts: SimOptions,
    (requests, queue): (SyncSender<Msg>, Receiver<Msg>),
) -> SimHandle {
    // a tank in its run-in never shows as live, not even in its first frame
    let first_mode = match read_server_json(store.dir()).run_in {
        Some(state) => run_in_mode(&opts.run_in_rule, &state, world.step, (f64::NAN, f64::NAN)),
        None => Mode::Live,
    };
    let first = Arc::new(Frame::of(&world, None, first_mode, Vec::new()));
    let (frames_tx, frames) = watch::channel(first.clone());
    let finished = Finished::default();
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let on_end = SetOnDrop(finished.clone());
    let exit = finished.clone();
    let panicked = finished.clone();
    let thread = std::thread::Builder::new()
        .name("reef-sim".into())
        .spawn(move || {
            let _on_end = on_end;
            let run = std::panic::AssertUnwindSafe(move || {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(opts.threads)
                    .thread_name(|i| format!("reef-sim-{i}"))
                    .build()
                    .expect("cannot start the simulation's worker threads");
                pool.install(move || {
                    Sim::new(world, store, clock, opts, queue, frames_tx, first, thread_stop, exit).run()
                });
            });
            // A panic is recorded as the outcome of the exit save, which never came, and passed on.
            if let Err(panic) = std::panic::catch_unwind(run) {
                let what = panic
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "no message".into());
                panicked.record_exit(Some(format!("the simulation thread panicked: {what}")));
                std::panic::resume_unwind(panic);
            }
        })
        .expect("cannot start the simulation thread");
    SimHandle { requests, frames, thread, finished, stop }
}

enum Flow {
    Go,
    Stop,
}

/// How a run-in's loop ended.
enum RunInEnd {
    RunIn,
    Failed(RunInState),
    Stop,
}

/// The day a run-in is in at `step` (1 is the first), at most the rule's last.
fn run_in_day(rule: &Rule, state: &RunInState, step: u64) -> u32 {
    let day = step.saturating_sub(state.started_step) / rule.steps_per_day.max(1) + 1;
    day.min(rule.max_days as u64) as u32
}

/// The mode frames carry during a run-in; `means` are the last ended day's.
fn run_in_mode(rule: &Rule, state: &RunInState, step: u64, means: (f64, f64)) -> Mode {
    Mode::RunIn {
        day: run_in_day(rule, state, step),
        min_days: rule.min_days,
        max_days: rule.max_days,
        tan: means.0,
        no2: means.1,
        clear_days: state.clear_days,
        need_clear_days: rule.need_clear_days,
        failed: state.failed,
        brown: state.brown,
        brown_peak: state.brown_peak,
        bloom_fall: rule.bloom_fall,
    }
}

struct Sim<C: WallClock> {
    world: World,
    store: Store,
    clock: C,
    opts: SimOptions,
    requests: Receiver<Msg>,
    /// Set through `SimHandle::stop`.
    stop: Arc<AtomicBool>,
    /// Where the outcome of the exit save is recorded.
    exit: Finished,
    frames: watch::Sender<Arc<Frame>>,
    last_frame: Arc<Frame>,
    /// The last frame whose pictures were decided (not held back by the pacing): what viewers
    /// hold, and what the next frame with pictures is built against.
    picture_base: Arc<Frame>,
    last_sent: Instant,
    /// When a frame last carried pictures.
    last_pictures: Instant,
    /// A frame was published outside live pacing since: the next frame on pace carries the
    /// current pictures.
    pictures_owed: bool,
    /// Replies to accepted commands, sent once the live file holding them is written.
    command_replies: Vec<(oneshot::Sender<Reply>, Reply)>,
    /// Events since the last frame.
    frame_events: Vec<Event>,
    /// Events that did not come from the world's own list, logged with the next step.
    extra_events: Vec<Event>,
    log: Option<LogWriter>,
    /// The last failure to write the log since the last save.
    log_failure: Option<String>,
    storage_error: Option<String>,
    last_save: Instant,
    /// The world changed since the live file was written.
    dirty: bool,
    /// The tank day of the last copy, and whether its copy is still to be written.
    copy_day: u64,
    copy_pending: bool,
    /// `server.json` is still to be written.
    adoption_pending: bool,
    /// After an outage: the step at which it is caught up, and the note to log then.
    catch_up: Option<(u64, String)>,
    /// What the species questions were last judged by (`Known`), and when it was made.
    known: Option<Kept>,
    /// The day's solve of the water running on its own thread (`World::flow_job`).
    solving: Option<Solving>,
    /// The tank as the day began, held while the day's water is solved: its copy is written
    /// once the solve is in, as a save of it would otherwise solve it again.
    held_copy: Option<Box<World>>,
}

/// A solve of the day's water on its own thread: the step its field applies at, when it
/// started, and the thread.
struct Solving {
    apply_at: u64,
    started: Instant,
    thread: JoinHandle<(reef_core::current::Current, reef_core::hydro::Report)>,
}

/// A `Known` and what it was made of: the tank day, the shapes and kinds pictures of the
/// frame then (held, so that their allocations stay theirs), and the lamp's settings.
struct Kept {
    day: u64,
    shapes: Arc<Vec<u8>>,
    kinds: Arc<Vec<u8>>,
    lamp: (reef_core::light::Lamp, Vec<f64>, reef_core::light::Schedule),
    known: Known,
}

impl<C: WallClock> Sim<C> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        world: World,
        store: Store,
        clock: C,
        opts: SimOptions,
        requests: Receiver<Msg>,
        frames: watch::Sender<Arc<Frame>>,
        last_frame: Arc<Frame>,
        stop: Arc<AtomicBool>,
        exit: Finished,
    ) -> Sim<C> {
        let (log, log_failure) = match LogWriter::open(&store.log_dir()) {
            Ok(log) => (Some(log), None),
            Err(e) => (None, Some(format!("cannot open the log in {}: {e}", store.log_dir().display()))),
        };
        let copy_day = world.step / STEPS_PER_DAY;
        Sim {
            world,
            store,
            clock,
            opts,
            requests,
            stop,
            exit,
            frames,
            picture_base: last_frame.clone(),
            last_frame,
            last_sent: Instant::now(),
            last_pictures: Instant::now(),
            pictures_owed: false,
            command_replies: Vec::new(),
            frame_events: Vec::new(),
            extra_events: Vec::new(),
            log,
            storage_error: log_failure.clone(),
            log_failure,
            last_save: Instant::now(),
            dirty: false,
            copy_day,
            copy_pending: false,
            adoption_pending: false,
            catch_up: None,
            known: None,
            solving: None,
            held_copy: None,
        }
    }

    fn run(mut self) {
        // Steps after the last save are run again, and logged again: mark where that starts.
        self.note(&format!("resumed at step {}", self.world.step));
        // A new tank runs in first; one whose run-in failed stands still until told otherwise.
        if let Some(state) = read_server_json(self.store.dir()).run_in {
            let ended = if state.failed { RunInEnd::Failed(state) } else { self.run_in(state) };
            let flow = match ended {
                RunInEnd::RunIn => Flow::Go,
                RunInEnd::Failed(state) => self.failed_run_in(state),
                RunInEnd::Stop => Flow::Stop,
            };
            if let Flow::Stop = flow {
                return;
            }
        }
        // The clock is moved first and saved at once, with the adoption if that is still to
        // come: a start that is cut short and repeated decides the same way.
        self.anchor();
        self.adopt();
        if self.dirty {
            self.save_now();
        }
        self.publish(Mode::Live, true);
        loop {
            if self.stop.load(Ordering::SeqCst) {
                self.closed();
                return;
            }
            // The clock jumped while running, as after the machine slept: anchor again.
            if self.needs_shift() {
                self.anchor();
            }
            if self.due() {
                // Requests first, but at most a queue's worth before each step, so that a
                // stream of them cannot hold the tank back.
                if let Flow::Stop = self.batch(None) {
                    return;
                }
                // a fast forward or a rollback may have moved the tank
                if self.due() && !self.needs_shift() {
                    self.live_step();
                }
            } else {
                // a solve of the day's water that finished while the tank waited
                let before = self.storage_error.clone();
                self.tend_flow(false);
                if self.storage_error != before {
                    self.publish(Mode::Live, false);
                }
                self.save_if_due();
                let wait = self.clock.wait_for(self.tank_time() + STEP_S).min(MAX_WAIT);
                let flow = match self.requests.recv_timeout(wait) {
                    // with whatever came along with it
                    Ok(msg) => self.batch(Some(msg)),
                    Err(RecvTimeoutError::Timeout) => Flow::Go,
                    Err(RecvTimeoutError::Disconnected) => self.closed(),
                };
                if let Flow::Stop = flow {
                    return;
                }
            }
        }
    }

    /// Handles `first`, if given, and the requests waiting after it, at most a queue's worth in
    /// all; then writes the live file once for the commands among them and answers those.
    fn batch(&mut self, first: Option<Msg>) -> Flow {
        let mut next = first;
        for _ in 0..QUEUE {
            let msg = match next.take() {
                Some(msg) => msg,
                None => match self.requests.try_recv() {
                    Ok(msg) => msg,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return self.closed(),
                },
            };
            if let Flow::Stop = self.handle(msg) {
                return Flow::Stop;
            }
        }
        self.save_commands();
        Flow::Go
    }

    /// Writes the live file for the accepted commands not yet saved, once, and answers them.
    /// A failed save shows in the frames, as any; the answers say only whether the live file
    /// was written (`"saved"`). The commands stay applied either way.
    ///
    /// While the day's water is solved beside the tank the save waits for the solve (a save
    /// now would solve it again on this thread, and the tank would stand still meanwhile): the
    /// commands stay applied and are answered once it is in (`tend_flow`).
    fn save_commands(&mut self) {
        if !self.command_replies.is_empty() && !self.solve_running() {
            let (written, _) = self.save_all();
            self.answer_commands(written);
        }
    }

    /// Answers the accepted commands, saying whether the live file now holds them.
    fn answer_commands(&mut self, saved: bool) {
        for (reply, mut answer) in self.command_replies.drain(..) {
            if let Ok(Value::Object(fields)) = &mut answer {
                fields.insert("saved".into(), Value::Bool(saved));
            }
            // The asker may have gone; that is no concern of the simulation.
            let _ = reply.send(answer);
        }
    }

    /// How far the tank is behind the clock, in seconds; negative when it is ahead.
    fn lag(&self) -> i64 {
        self.clock.now_unix_s() - self.tank_time()
    }

    /// How far anchoring moves the clock for `lag`; see `clock_shift`.
    fn shift_for(&self, lag: i64) -> i64 {
        clock_shift(lag, self.opts.catch_up_hours)
    }

    /// Whether the clock jumped while running so far that anchoring would move it, as after the
    /// machine slept or the clock was set back by more than `AHEAD_TOLERANCE_S`.
    fn needs_shift(&self) -> bool {
        self.shift_for(self.lag()) != 0
    }

    /// Tank time of the current step.
    fn tank_time(&self) -> i64 {
        self.world.clock.start_unix_s + self.world.step as i64 * STEP_S
    }

    /// Whether the next step's ten seconds have passed.
    fn due(&self) -> bool {
        self.tank_time() + STEP_S <= self.clock.now_unix_s()
    }

    fn adoption_path(&self) -> PathBuf {
        let log = self.store.log_dir();
        log.parent().map_or_else(|| PathBuf::from(ADOPTED), |dir| dir.join(ADOPTED))
    }

    /// Sets the equipment for live running, once per data directory.
    fn adopt(&mut self) {
        let adopted = std::fs::read_to_string(self.adoption_path())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|v| v["adopted"] == true);
        if adopted {
            return;
        }
        // The commands land in the world's events and are logged with the next step.
        let applied = maintenance::adopt_for_live(&mut self.world);
        self.note(&format!("set for live running: {} equipment settings changed", applied.len()));
        self.dirty = true;
        self.adoption_pending = true;
        // The record is written only after the live file holds the change.
        self.save_now();
    }

    fn write_adoption(&self) -> Result<(), String> {
        let mut record = read_server_json(self.store.dir());
        record.adopted = true;
        write_server_json(self.store.dir(), &record)
    }

    /// Writes the run-in's state (`None`: it is over) into `server.json`.
    fn write_run_in(&mut self, state: Option<RunInState>) {
        let mut record = read_server_json(self.store.dir());
        record.run_in = state;
        if let Err(e) = write_server_json(self.store.dir(), &record) {
            self.storage_error = Some(e);
        }
    }

    /// The open water's ammonia and nitrite now, mol/m³.
    fn tan_no2(&self) -> (f64, f64) {
        let conc = self.world.held_water().conc;
        (conc[Field::Tan as usize], conc[Field::No2 as usize])
    }

    /// Runs the tank's run-in from `state` as fast as possible: ghost feeding, a tenth of the
    /// water changed weekly (`maintenance::run_in_rules`), until the rule says it is run in or
    /// has failed (`runin::day_ended`, at the end of each of its days). As in a fast forward,
    /// every file written meanwhile holds the equipment as it was and a clock moved back by the
    /// time run so far, only whole days are kept when it is stopped, and other requests than
    /// questions are refused. `server.json` holds the state after every day, so a restart goes
    /// on from the last whole day.
    fn run_in(&mut self, mut state: RunInState) -> RunInEnd {
        let rule = self.opts.run_in_rule;
        let per_day = rule.steps_per_day.max(1);
        self.save_now();
        let mut whole = self.world.clone();
        let saved = maintenance::run_in_rules(&mut self.world);
        let from_step = self.world.step;
        self.note(&format!("run-in under way at its day {}", run_in_day(&rule, &state, from_step)));
        let mut means = (f64::NAN, f64::NAN);
        let mut mean = DayMean::new();
        let mut done = 0u64;
        let mut whole_done = 0u64;
        let mut verdict = Verdict::GoOn;
        self.publish(run_in_mode(&rule, &state, self.world.step, means), false);
        // Set when the thread is to stop: the asker to answer, if any.
        let mut stop: Option<Option<oneshot::Sender<Reply>>> = None;
        while verdict == Verdict::GoOn {
            stop = self.requests_while_busy("the run-in is under way");
            if stop.is_some() {
                break;
            }
            maintenance::before_step(&mut self.world, &FastForwardPlan::default());
            self.step_once();
            done += 1;
            let (tan, no2) = self.tan_no2();
            mean.add(tan, no2);
            let run = self.world.step - state.started_step;
            if run.is_multiple_of(per_day) {
                means = mean.take();
                let brown = self.world.face_film_mg_m2(reef_core::strain::Pigment::Brown);
                verdict = day_ended(&rule, &mut state, (run / per_day) as u32, means.0, means.1, brown);
                whole_done = done;
                whole = self.checkpoint_back(&saved, done as i64 * STEP_S);
                // the state after the files: a kill between the two repeats the day's verdict
                // from the same tank
                self.write_run_in(Some(state.clone()));
            }
            if self.last_sent.elapsed() >= FRAME_GAP {
                self.publish(run_in_mode(&rule, &state, self.world.step, means), false);
            }
        }
        if stop.is_none() {
            maintenance::restore(&mut self.world, saved);
            self.world.shift_clock(-(done as i64) * STEP_S);
            let day = run_in_day(&rule, &state, self.world.step.saturating_sub(1));
            if verdict == Verdict::RunIn {
                self.note(&format!("run in on day {day}"));
                self.write_run_in(None);
            } else {
                self.note(&format!("the run-in did not finish by day {day}"));
                self.write_run_in(Some(state.clone()));
            }
        } else {
            // Only whole days are kept, as in a fast forward.
            if done > whole_done {
                whole.drain_events();
                self.note(&format!(
                    "run-in stopped; the log's rows of steps {} to {} are void",
                    from_step + whole_done,
                    from_step + done - 1
                ));
            }
            self.world = whole;
            self.solving = None;
            self.held_copy = None;
        }
        self.copy_day = self.world.step / STEPS_PER_DAY;
        self.copy_pending = true;
        let failure = self.save_now();
        match stop {
            None if verdict == Verdict::RunIn => RunInEnd::RunIn,
            None => RunInEnd::Failed(state),
            Some(reply) => {
                self.exit.record_exit(failure.clone());
                if let Some(reply) = reply {
                    let _ = reply.send(match failure {
                        None => Ok(json!({ "step": self.world.step })),
                        Some(e) => Err(ReplyError::Failed(e)),
                    });
                }
                RunInEnd::Stop
            }
        }
    }

    /// After a failed run-in the tank stands still: frames say so, questions are answered, and
    /// `GoLive` lets it go live as it is. Everything else is refused.
    fn failed_run_in(&mut self, state: RunInState) -> Flow {
        let rule = self.opts.run_in_rule;
        let mode = run_in_mode(&rule, &state, self.world.step.saturating_sub(1), self.tan_no2());
        self.note("the run-in did not finish; the tank stands still");
        self.publish(mode, true);
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return self.closed();
            }
            match self.requests.recv_timeout(FRAME_GAP) {
                Ok((Request::Inspect(q), reply)) => {
                    let _ = reply.send(self.inspect(&q, true));
                }
                Ok((Request::Save, reply)) => {
                    let _ = reply.send(match self.save_now() {
                        None => Ok(json!({ "step": self.world.step })),
                        Some(e) => Err(ReplyError::Failed(e)),
                    });
                }
                Ok((Request::GoLive, reply)) => {
                    self.write_run_in(None);
                    self.note("live after a run-in that did not finish, as the key holder asked");
                    let _ = reply.send(Ok(json!({ "step": self.world.step })));
                    return Flow::Go;
                }
                Ok((Request::Shutdown, reply)) => {
                    let _ = reply.send(self.shutdown());
                    return Flow::Stop;
                }
                Ok((_, reply)) => {
                    let _ = reply.send(Err(ReplyError::Conflict("the run-in did not finish".into())));
                }
                Err(RecvTimeoutError::Timeout) => self.publish(mode, false),
                Err(RecvTimeoutError::Disconnected) => return self.closed(),
            }
        }
    }

    /// While a fast forward or a run-in runs: answers the questions waiting, at most a queue's
    /// worth, and refuses everything else with `busy`. `Some` when the thread is to stop, with
    /// the asker to answer, if any.
    fn requests_while_busy(&mut self, busy: &str) -> Option<Option<oneshot::Sender<Reply>>> {
        if self.stop.load(Ordering::SeqCst) {
            return Some(None);
        }
        for _ in 0..QUEUE {
            match self.requests.try_recv() {
                Ok((Request::Inspect(q), reply)) => {
                    let _ = reply.send(self.inspect(&q, true));
                }
                Ok((Request::Shutdown, reply)) => return Some(Some(reply)),
                Ok((_, reply)) => {
                    let _ = reply.send(Err(ReplyError::Conflict(busy.into())));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Some(None),
            }
        }
        None
    }

    /// Ties tank time to the clock after a start, a rollback, a fast forward or a jump of the
    /// clock, by `clock_shift`: the clock moves by whole days, so the time of day never jumps,
    /// and what is left is caught up step by step. A tank a little ahead waits.
    fn anchor(&mut self) {
        self.catch_up = None;
        let mut lag = self.lag();
        let shift = self.shift_for(lag);
        if shift != 0 {
            self.world.shift_clock(shift);
            self.dirty = true;
            let why = if lag < 0 { format!("{} s ahead of the clock", -lag) } else { format!("resumed after {lag} s") };
            self.note(&format!("{why}; clock moved by {} days", shift / DAY_S));
            lag = self.lag();
        }
        if lag >= STEP_S {
            let steps = lag / STEP_S;
            let note = format!("caught up {steps} steps after {lag} s down");
            self.catch_up = Some((self.world.step + steps as u64, note));
        }
    }

    fn note(&mut self, text: &str) {
        if let Some(log) = self.log.as_mut()
            && let Err(e) = log.note(self.world.step, text)
        {
            self.log_failed(format!("writing the log failed: {e}"));
        }
    }

    fn log_failed(&mut self, message: String) {
        self.storage_error = Some(message.clone());
        self.log_failure = Some(message);
    }

    /// One step: log the world as it stands with the events since the last step, then step.
    fn step_once(&mut self) {
        let mut events = std::mem::take(&mut self.extra_events);
        events.extend(self.world.drain_events());
        if let Some(log) = self.log.as_mut()
            && let Err(e) = log.record(&self.world, &events)
        {
            self.log_failed(format!("writing the log failed: {e}"));
        }
        // the field that applies at this step is taken from its thread first, waiting if need be
        if self.world.pending_flow.as_ref().is_some_and(|p| p.apply_at <= self.world.step) {
            self.tend_flow(true);
        }
        self.world.step();
        self.frame_events.extend(events);
        self.dirty = true;
        self.tend_flow(false);
    }

    /// Hands a finished solve of the day's water to the tank (with `wait`, the running one, once
    /// it has finished), and starts the solve the tank asks for (`World::flow_job`) on its own
    /// thread. The tank solves it itself if it reaches the step the
    /// field applies at first: the result is the same.
    fn tend_flow(&mut self, wait: bool) {
        if self.solving.as_ref().is_some_and(|s| wait || s.thread.is_finished()) {
            let s = self.solving.take().expect("just seen");
            match s.thread.join() {
                Ok((current, report)) => {
                    let text = format!(
                        "the day's water solved beside the tank in {:.0} s, {} pseudo steps{}",
                        s.started.elapsed().as_secs_f64(),
                        report.iterations,
                        if report.converged { "" } else { ", not at rest" }
                    );
                    if let Some(copy) = self.held_copy.as_mut() {
                        copy.deliver_flow(s.apply_at, current.clone(), report.clone());
                    }
                    self.world.deliver_flow(s.apply_at, current, report);
                    self.note(&text);
                    // the day's copy waited for the solve
                    if let Some(copy) = self.held_copy.as_deref()
                        && self.copy_pending
                    {
                        match self.store.save_copy(copy) {
                            Err(e) => self.storage_error = Some(e),
                            Ok(_) => {
                                self.copy_pending = false;
                                self.held_copy = None;
                            }
                        }
                    }
                }
                // the tank solves it itself
                Err(_) => self.note("the solve of the day's water beside the tank failed"),
            }
        }
        if self.solving.is_none()
            && let Some((apply_at, input)) = self.world.flow_job()
        {
            let input = input.clone();
            let hydro = self.world.params.hydro.clone();
            let delay = self.opts.solve_delay;
            let thread = std::thread::Builder::new()
                .name("reef-flow".into())
                .spawn(move || {
                    std::thread::sleep(delay);
                    let (current, _, report) = reef_core::hydro::solve_flow(&input, &hydro, None);
                    (current, report)
                })
                .expect("a thread can be started");
            self.solving = Some(Solving { apply_at, started: Instant::now(), thread });
        }
        // commands whose save waited for the solve
        if !wait && !self.solve_running() {
            self.save_commands();
        }
    }

    /// Whether a solve of the day's water is still running: a save then would solve it again.
    fn solve_running(&self) -> bool {
        self.solving.as_ref().is_some_and(|s| !s.thread.is_finished())
    }

    fn live_step(&mut self) {
        if self.opts.panic_at_step == Some(self.world.step) {
            panic!("asked to panic at step {}", self.world.step);
        }
        self.step_once();
        let day = self.world.step / STEPS_PER_DAY;
        if day != self.copy_day {
            self.copy_day = day;
            self.copy_pending = true;
            // the day's water is being solved: the copy follows with the next save after it
            if self.solve_running() {
                self.held_copy = Some(Box::new(self.world.clone()));
            } else {
                match self.store.save_copy(&self.world) {
                    Err(e) => self.storage_error = Some(e),
                    Ok(_) => self.copy_pending = false,
                }
            }
        }
        if let Some((target, _)) = &self.catch_up
            && self.world.step >= *target
        {
            let (_, note) = self.catch_up.take().expect("just seen");
            self.note(&note);
        }
        // While catching up, frames at most twice a second.
        if !self.due() || self.last_sent.elapsed() >= FRAME_GAP {
            self.publish(Mode::Live, false);
        }
        self.save_if_due();
    }

    /// Publishes the world as it stands. `fresh` starts the frames over, as after a rollback.
    ///
    /// Outside live pacing (a catch-up, a fast forward) frames carry pictures at most once per
    /// `picture_gap`; a frame that would carry them in between does not, and names the pictures
    /// viewers already hold. The first frame on pace after that carries the pictures as they
    /// are now, but for the current, which viewers hold already (`Frame::anew`).
    fn publish(&mut self, mode: Mode, fresh: bool) {
        let events = std::mem::take(&mut self.frame_events);
        let behind_s = self.behind_s(mode);
        let paced = mode == Mode::Live && behind_s == 0;
        let resumed = paced && std::mem::take(&mut self.pictures_owed);
        let held_back = !paced && !fresh && self.last_pictures.elapsed() < self.opts.picture_gap;
        if !paced {
            self.pictures_owed = true;
        }
        let mut frame = if held_back {
            // no pictures are computed; what comes due meanwhile goes with the next frame that
            // may carry pictures, which is built against the same base
            Frame::without_pictures(&self.world, mode, events, &self.picture_base)
        } else {
            if fresh || resumed {
                Frame::anew(&self.world, &self.picture_base, mode, events)
            } else {
                Frame::of(&self.world, Some(&*self.picture_base), mode, events)
            }
        };
        if frame.pictures.any_sent() {
            self.last_pictures = Instant::now();
        }
        frame.storage_error = self.storage_error.clone();
        frame.behind_s = behind_s;
        self.last_frame = Arc::new(frame);
        if !held_back {
            self.picture_base = self.last_frame.clone();
        }
        self.frames.send_replace(self.last_frame.clone());
        self.last_sent = Instant::now();
    }

    /// Whole seconds the tank is behind real time in mode `Live`; 0 on pace and in a fast
    /// forward.
    fn behind_s(&self, mode: Mode) -> u64 {
        let lag = self.lag();
        if mode == Mode::Live && lag >= STEP_S { lag as u64 } else { 0 }
    }

    fn save_if_due(&mut self) {
        // a save would solve the day's water a second time: it waits for the thread
        if self.solve_running() {
            return;
        }
        let retry = self.storage_error.is_some() || self.copy_pending || self.adoption_pending || self.log.is_none();
        let every = Duration::from_secs(self.opts.save_every_s as u64);
        if (self.dirty || retry) && self.last_save.elapsed() >= every {
            let before = self.storage_error.clone();
            self.save_now();
            if self.storage_error != before {
                self.publish(Mode::Live, false);
            }
        }
    }

    /// Writes the live file and whatever else is waiting, and flushes the log. Returns the
    /// error, if any.
    fn save_now(&mut self) -> Option<String> {
        self.save_all().1
    }

    /// As `save_now`; also says whether the live file itself was written.
    fn save_all(&mut self) -> (bool, Option<String>) {
        // a save that cannot wait takes the running solve's field rather than solving again
        self.tend_flow(true);
        let live = self.store.save_live(&self.world).err();
        let written = live.is_none();
        if written {
            self.dirty = false;
        }
        let copy = self.copy_pending.then(|| {
            let world = self.held_copy.as_deref().unwrap_or(&self.world);
            self.store.save_copy(world).map(|_| ())
        });
        if matches!(copy, Some(Ok(()))) {
            self.held_copy = None;
        }
        (written, self.finish_save(live, copy))
    }

    /// The end of every save: takes note of how the live file and the copy went, retries what
    /// is still waiting, and flushes the log. The storage error is cleared only when all of it
    /// succeeds and the log was written without fault since the last save.
    fn finish_save(&mut self, live: Option<String>, copy: Option<Result<(), String>>) -> Option<String> {
        self.last_save = Instant::now();
        let mut failure = live.clone();
        match copy {
            Some(Ok(())) => self.copy_pending = false,
            Some(Err(e)) => {
                failure.get_or_insert(e);
            }
            None => {}
        }
        // The record is written only once a live file holds the change.
        if self.adoption_pending && live.is_none() {
            match self.write_adoption() {
                Ok(()) => self.adoption_pending = false,
                Err(e) => {
                    failure.get_or_insert(e);
                }
            }
        }
        if self.log.is_none() {
            match LogWriter::open(&self.store.log_dir()) {
                Ok(log) => self.log = Some(log),
                Err(e) => {
                    failure.get_or_insert(format!("cannot open the log in {}: {e}", self.store.log_dir().display()));
                }
            }
        }
        // flushed, and synced to disk with the live file: never on the step path
        if let Some(log) = self.log.as_mut()
            && let Err(e) = log.sync()
        {
            failure.get_or_insert(format!("writing the log failed: {e}"));
        }
        if let Some(e) = self.log_failure.take() {
            failure.get_or_insert(e);
        }
        self.storage_error = failure.clone();
        failure
    }

    /// The queue was closed or `SimHandle::stop` was called, without a `Shutdown`: save and stop
    /// all the same.
    fn closed(&mut self) -> Flow {
        let (written, failure) = self.save_all();
        self.answer_commands(written);
        self.exit.record_exit(failure);
        Flow::Stop
    }

    fn handle(&mut self, (request, reply): Msg) -> Flow {
        // what changes the tank otherwise, or stops it, comes after the commands before it
        if !matches!(request, Request::Command(_) | Request::Inspect(_)) {
            self.save_commands();
        }
        let answer = match request {
            // not worth a write of the live file: it is told several times a minute, and the log has it
            Request::Command(cmd @ Command::Presence { .. }) => self.command(cmd).map(|mut answer| {
                answer["saved"] = json!(false);
                answer
            }),
            Request::Command(cmd) => match self.command(cmd) {
                // answered once the live file holds it, after the batch it came in
                Ok(answer) => {
                    self.command_replies.push((reply, Ok(answer)));
                    return Flow::Go;
                }
                Err(e) => Err(e),
            },
            Request::FastForward { days, plan } => {
                let channels = self.world.equip.lamp.channels.len();
                let custom =
                    plan.custom_changer().map(|c| reef_core::equipment::validate(&c, &self.world.cfg, channels));
                if !(1..=MAX_FAST_FORWARD_DAYS).contains(&days) {
                    Err(ReplyError::BadRequest(format!("days must be between 1 and {MAX_FAST_FORWARD_DAYS}")))
                } else if let Some(Err(why)) = custom {
                    Err(ReplyError::BadRequest(format!("water: {why}")))
                } else {
                    // Accepted at once; frames show the progress.
                    let _ = reply.send(Ok(json!({ "days": days })));
                    return self.fast_forward(days, &plan);
                }
            }
            Request::Rollback { day } => self.rollback(day),
            Request::Inspect(q) => self.inspect(&q, false),
            Request::Save => match self.save_now() {
                None => Ok(json!({ "step": self.world.step })),
                Some(e) => Err(ReplyError::Failed(e)),
            },
            Request::GoLive => Err(ReplyError::Conflict("no run-in has failed: the tank is live".into())),
            Request::Shutdown => {
                let _ = reply.send(self.shutdown());
                return Flow::Stop;
            }
        };
        // The asker may have gone; that is no concern of the simulation.
        let _ = reply.send(answer);
        Flow::Go
    }

    fn shutdown(&mut self) -> Reply {
        let failure = self.save_now();
        self.exit.record_exit(failure.clone());
        match failure {
            None => Ok(json!({ "step": self.world.step })),
            Some(e) => Err(ReplyError::Failed(e)),
        }
    }

    /// Applies `cmd`. The live file is written after the batch of requests it came in.
    fn command(&mut self, cmd: Command) -> Reply {
        self.world.apply(cmd).map_err(|e| ReplyError::BadRequest(e.to_string()))?;
        self.dirty = true;
        Ok(json!({ "step": self.world.step }))
    }

    /// Answers a question; `fast_forward` says whether one is running. A species question names
    /// a species the tank has, or is not found before anything is made; it is judged by the
    /// kept `Known`, made anew first if it is out of date (`renew_known`). During a fast forward
    /// the kept one answers whatever has changed (made once if there is none), so that viewers
    /// asking do not slow the fast forward.
    fn inspect(&mut self, q: &Question, fast_forward: bool) -> Reply {
        let answer = if q.needs_known() {
            match inspect::species_known(&self.world, q) {
                Ok(()) => {
                    if !(fast_forward && self.known.is_some()) {
                        self.renew_known();
                    }
                    let known = &self.known.as_ref().expect("renewed").known;
                    inspect::answer_known(&self.world, known, q)
                }
                Err(e) => Err(e),
            }
        } else {
            inspect::answer(&self.world, q, fast_forward)
        };
        answer.map_err(|e| match e {
            InspectError::NotFound(m) => ReplyError::NotFound(m),
            InspectError::BadRequest(m) => ReplyError::BadRequest(m),
            InspectError::Internal(m) => ReplyError::Failed(m),
        })
    }

    /// Makes the kept `Known` anew unless the tank day, the newest frame's shapes and kinds
    /// pictures (by allocation) and the lamp's settings are what it was made of.
    fn renew_known(&mut self) {
        let day = self.world.step / STEPS_PER_DAY;
        let pictures = &self.last_frame.pictures;
        let (shapes, kinds) = (pictures.held(TAG_SHAPES), pictures.held(TAG_KINDS));
        let e = &self.world.equip;
        let fresh = self.known.as_ref().is_some_and(|k| {
            k.day == day
                && Arc::ptr_eq(&k.shapes, shapes)
                && Arc::ptr_eq(&k.kinds, kinds)
                && (&k.lamp.0, &k.lamp.1, &k.lamp.2) == (&e.lamp, &e.lamp_caps, &e.schedule)
        });
        if !fresh {
            self.known = Some(Kept {
                day,
                shapes: shapes.clone(),
                kinds: kinds.clone(),
                lamp: (e.lamp.clone(), e.lamp_caps.clone(), e.schedule.clone()),
                known: Known::of(&self.world),
            });
        }
    }

    fn rollback(&mut self, day: u64) -> Reply {
        let world = self.store.load_copy(day).map_err(ReplyError::Failed)?;
        let mut old = std::mem::replace(&mut self.world, world);
        self.solving = None;
        self.held_copy = None;
        let step = self.world.step;
        // what the old world did since its last step is still logged
        self.extra_events.extend(old.drain_events());
        let text = format!("Rollback {{ day: {day} }}");
        // The note is written now, so that the log keeps the rollback even if the process ends
        // before the next step logs the event.
        self.note(&format!("{text}: from step {} to step {step}", old.step));
        self.extra_events.push(Event::Command { step, text });
        self.anchor();
        self.copy_day = self.world.step / STEPS_PER_DAY;
        self.copy_pending = false;
        self.dirty = true;
        // Saved at once, so that a restart does not bring the old tank back.
        self.save_now();
        // Only once the live file holds the rolled-back tank are the copies of the abandoned
        // timeline set aside, never to be fallen back to: until then a lost live file still
        // falls back to the newest of them, the old tank's.
        if self.dirty {
            self.note(&format!("the live file was not saved: copies of days after {day} left in place"));
        } else {
            match self.store.abandon_after(day) {
                Ok(0) => {}
                Ok(n) => self.note(&format!("{n} copies of days after {day} moved to copies/abandoned")),
                Err(e) => {
                    self.note(&e);
                    self.storage_error = Some(e);
                }
            }
        }
        self.publish(Mode::Live, true);
        Ok(json!({ "step": step }))
    }

    /// Runs `days` whole tank days as fast as possible with automatic maintenance, then hands
    /// the equipment back and moves the clock back by the days run, so the time of day stays.
    ///
    /// Every file written meanwhile holds the key holder's settings and a clock moved back by
    /// the whole days run so far, as if a fast forward of that many days had just finished:
    /// a process killed in the middle restarts from the last such day.
    fn fast_forward(&mut self, days: u32, plan: &FastForwardPlan) -> Flow {
        // The live file first holds the tank as the key holder left it.
        self.save_now();
        // The newest copy is kept however many daily copies the fast forward makes, so that a
        // rollback can undo a fast forward of any length (until 2026-12-08 one was refused
        // unless the copies kept outnumbered its days).
        if let Err(e) = self.store.pin_newest() {
            self.note(&format!("the copy before the fast forward is not pinned and may be pruned: {e}"));
        }
        // The tank after the last whole day run; a fast forward that is stopped goes back to it.
        let mut whole = self.world.clone();
        let saved = maintenance::fast_forward_rules(&mut self.world, plan);
        self.world.keeper = None; // nobody stands before a tank that runs through days
        let total = days as u64 * STEPS_PER_DAY;
        let from_step = self.world.step;
        self.note(&format!("fast forward of {days} days started"));
        // logged with the first step, and sent to viewers with the first frame after it
        self.extra_events.push(Event::Command { step: from_step, text: plan.log_text(days) });
        let mode = |done: u64| Mode::FastForward { done: done as u32, total: total as u32 };
        self.publish(mode(0), false);
        let mut done = 0;
        // Set when the thread is to stop: the asker to answer, if any.
        let mut stop: Option<Option<oneshot::Sender<Reply>>> = None;
        while done < total {
            // At most a queue's worth of requests before each step, as live.
            stop = self.requests_while_busy("fast forward in progress");
            if stop.is_some() {
                break;
            }
            maintenance::before_step(&mut self.world, plan);
            self.step_once();
            done += 1;
            if done % STEPS_PER_DAY == 0 {
                whole = self.checkpoint(&saved, done / STEPS_PER_DAY);
            }
            if self.last_sent.elapsed() >= FRAME_GAP {
                self.publish(mode(done), false);
            }
        }
        let whole_days = done / STEPS_PER_DAY;
        if done == total {
            maintenance::restore(&mut self.world, saved);
            self.world.shift_clock(-(whole_days as i64) * DAY_S);
            self.note(&format!("fast forward of {days} days finished"));
        } else {
            // Only whole days are kept. The events of the last whole day's state were logged
            // with the steps after it, unless none was taken.
            if done > whole_days * STEPS_PER_DAY {
                whole.drain_events();
            }
            self.world = whole;
            self.solving = None;
            self.held_copy = None;
            let void_from = from_step + whole_days * STEPS_PER_DAY;
            let void = if done > whole_days * STEPS_PER_DAY {
                format!("; the log's rows of steps {void_from} to {} are void", from_step + done - 1)
            } else {
                String::new()
            };
            self.note(&format!(
                "fast forward of {days} days stopped after {done} steps; kept {whole_days} whole days{void}"
            ));
        }
        self.copy_day = self.world.step / STEPS_PER_DAY;
        self.copy_pending = true;
        let failure = self.save_now();
        match stop {
            None => {
                // real time went on meanwhile: tie the tank to the clock again
                self.anchor();
                self.publish(Mode::Live, false);
                Flow::Go
            }
            Some(reply) => {
                self.exit.record_exit(failure.clone());
                if let Some(reply) = reply {
                    let _ = reply.send(match failure {
                        None => Ok(json!({ "step": self.world.step })),
                        Some(e) => Err(ReplyError::Failed(e)),
                    });
                }
                Flow::Stop
            }
        }
    }

    /// Saves the live file and a copy after `days` whole days of a fast forward, with the key
    /// holder's settings and the clock as they will be when it ends after that many days.
    /// Returns that tank.
    fn checkpoint(&mut self, saved: &Saved, days: u64) -> World {
        self.checkpoint_back(saved, days as i64 * DAY_S)
    }

    /// As `checkpoint`, with the clock moved back by `back_s` seconds.
    fn checkpoint_back(&mut self, saved: &Saved, back_s: i64) -> World {
        // the day's solve beside the tank is taken first: a save of an undelivered one would
        // solve it again here
        self.tend_flow(true);
        let mut world = self.world.clone();
        maintenance::restore(&mut world, saved.clone());
        world.shift_clock(-back_s);
        let live = self.store.save_live(&world).err();
        // a copy waiting from before is of an earlier day; this one takes its place
        let copy = self.store.save_copy(&world).map(|_| ());
        self.finish_save(live, Some(copy));
        world
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::frame::Mode;
    use crate::serve::maintenance;
    use crate::serve::pictures::{TAG_CURRENT, TAG_FILMS, TAG_LIGHT};
    use reef_core::config::STEPS_PER_DAY;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    const DAY_S: i64 = 86400;

    fn small_world() -> World {
        crate::test_world::small(5, 0)
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-sim-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn opts() -> SimOptions {
        SimOptions {
            threads: 2,
            catch_up_hours: 48,
            save_every_s: 600,
            picture_gap: PICTURE_GAP,
            panic_at_step: None,
            run_in_rule: Rule::STANDARD,
            solve_delay: Duration::ZERO,
        }
    }

    /// A data directory holding `world` as its live file, and the thread started on it.
    fn start(dir: &Path, world: World, clock: &TestClock, opts: SimOptions) -> (Store, SimHandle) {
        let store = Store::open(dir, 10).unwrap();
        store.save_live(&world).unwrap();
        let handle = spawn(world, store.clone(), clock.clone(), opts);
        (store, handle)
    }

    /// The first frame that satisfies `pred`. Gives up when no new frame came for `secs`: a
    /// stalled tank, not a slow machine, ends the wait.
    fn wait_for(h: &SimHandle, secs: u64, pred: impl Fn(&Frame) -> bool) -> Arc<Frame> {
        let mut rx = h.frames();
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        // and in any case not past a generous overall limit
        let overall = Instant::now() + Duration::from_secs(30 * 60);
        let found = rt.block_on(async {
            loop {
                assert!(Instant::now() < overall, "no such frame within 30 minutes; last at step {}", rx.borrow().step);
                {
                    let f = rx.borrow_and_update();
                    if pred(&f) {
                        return Some(f.clone());
                    }
                }
                match tokio::time::timeout(Duration::from_secs(secs), rx.changed()).await {
                    Ok(Ok(())) => {}
                    Ok(Err(_)) => panic!("the simulation thread ended"),
                    Err(_) => return None,
                }
            }
        });
        found.unwrap_or_else(|| panic!("no new frame for {secs} s; last frame at step {}", rx.borrow().step))
    }

    fn wait_step(h: &SimHandle, step: u64) -> Arc<Frame> {
        wait_for(h, 60, |f| f.step == step)
    }

    /// Asserts that no frame of another step than `step` comes within 200 ms.
    fn stays_at(h: &SimHandle, step: u64) {
        let mut rx = h.frames();
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let moved = rt.block_on(async {
            tokio::time::timeout(Duration::from_millis(200), rx.wait_for(|f| f.step != step)).await.is_ok()
        });
        assert!(!moved, "the tank moved on from step {step} to {}", rx.borrow().step);
    }

    fn ask(h: &SimHandle, r: Request) -> Reply {
        h.ask(r).blocking_recv().expect("the thread answers")
    }

    /// Returns once the thread has started its loop and looked at the clock since the call:
    /// requests are answered only from the loop, and between two answers it checks the clock.
    fn settled(h: &SimHandle) {
        for _ in 0..2 {
            assert!(ask(h, Request::Inspect(Question::Cell { x: 0, y: 0 })).is_ok());
        }
    }

    fn stop(h: SimHandle) {
        assert!(ask(&h, Request::Shutdown).is_ok());
        h.join();
    }

    /// Every row of the measurement log.
    fn log_rows(store: &Store) -> Vec<Value> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(store.log_dir()).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        files
            .iter()
            .flat_map(|p| {
                std::fs::read_to_string(p)
                    .unwrap()
                    .lines()
                    .map(|l| serde_json::from_str(l).unwrap())
                    .collect::<Vec<Value>>()
            })
            .collect()
    }

    fn has_note(store: &Store, part: &str) -> bool {
        log_rows(store).iter().any(|r| r["kind"] == "note" && r["text"].as_str().is_some_and(|t| t.contains(part)))
    }

    /// A rule with days of 6 steps; `clear` says whether every day counts as clear.
    fn short_rule(min_days: u32, max_days: u32, need_clear_days: u32, clear: bool) -> Rule {
        let limit = if clear { f64::INFINITY } else { 0.0 };
        Rule {
            steps_per_day: 6,
            min_days,
            max_days,
            need_clear_days,
            tan_limit: limit,
            no2_limit: limit,
            bloom_fall: f64::INFINITY,
        }
    }

    /// A data directory holding `world` in its run-in, and the thread started on it.
    fn start_run_in(dir: &Path, world: World, clock: &TestClock, rule: Rule) -> (Store, SimHandle) {
        let store = Store::open(dir, 10).unwrap();
        store.save_live(&world).unwrap();
        let state = RunInState { started_step: world.step, clear_days: 0, ..RunInState::default() };
        write_server_json(dir, &super::super::lifecycle::ServerJson { adopted: false, run_in: Some(state) }).unwrap();
        let handle = spawn(world, store.clone(), clock.clone(), SimOptions { run_in_rule: rule, ..opts() });
        (store, handle)
    }

    fn feed() -> Request {
        Request::Command(Command::Feed { grams: 0.1 })
    }

    #[test]
    fn a_run_in_ends_live_on_the_first_clear_day_from_the_least() {
        let dir = temp_dir("run-in-ends");
        let clock = TestClock::new(0);
        let (store, h) = start_run_in(&dir, small_world(), &clock, short_rule(2, 4, 1, true));
        let live = wait_for(&h, 60, |f| f.mode == Mode::Live);
        assert_eq!(live.step, 12, "two days of six steps, and on pace after them");
        settled(&h);
        let record = read_server_json(&dir);
        assert_eq!(record.run_in, None);
        assert!(record.adopted, "set for live running after the run-in");
        assert!(has_note(&store, "run in on day 2"));
        assert!(ask(&h, feed()).is_ok(), "live: commands are taken");
        assert!(matches!(ask(&h, Request::GoLive), Err(ReplyError::Conflict(_))));
        stop(h);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_run_in_that_never_clears_fails_and_stays_stopped() {
        let dir = temp_dir("run-in-fails");
        let clock = TestClock::new(0);
        let (store, h) = start_run_in(&dir, small_world(), &clock, short_rule(2, 4, 1, false));
        let failed = wait_for(&h, 60, |f| matches!(f.mode, Mode::RunIn { failed: true, .. }));
        assert_eq!(failed.step, 24, "four days of six steps");
        assert!(matches!(failed.mode, Mode::RunIn { day: 4, max_days: 4, clear_days: 0, .. }), "{:?}", failed.mode);
        stays_at(&h, 24);
        assert_eq!(read_server_json(&dir).run_in.map(|s| s.failed), Some(true));
        match ask(&h, feed()) {
            Err(ReplyError::Conflict(why)) => assert_eq!(why, "the run-in did not finish"),
            other => panic!("{other:?}"),
        }
        assert!(ask(&h, Request::Save).is_ok());
        assert!(ask(&h, Request::GoLive).is_ok());
        wait_for(&h, 60, |f| f.mode == Mode::Live);
        settled(&h);
        assert_eq!(read_server_json(&dir).run_in, None);
        assert!(has_note(&store, "did not finish by day 4"));
        stop(h);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_run_in_is_still_failed_after_a_restart() {
        let dir = temp_dir("run-in-failed-restart");
        let clock = TestClock::new(0);
        let (store, h) = start_run_in(&dir, small_world(), &clock, short_rule(2, 4, 1, false));
        wait_for(&h, 60, |f| matches!(f.mode, Mode::RunIn { failed: true, .. }));
        stop(h);
        let (world, _) = store.load_live().unwrap();
        assert_eq!(world.step, 24);
        let h = spawn(world, store, clock.clone(), SimOptions { run_in_rule: short_rule(2, 4, 1, true), ..opts() });
        assert!(matches!(h.frames().borrow().mode, Mode::RunIn { failed: true, .. }), "from its first frame");
        stays_at(&h, 24);
        stop(h);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_run_in_taken_up_again_keeps_its_day_and_its_clear_days() {
        let dir = temp_dir("run-in-resumes");
        let clock = TestClock::new(0);
        // every day is clear, but it may not end before a day far off
        let (store, h) = start_run_in(&dir, small_world(), &clock, short_rule(1_000_000, 2_000_000, 1, true));
        wait_for(&h, 60, |f| f.step >= 6);
        match ask(&h, feed()) {
            Err(ReplyError::Conflict(why)) => assert_eq!(why, "the run-in is under way"),
            other => panic!("{other:?}"),
        }
        stop(h);
        let (world, _) = store.load_live().unwrap();
        let days = world.step / 6;
        assert!(days >= 1 && world.step % 6 == 0, "only whole days are kept: step {}", world.step);
        let state = read_server_json(&dir).run_in.expect("still in its run-in");
        assert_eq!((state.started_step, state.clear_days as u64, state.failed), (0, days, false));
        // taken up again under a rule that needs one clear day more than it has: one more day
        let rule = short_rule(1, 2_000_000, days as u32 + 1, true);
        let from = world.step;
        let h = spawn(world, store.clone(), clock.clone(), SimOptions { run_in_rule: rule, ..opts() });
        let live = wait_for(&h, 60, |f| f.mode == Mode::Live);
        assert_eq!(live.step, from + 6, "one day more, not a new run-in");
        assert!(has_note(&store, &format!("run in on day {}", days + 1)));
        stop(h);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn live_keeps_pace_with_the_clock() {
        let dir = temp_dir("pace");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        clock.advance(100);
        wait_step(&h, 10);
        stays_at(&h, 10);
        clock.advance(35);
        wait_step(&h, 13);
        stays_at(&h, 13);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_does_not_run_ahead_of_the_clock() {
        let dir = temp_dir("ahead");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        // a step is taken once its ten seconds have passed
        clock.advance(9);
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        clock.advance(1);
        wait_step(&h, 1);
        settled(&h);
        assert_eq!(h.frames().borrow().step, 1);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_outage_is_caught_up() {
        let dir = temp_dir("short");
        let clock = TestClock::new(60);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let last = wait_step(&h, 6);
        stays_at(&h, 6);
        assert_eq!(last.behind_s, 0, "on pace again");
        stop(h);
        assert!(has_note(&store, "caught up 6 steps after 60 s down"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (6, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_outage_moves_the_clock_by_whole_days() {
        let dir = temp_dir("long");
        // ten days and a minute down: the clock moves by the days, the minute is caught up
        let clock = TestClock::new(10 * DAY_S + 60);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        wait_step(&h, 6);
        stays_at(&h, 6);
        stop(h);
        assert!(has_note(&store, "clock moved by 10 days"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (6, 10 * DAY_S));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tank_a_few_minutes_ahead_of_the_clock_waits() {
        let dir = temp_dir("future");
        let mut w = small_world();
        w.shift_clock(300);
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, w, &clock, opts());
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        clock.set(309);
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        clock.set(310);
        wait_step(&h, 1);
        stays_at(&h, 1);
        stop(h);
        assert!(!has_note(&store, "clock moved"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (1, 300));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tank_hours_ahead_is_moved_back_a_day_and_catches_up_the_rest() {
        let dir = temp_dir("hours-ahead");
        let mut w = small_world();
        w.shift_clock(3 * 3600);
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, w, &clock, opts());
        // 21 hours behind after the move: 7560 steps of catch-up, under way
        let f = wait_for(&h, 60, |f| f.step > 0);
        assert_eq!(f.mode, Mode::Live);
        assert_eq!(f.behind_s + f.step * STEP_S as u64, 21 * 3600);
        stop(h);
        assert!(has_note(&store, "clock moved by -1 days"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.clock.start_unix_s, 3 * 3600 - DAY_S);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tank_twenty_days_ahead_is_moved_back_twenty_one_days() {
        let dir = temp_dir("far-future");
        let mut w = small_world();
        let lead = 20 * DAY_S + 3 * 3600;
        w.shift_clock(lead);
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, w, &clock, opts());
        // the time of day stays: 21 whole days back, 21 hours behind
        let f = wait_for(&h, 60, |f| f.step > 0);
        assert_eq!(f.unix_s - f.step as i64 * STEP_S, lead - 21 * DAY_S);
        // and frames say how far it is behind
        assert_eq!(f.behind_s as i64, 21 * 3600 - f.step as i64 * STEP_S);
        stop(h);
        assert!(has_note(&store, "clock moved by -21 days"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.clock.start_unix_s, lead - 21 * DAY_S);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_clock_moves_back_by_the_fewest_days_that_bring_it_within_the_tolerance() {
        let ahead = |s: i64| clock_shift(-s, 48);
        assert_eq!(ahead(AHEAD_TOLERANCE_S), 0);
        assert_eq!(ahead(AHEAD_TOLERANCE_S + 1), -DAY_S);
        assert_eq!(ahead(3 * 3600), -DAY_S);
        // a multiple of a day: back that many days, on time
        assert_eq!(ahead(2 * DAY_S), -2 * DAY_S);
        // two days and five minutes: back two days, five minutes ahead, which waits
        assert_eq!(ahead(2 * DAY_S + 300), -2 * DAY_S);
        assert_eq!(ahead(2 * DAY_S + AHEAD_TOLERANCE_S), -2 * DAY_S);
        assert_eq!(ahead(2 * DAY_S + AHEAD_TOLERANCE_S + 1), -3 * DAY_S);
        assert_eq!(ahead(20 * DAY_S + 3 * 3600), -21 * DAY_S);
        // the new lead is never beyond the tolerance, and less than a day less than it
        for lead in (AHEAD_TOLERANCE_S + 1..40 * DAY_S).step_by(7919) {
            let left = lead + ahead(lead);
            assert!(left <= AHEAD_TOLERANCE_S && left > AHEAD_TOLERANCE_S - DAY_S, "{lead}: {left}");
        }
    }

    #[test]
    fn a_tank_two_days_and_five_minutes_ahead_is_moved_back_two_days_and_waits() {
        let dir = temp_dir("two-days-ahead");
        let mut w = small_world();
        w.shift_clock(2 * DAY_S + 300);
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, w, &clock, opts());
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        clock.set(309);
        settled(&h);
        assert_eq!(h.frames().borrow().step, 0);
        clock.set(310);
        wait_step(&h, 1);
        stays_at(&h, 1);
        stop(h);
        assert!(has_note(&store, "clock moved by -2 days"));
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (1, 300));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_moved_clock_is_saved_before_the_tank_runs() {
        let dir = temp_dir("moved-saved");
        let mut w = small_world();
        w.shift_clock(3 * 3600);
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, w, &clock, opts());
        // as a restart after a kill would read it: the move is in the live file at once, also
        // when the tank was adopted before
        settled(&h);
        assert_eq!(store.load_live().unwrap().0.clock.start_unix_s, 3 * 3600 - DAY_S);
        stop(h);
        let (mut w, _) = store.load_live().unwrap();
        w.shift_clock(3 * 3600 - w.clock.start_unix_s);
        store.save_live(&w).unwrap();
        let h = spawn(w, store.clone(), clock.clone(), opts());
        settled(&h);
        assert_eq!(store.load_live().unwrap().0.clock.start_unix_s, 3 * 3600 - DAY_S);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_clock_jump_while_running_moves_the_clock_by_whole_days() {
        let dir = temp_dir("jump");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        clock.advance(10 * DAY_S + 30);
        wait_step(&h, 3);
        stays_at(&h, 3);
        // set back a little: it waits rather than moving a day
        clock.advance(-25);
        settled(&h);
        assert_eq!(h.frames().borrow().step, 3);
        // set back about two days: ahead by more than the tolerance, so the clock moves back
        // two whole days and the tank catches up what is left, a minute
        clock.advance(-2 * DAY_S + 85);
        wait_step(&h, 3 + 6);
        stays_at(&h, 3 + 6);
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (9, 8 * DAY_S));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shutdown_during_fast_forward_keeps_only_whole_days() {
        let dir = temp_dir("ff-stop");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let setting = Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 };
        assert!(ask(&h, Request::Command(setting)).is_ok());
        assert!(ask(&h, Request::FastForward { days: 5, plan: FastForwardPlan::default() }).is_ok());
        wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { done, .. } if done > 0));
        let reply = ask(&h, Request::Shutdown).unwrap();
        h.join();
        let (w, _) = store.load_live().unwrap();
        // however far it got: whole days only, the clock back by as many, the settings restored
        let step = reply["step"].as_u64().unwrap();
        let whole = step / STEPS_PER_DAY;
        assert!(step.is_multiple_of(STEPS_PER_DAY) && whole < 5, "{step}");
        assert_eq!((w.step, w.clock.start_unix_s), (step, -(whole as i64) * DAY_S));
        assert_eq!(w.equip.changer.every_days, 3.0);
        assert!(has_note(&store, "stopped after"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "long: a fast forward runs a whole real day (8640 steps), keeps it when stopped, and its checkpoint restarts"]
    fn a_fast_forward_stopped_after_a_whole_day_keeps_it_and_its_checkpoint_restarts() {
        let dir = temp_dir("ff-whole");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let setting = Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 };
        assert!(ask(&h, Request::Command(setting)).is_ok());
        assert!(ask(&h, Request::FastForward { days: 3, plan: FastForwardPlan::default() }).is_ok());
        wait_for(&h, 600, |f| {
            matches!(f.mode, Mode::FastForward { done, .. } if u64::from(done) > STEPS_PER_DAY)
                || f.mode == Mode::Live && f.step > 0
        });
        // the live file as a restart after a kill would read it now: at least the first whole
        // day, with the key holder's settings and the clock back by the days kept
        let (mid, _) = store.load_live().unwrap();
        let days = mid.step / STEPS_PER_DAY;
        assert!(mid.step % STEPS_PER_DAY == 0 && days >= 1, "{}", mid.step);
        assert_eq!(mid.clock.start_unix_s, -(days as i64) * DAY_S);
        assert_eq!(mid.equip.changer.every_days, 3.0);
        assert_eq!(store.copies().last().map(|c| c.day), Some(days));
        // a restart from it: the tank stands at the clock's time and waits for it
        let other = temp_dir("ff-whole-restart");
        let (_, restarted) = start(&other, mid.clone(), &clock, opts());
        settled(&restarted);
        assert_eq!(restarted.frames().borrow().step, mid.step);
        stop(restarted);
        // stopped now, after one or more whole days: those are kept
        let reply = ask(&h, Request::Shutdown).unwrap();
        h.join();
        let step = reply["step"].as_u64().unwrap();
        let whole = step / STEPS_PER_DAY;
        assert!(step.is_multiple_of(STEPS_PER_DAY) && whole >= days, "{step}");
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (step, -(whole as i64) * DAY_S));
        assert_eq!(w.equip.changer.every_days, 3.0);
        if whole < 3 {
            assert!(has_note(&store, &format!("kept {whole} whole days")));
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    #[ignore = "long: a fast forward of a whole real day ends, and the hour the clock moved meanwhile is caught up after it"]
    fn a_clock_that_moves_during_a_fast_forward_is_caught_up_after_it() {
        let dir = temp_dir("ff-clock");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        assert!(ask(&h, Request::FastForward { days: 1, plan: FastForwardPlan::default() }).is_ok());
        wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { .. }));
        clock.advance(3600);
        // anchored when it ends: the hour that passed is caught up
        wait_for(&h, 600, |f| f.mode == Mode::Live && f.step == STEPS_PER_DAY + 360);
        stays_at(&h, STEPS_PER_DAY + 360);
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.clock.start_unix_s, -DAY_S);
        assert!(has_note(&store, "caught up 360 steps after 3600 s down"));
        // the fast forward is an event in the log, at the step it started from
        let started = log_rows(&store).into_iter().find(|r| r["event"]["Command"]["text"] == "FastForward { days: 1 }");
        assert_eq!(started.expect("the event is logged")["step"], 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fast_forward_longer_than_the_copies_kept_is_accepted_and_pins_the_newest_copy() {
        let dir = temp_dir("ff-long");
        let clock = TestClock::new(0);
        // ten copies kept; a fast forward of 30 days (stopped at once: a test runs no whole day)
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let newest = store.copies().last().map(|c| c.day);
        match ask(&h, Request::FastForward { days: 30, plan: FastForwardPlan::default() }) {
            Ok(v) => assert_eq!(v["days"], 30),
            other => panic!("{other:?}"),
        }
        stop(h);
        assert_eq!(store.pinned(), newest);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_accepted_command_is_saved_at_once() {
        let dir = temp_dir("command-saved");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        assert!(ask(&h, Request::Command(Command::SetTempTarget { celsius: 27.0 })).is_ok());
        // on disk before the thread saves for any other reason, as a restart after a kill reads it
        assert_eq!(store.load_live().unwrap().0.equip.heater.target_c, 27.0);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_panic_is_recorded_as_the_outcome_of_the_exit_save() {
        let dir = temp_dir("panic");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, SimOptions { panic_at_step: Some(1), ..opts() });
        let finished = h.finished();
        clock.advance(20);
        assert!(finished.wait(Duration::from_secs(60)), "the thread ends");
        let err = finished.exit_save().expect_err("there was no exit save");
        assert!(err.contains("panicked") && err.contains("step 1"), "{err}");
        // and it can be awaited
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        rt.block_on(finished.ended());
        // joining would pass the panic on; the handle is let go instead
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn outside_live_pacing_pictures_wait_and_the_first_frame_on_pace_carries_them() {
        let dir = temp_dir("pictures");
        let store = Store::open(&dir, 10).unwrap();
        let world = small_world();
        let first = Arc::new(Frame::of(&world, None, Mode::Live, Vec::new()));
        let (frames_tx, _frames) = watch::channel(first.clone());
        let (_requests, queue) = mpsc::sync_channel(QUEUE);
        // a gap no catch-up here lasts: no frame of the catch-up may carry pictures
        let opts = SimOptions { picture_gap: Duration::from_secs(3600), ..opts() };
        let clock = TestClock::new(0);
        let mut sim = Sim::new(
            world,
            store,
            clock.clone(),
            opts,
            queue,
            frames_tx,
            first.clone(),
            Arc::default(),
            Finished::default(),
        );
        // seventy steps behind, caught up with a frame after every step (the thread sends fewer);
        // films come due at step 60 on the way
        clock.advance(70 * STEP_S);
        for _ in 0..69 {
            sim.step_once();
            sim.publish(Mode::Live, false);
            let f = &sim.last_frame;
            assert!(f.behind_s > 0, "step {}", f.step);
            assert!(
                f.pictures.sent(TAG_FILMS).is_none() && f.pictures.sent(TAG_LIGHT).is_none(),
                "pictures at step {} during the catch-up",
                f.step
            );
            assert!(
                Arc::ptr_eq(f.pictures.held(TAG_FILMS), first.pictures.held(TAG_FILMS))
                    && Arc::ptr_eq(f.pictures.held(TAG_LIGHT), first.pictures.held(TAG_LIGHT))
            );
        }
        sim.step_once();
        sim.publish(Mode::Live, false);
        let last = &sim.last_frame;
        assert_eq!((last.step, last.behind_s), (70, 0));
        assert!(
            last.pictures.sent(TAG_FILMS).is_some() && last.pictures.sent(TAG_LIGHT).is_some(),
            "the first frame on pace carries the pictures"
        );
        // but not the current: it comes with the aquarium, and viewers hold it already
        assert!(last.pictures.sent(TAG_CURRENT).is_none(), "the current was sent again after the catch-up");
        assert!(Arc::ptr_eq(last.pictures.held(TAG_CURRENT), first.pictures.held(TAG_CURRENT)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn frames_that_start_over_send_the_current_only_if_it_changed() {
        let dir = temp_dir("current-once");
        let store = Store::open(&dir, 10).unwrap();
        let world = small_world();
        let first = Arc::new(Frame::of(&world, None, Mode::Live, Vec::new()));
        assert!(first.pictures.sent(TAG_CURRENT).is_some(), "the first frame carries the current");
        let (frames_tx, _frames) = watch::channel(first.clone());
        let (_requests, queue) = mpsc::sync_channel(QUEUE);
        let opts = SimOptions { picture_gap: Duration::ZERO, ..opts() };
        let mut sim = Sim::new(
            world,
            store,
            TestClock::new(0),
            opts,
            queue,
            frames_tx,
            first.clone(),
            Arc::default(),
            Finished::default(),
        );
        // a fast forward, then the first frame on pace after it
        sim.step_once();
        sim.publish(Mode::FastForward { done: 1, total: STEPS_PER_DAY as u32 }, false);
        sim.publish(Mode::Live, false);
        assert!(sim.last_frame.pictures.sent(TAG_LIGHT).is_some(), "the first frame on pace starts the pictures over");
        assert!(
            sim.last_frame.pictures.sent(TAG_CURRENT).is_none(),
            "the current was sent again after the fast forward"
        );
        // frames started over, as after a rollback, with the same current
        sim.publish(Mode::Live, true);
        assert!(sim.last_frame.pictures.sent(TAG_CURRENT).is_none(), "the same current was sent again");
        assert!(Arc::ptr_eq(sim.last_frame.pictures.held(TAG_CURRENT), first.pictures.held(TAG_CURRENT)));
        // and with another
        sim.world.current.v[0][0] += 0.5;
        sim.publish(Mode::Live, true);
        assert!(sim.last_frame.pictures.sent(TAG_CURRENT).is_some(), "a changed current was not sent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_films_boundary_crossed_on_a_held_back_frame_goes_with_the_next_frame_that_may_carry_pictures() {
        let dir = temp_dir("films-owed");
        let store = Store::open(&dir, 10).unwrap();
        let world = small_world();
        let first = Arc::new(Frame::of(&world, None, Mode::Live, Vec::new()));
        let (frames_tx, _frames) = watch::channel(first.clone());
        let (_requests, queue) = mpsc::sync_channel(QUEUE);
        let opts = SimOptions { picture_gap: Duration::ZERO, ..opts() };
        let mut sim = Sim::new(
            world,
            store,
            TestClock::new(0),
            opts,
            queue,
            frames_tx,
            first,
            Arc::default(),
            Finished::default(),
        );
        // outside live pacing; the gap is set by hand, so nothing here depends on the time
        let ff = Mode::FastForward { done: 0, total: STEPS_PER_DAY as u32 };
        for _ in 0..50 {
            sim.step_once();
        }
        sim.publish(ff, false);
        let held = sim.last_frame.pictures.held(TAG_FILMS).clone();
        // step 65: a multiple of sixty was crossed on a frame that may not carry pictures
        sim.opts.picture_gap = Duration::from_secs(3600);
        for _ in 0..15 {
            sim.step_once();
        }
        sim.publish(ff, false);
        assert!(sim.last_frame.pictures.sent(TAG_FILMS).is_none() && sim.last_frame.pictures.sent(TAG_LIGHT).is_none());
        assert!(Arc::ptr_eq(sim.last_frame.pictures.held(TAG_FILMS), &held));
        // step 70, no further crossing: the next frame that may carry pictures carries the films
        for _ in 0..5 {
            sim.step_once();
        }
        sim.opts.picture_gap = Duration::ZERO;
        sim.publish(ff, false);
        assert!(sim.last_frame.pictures.sent(TAG_FILMS).is_some(), "the films owed since step 60 were not sent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_burst_of_commands_is_saved_once_and_answered_after_the_save() {
        let dir = temp_dir("burst");
        let store = Store::open(&dir, 10).unwrap();
        let w = small_world();
        store.save_live(&w).unwrap();
        // set for live running before, so that the start itself writes no live file
        std::fs::write(dir.join(ADOPTED), json!({ "adopted": true }).to_string()).unwrap();
        // the five wait in the queue before the thread starts: one batch
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let commands = [
            Command::SetTempTarget { celsius: 27.0 },
            Command::SetAlkTarget { eq_m3: 3.0 },
            Command::SetCaTarget { mol_m3: 11.0 },
            Command::SetSkimmer { on: false },
            Command::SetUtcOffset { minutes: 60 },
        ];
        let replies: Vec<_> = commands
            .into_iter()
            .map(|c| {
                let (reply, answer) = oneshot::channel();
                tx.send((Request::Command(c), reply)).unwrap();
                answer
            })
            .collect();
        let before = store.live_saves();
        let h = spawn_on(w, store.clone(), TestClock::new(0), opts(), (tx, rx));
        for answer in replies {
            assert_eq!(answer.blocking_recv().unwrap(), Ok(json!({ "step": 0, "saved": true })));
        }
        // answered after one save that holds all five, as a restart after a kill reads it
        assert_eq!(store.live_saves() - before, 1);
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.equip.heater.target_c, 27.0);
        assert_eq!(w.equip.doser.alk_target, 3.0);
        assert_eq!(w.equip.doser.ca_target, 11.0);
        assert!(!w.equip.skimmer.on);
        assert_eq!(w.clock.utc_offset_min, 60);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_ends_the_thread_and_saves_even_with_a_full_queue() {
        let dir = temp_dir("stop-full");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        // a fast forward keeps the thread at its steps, so that the queue can be filled
        assert!(ask(&h, Request::FastForward { days: 5, plan: FastForwardPlan::default() }).is_ok());
        wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { done, .. } if done > 0));
        let mut waiting = Vec::new();
        let full = (0..1_000_000).any(|_| {
            let mut reply = h.ask(Request::Inspect(Question::Cell { x: 0, y: 0 }));
            match reply.try_recv() {
                Ok(Err(ReplyError::Busy)) => true,
                _ => {
                    waiting.push(reply);
                    false
                }
            }
        });
        assert!(full, "the queue was filled");
        h.stop();
        assert!(h.finished().wait(Duration::from_secs(60)), "the thread ends");
        let (w, _) = store.load_live().expect("the saved world loads");
        assert_eq!(w.step, 0, "less than a whole day run: the tank is as it was");
        h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_during_a_fast_forward_restores_and_saves() {
        let dir = temp_dir("ff-flag");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let setting = Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 };
        assert!(ask(&h, Request::Command(setting)).is_ok());
        assert!(ask(&h, Request::FastForward { days: 5, plan: FastForwardPlan::default() }).is_ok());
        wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { done, .. } if done > 0));
        h.stop();
        assert!(h.finished().wait(Duration::from_secs(60)), "the thread ends");
        h.join();
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (0, 0));
        assert_eq!(w.equip.changer.every_days, 3.0);
        assert!(has_note(&store, "stopped after"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_reaches_a_thread_that_waits_for_the_next_step() {
        let dir = temp_dir("stop-idle");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        h.stop();
        assert!(h.finished().wait(Duration::from_secs(5)), "the thread ends within seconds");
        h.join();
        assert!(store.load_live().is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_is_on_disk_when_shutdown_is_answered() {
        let dir = temp_dir("log-flush");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        clock.advance(70);
        wait_step(&h, 7);
        assert!(ask(&h, Request::Shutdown).is_ok());
        // before the thread is joined
        let rows = log_rows(&store);
        let chem: Vec<&Value> = rows.iter().filter(|r| r["kind"] == "chem").map(|r| &r["step"]).collect();
        assert_eq!(chem, vec![&json!(0), &json!(6)]);
        assert!(has_note(&store, "resumed at step 0"));
        h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn adoption_turns_automatic_maintenance_off_once() {
        let dir = temp_dir("adopt");
        let clock = TestClock::new(0);
        let mut w = small_world();
        w.equip.feeder.times_s = vec![3600];
        assert!(w.equip.changer.every_days > 0.0);
        let (store, h) = start(&dir, w, &clock, opts());
        stop(h);
        let marker: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("server.json")).unwrap()).unwrap();
        assert_eq!(marker["adopted"], true);
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.equip.changer.every_days, 0.0);
        assert!(w.equip.feeder.times_s.is_empty());
        // the key holder turns the changer on again; a later start leaves it so
        let h = spawn(w, store.clone(), clock.clone(), opts());
        let cmd = Command::SetWaterChanger { every_days: 7.0, fraction: 0.1 };
        assert_eq!(ask(&h, Request::Command(cmd)), Ok(json!({ "step": 0, "saved": true })));
        stop(h);
        let (w, _) = store.load_live().unwrap();
        let h = spawn(w, store.clone(), clock.clone(), opts());
        // joining without a shutdown also saves
        h.join();
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.equip.changer.every_days, 7.0);
        // each adoption command and the key holder's are in the log once the steps run
        let h = spawn(w, store.clone(), clock.clone(), opts());
        clock.advance(10);
        wait_step(&h, 1);
        stop(h);
        let texts: Vec<String> = log_rows(&store)
            .iter()
            .filter(|r| r["kind"] == "event")
            .map(|r| r["event"]["Command"]["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(texts.len(), 3, "{texts:?}");
        assert!(texts[0].starts_with("SetWaterChanger") && texts[1].starts_with("SetFeeder"), "{texts:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn who_stands_at_the_glass_is_logged_but_not_saved_at_once() {
        let dir = temp_dir("presence");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        assert_eq!(ask(&h, Request::Command(Command::Presence { x: 3, y: 4 })), Ok(json!({ "step": 0, "saved": false })));
        clock.advance(10);
        wait_step(&h, 1);
        stop(h);
        let logged = |r: &Value| r["event"]["Command"]["text"].as_str().is_some_and(|t| t.starts_with("Presence"));
        assert!(log_rows(&store).iter().any(logged));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_is_logged_with_its_step() {
        let dir = temp_dir("command");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        clock.advance(30);
        wait_step(&h, 3);
        assert_eq!(ask(&h, Request::Command(Command::Feed { grams: 0.1 })), Ok(json!({ "step": 3, "saved": true })));
        clock.advance(10);
        let f = wait_step(&h, 4);
        // viewers get the event too
        assert!(f.events.iter().any(|e| matches!(e, reef_core::Event::Command { step: 3, .. })), "{:?}", f.events);
        stop(h);
        let rows = log_rows(&store);
        let fed = rows.iter().find(|r| {
            r["kind"] == "event" && r["event"]["Command"]["text"].as_str().is_some_and(|t| t.starts_with("Feed"))
        });
        assert_eq!(fed.expect("a feed event")["step"], 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_command_changes_nothing() {
        let dir = temp_dir("bad-command");
        let clock = TestClock::new(0);
        let w = small_world();
        let mut twin = w.clone();
        maintenance::adopt_for_live(&mut twin);
        let (store, h) = start(&dir, w, &clock, opts());
        match ask(&h, Request::Command(Command::Feed { grams: 1e6 })) {
            Err(ReplyError::BadRequest(text)) => assert!(text.contains("feed grams"), "{text}"),
            other => panic!("{other:?}"),
        }
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert!(w.to_bytes() == twin.to_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fast_forward_under_way_refuses_the_controls_and_shows_its_rules() {
        let dir = temp_dir("ff-under-way");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let setting = Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 };
        assert!(ask(&h, Request::Command(setting)).is_ok());
        assert!(matches!(
            ask(&h, Request::FastForward { days: 0, plan: FastForwardPlan::default() }),
            Err(ReplyError::BadRequest(_))
        ));
        assert!(matches!(
            ask(&h, Request::FastForward { days: 3651, plan: FastForwardPlan::default() }),
            Err(ReplyError::BadRequest(_))
        ));
        assert_eq!(
            ask(&h, Request::FastForward { days: 2, plan: FastForwardPlan::default() }),
            Ok(json!({ "days": 2 }))
        );
        // while it runs: no other fast forward, no commands, no rollback; questions are answered
        assert!(matches!(
            ask(&h, Request::FastForward { days: 1, plan: FastForwardPlan::default() }),
            Err(ReplyError::Conflict(_))
        ));
        assert!(matches!(ask(&h, Request::Command(Command::Feed { grams: 0.1 })), Err(ReplyError::Conflict(_))));
        assert!(matches!(ask(&h, Request::Rollback { day: 0 }), Err(ReplyError::Conflict(_))));
        let id = h.frames().borrow().strains[0].id;
        assert!(ask(&h, Request::Inspect(Question::Strain { id })).is_ok());
        // the equipment answer says the fast forward's rules are in force, not the key holder's
        let equip = ask(&h, Request::Inspect(Question::Equipment)).unwrap();
        assert_eq!(equip["fast_forward"], true);
        assert_ne!(equip["changer"]["every_days"], 3.0);
        let running = wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { .. }));
        assert!(matches!(running.mode, Mode::FastForward { total: 17280, .. }));
        // stopped long before a whole day: the tank as it was, with the key holder's settings
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert_eq!((w.step, w.clock.start_unix_s), (0, 0));
        assert_eq!(w.equip.changer, reef_core::equipment::WaterChanger { every_days: 3.0, fraction: 0.05 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "long: a fast forward of two real days ends in live running with the clock back two days, a copy of each day and the key holder's settings"]
    fn fast_forward_runs_whole_days_and_restores() {
        let dir = temp_dir("ff");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        let setting = Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 };
        assert!(ask(&h, Request::Command(setting)).is_ok());
        assert!(matches!(
            ask(&h, Request::FastForward { days: 0, plan: FastForwardPlan::default() }),
            Err(ReplyError::BadRequest(_))
        ));
        assert!(matches!(
            ask(&h, Request::FastForward { days: 3651, plan: FastForwardPlan::default() }),
            Err(ReplyError::BadRequest(_))
        ));
        assert_eq!(
            ask(&h, Request::FastForward { days: 2, plan: FastForwardPlan::default() }),
            Ok(json!({ "days": 2 }))
        );
        // while it runs: no other fast forward, no commands, no rollback; questions are answered
        assert!(matches!(
            ask(&h, Request::FastForward { days: 1, plan: FastForwardPlan::default() }),
            Err(ReplyError::Conflict(_))
        ));
        assert!(matches!(ask(&h, Request::Command(Command::Feed { grams: 0.1 })), Err(ReplyError::Conflict(_))));
        assert!(matches!(ask(&h, Request::Rollback { day: 0 }), Err(ReplyError::Conflict(_))));
        let id = h.frames().borrow().strains[0].id;
        assert!(ask(&h, Request::Inspect(Question::Strain { id })).is_ok());
        // the equipment answer says the fast forward's rules are in force, not the key holder's
        let equip = ask(&h, Request::Inspect(Question::Equipment)).unwrap();
        assert_eq!(equip["fast_forward"], true);
        assert_ne!(equip["changer"]["every_days"], 3.0);
        let running = wait_for(&h, 30, |f| matches!(f.mode, Mode::FastForward { .. }));
        assert!(matches!(running.mode, Mode::FastForward { total: 17280, .. }));
        wait_for(&h, 600, |f| f.mode == Mode::Live && f.step == 2 * STEPS_PER_DAY);
        stays_at(&h, 2 * STEPS_PER_DAY);
        let equip = ask(&h, Request::Inspect(Question::Equipment)).unwrap();
        assert_eq!(equip["fast_forward"], false);
        assert_eq!(equip["changer"]["every_days"], 3.0);
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.step, 2 * STEPS_PER_DAY);
        // the time of day is unchanged: the clock went back by the two days
        assert_eq!(w.clock.start_unix_s, -2 * DAY_S);
        assert_eq!(w.equip.changer, reef_core::equipment::WaterChanger { every_days: 3.0, fraction: 0.05 });
        assert!(w.equip.feeder.times_s.is_empty());
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![1, 2]);
        // the copies hold the key holder's settings too
        assert_eq!(store.load_copy(1).unwrap().equip.changer.every_days, 3.0);
        assert!(has_note(&store, "fast forward of 2 days"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "long: a fast forward of two real days gives byte for byte the tank of the same two days run offline"]
    fn fast_forward_matches_an_offline_run() {
        let dir = temp_dir("ff-twin");
        let clock = TestClock::new(0);
        let w = small_world();
        let mut twin = w.clone();
        let (store, h) = start(&dir, w, &clock, opts());
        assert!(ask(&h, Request::FastForward { days: 2, plan: FastForwardPlan::default() }).is_ok());
        // the twin runs meanwhile
        maintenance::adopt_for_live(&mut twin);
        let saved = maintenance::fast_forward_rules(&mut twin, &FastForwardPlan::default());
        for _ in 0..2 * STEPS_PER_DAY {
            twin.drain_events();
            twin.step();
        }
        maintenance::restore(&mut twin, saved);
        twin.shift_clock(-2 * DAY_S);
        wait_for(&h, 600, |f| f.mode == Mode::Live && f.step == 2 * STEPS_PER_DAY);
        stop(h);
        let (w, _) = store.load_live().unwrap();
        assert!(w.to_bytes() == twin.to_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A tank on the first step of day 1, its copy saved, and the clock at its time.
    fn on_day_one(dir: &Path) -> (World, TestClock) {
        let mut w = small_world();
        w.step = STEPS_PER_DAY;
        Store::open(dir, 10).unwrap().save_copy(&w).unwrap();
        (w, TestClock::new(DAY_S))
    }

    #[test]
    fn rollback_replaces_the_tank() {
        let dir = temp_dir("rollback");
        let (w, clock) = on_day_one(&dir);
        let mut twin = w.clone();
        let (store, h) = start(&dir, w, &clock, opts());
        clock.advance(50);
        wait_step(&h, STEPS_PER_DAY + 5);
        assert!(ask(&h, Request::Command(Command::Feed { grams: 0.1 })).is_ok());
        assert_eq!(ask(&h, Request::Rollback { day: 1 }), Ok(json!({ "step": STEPS_PER_DAY })));
        // re-anchored: the five steps since are run again, without the feeding
        wait_step(&h, STEPS_PER_DAY + 5);
        stays_at(&h, STEPS_PER_DAY + 5);
        stop(h);
        let texts: Vec<String> =
            log_rows(&store).iter().filter_map(|r| r["event"]["Command"]["text"].as_str().map(String::from)).collect();
        assert!(texts.iter().any(|t| t.starts_with("Rollback")), "{texts:?}");
        for _ in 0..5 {
            twin.drain_events();
            twin.step();
        }
        let (w, _) = store.load_live().unwrap();
        assert!(w.to_bytes() == twin.to_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rollback_sets_later_copies_aside_and_a_lost_live_file_falls_back_below_it() {
        let dir = temp_dir("rollback-aside");
        let (w, clock) = on_day_one(&dir);
        let store = Store::open(&dir, 10).unwrap();
        for day in [2, 3] {
            let mut later = w.clone();
            later.step = day * STEPS_PER_DAY;
            store.save_copy(&later).unwrap();
        }
        let (store, h) = start(&dir, w, &clock, opts());
        assert_eq!(ask(&h, Request::Rollback { day: 1 }), Ok(json!({ "step": STEPS_PER_DAY })));
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![1]);
        assert!(has_note(&store, "2 copies of days after 1 moved to copies/abandoned"));
        stop(h);
        std::fs::remove_file(dir.join("world.reef")).unwrap();
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, STEPS_PER_DAY);
        assert!(note.unwrap().contains("copy of day 1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rollback_whose_save_fails_leaves_the_later_copies_in_place() {
        let dir = temp_dir("rollback-unsaved");
        let (w, clock) = on_day_one(&dir);
        let store = Store::open(&dir, 10).unwrap();
        for day in [2, 3] {
            let mut later = w.clone();
            later.step = day * STEPS_PER_DAY;
            store.save_copy(&later).unwrap();
        }
        let (store, h) = start(&dir, w, &clock, opts());
        settled(&h);
        let live = dir.join("world.reef");
        std::fs::remove_file(&live).unwrap();
        std::fs::create_dir(&live).unwrap();
        assert_eq!(ask(&h, Request::Rollback { day: 1 }), Ok(json!({ "step": STEPS_PER_DAY })));
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![1, 2, 3]);
        assert!(has_note(&store, "copies of days after 1 left in place"));
        std::fs::remove_dir(&live).unwrap();
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_rollback_leaves_the_tank_alone() {
        let dir = temp_dir("bad-rollback");
        let (w, clock) = on_day_one(&dir);
        std::fs::write(dir.join("copies").join("day-000001.reef"), b"junk").unwrap();
        let (_store, h) = start(&dir, w, &clock, opts());
        clock.advance(20);
        wait_step(&h, STEPS_PER_DAY + 2);
        assert!(matches!(ask(&h, Request::Rollback { day: 1 }), Err(ReplyError::Failed(_))));
        assert!(matches!(ask(&h, Request::Rollback { day: 99 }), Err(ReplyError::Failed(_))));
        clock.advance(10);
        wait_step(&h, STEPS_PER_DAY + 3);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_queue_answers_busy() {
        // a queue that nobody drains
        let (requests, queue) = mpsc::sync_channel(QUEUE);
        let (_tx, frames) = watch::channel(Arc::new(Frame::of(&small_world(), None, Mode::Live, Vec::new())));
        let h = SimHandle {
            requests,
            frames,
            thread: std::thread::spawn(|| {}),
            finished: Finished::default(),
            stop: Arc::default(),
        };
        let mut replies: Vec<_> = (0..QUEUE + 1).map(|_| h.ask(Request::Shutdown)).collect();
        let last = replies.pop().unwrap();
        assert_eq!(last.blocking_recv().unwrap(), Err(ReplyError::Busy));
        // the others wait in the queue
        assert!(replies.iter_mut().all(|r| r.try_recv().is_err()));
        drop(queue);
        h.join();
    }

    #[test]
    fn a_stopped_thread_answers_at_once() {
        let dir = temp_dir("stopped");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        assert!(ask(&h, Request::Shutdown).is_ok());
        // the thread has ended once its frame sender is gone
        let mut rx = h.frames();
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        rt.block_on(async { while rx.changed().await.is_ok() {} });
        assert!(matches!(ask(&h, Request::Command(Command::Feed { grams: 0.1 })), Err(ReplyError::Failed(_))));
        h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_save_is_reported_and_retried() {
        let dir = temp_dir("failed-save");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, SimOptions { save_every_s: 1, ..opts() });
        settled(&h);
        let live = dir.join("world.reef");
        std::fs::remove_file(&live).unwrap();
        std::fs::create_dir(&live).unwrap();
        clock.advance(10);
        let f = wait_for(&h, 10, |f| f.storage_error.is_some());
        assert!(f.storage_error.as_ref().unwrap().contains("world.reef"));
        // it keeps running
        clock.advance(10);
        wait_for(&h, 10, |f| f.step == 2 && f.storage_error.is_some());
        std::fs::remove_dir(&live).unwrap();
        wait_for(&h, 10, |f| f.storage_error.is_none());
        assert_eq!(store.load_live().unwrap().0.step, 2);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_whose_save_fails_is_answered_unsaved() {
        let dir = temp_dir("command-unsaved");
        let clock = TestClock::new(0);
        let (store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        let live = dir.join("world.reef");
        std::fs::remove_file(&live).unwrap();
        std::fs::create_dir(&live).unwrap();
        let cmd = Command::SetTempTarget { celsius: 27.0 };
        assert_eq!(ask(&h, Request::Command(cmd)), Ok(json!({ "step": 0, "saved": false })));
        // the command stays applied, and is saved once the live file can be written again
        std::fs::remove_dir(&live).unwrap();
        let cmd = Command::SetAlkTarget { eq_m3: 3.0 };
        assert_eq!(ask(&h, Request::Command(cmd)), Ok(json!({ "step": 0, "saved": true })));
        let (w, _) = store.load_live().unwrap();
        assert_eq!(w.equip.heater.target_c, 27.0);
        assert_eq!(w.equip.doser.alk_target, 3.0);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_is_saved_when_only_the_copy_fails() {
        let dir = temp_dir("command-copy-fails");
        let store = Store::open(&dir, 10).unwrap();
        // the last step of day 0, and no folder for copies: the copy of day 1 cannot be made
        let mut w = small_world();
        w.step = STEPS_PER_DAY - 1;
        store.save_live(&w).unwrap();
        std::fs::remove_dir_all(dir.join("copies")).unwrap();
        std::fs::write(dir.join("copies"), b"not a folder").unwrap();
        let clock = TestClock::new(DAY_S - 10);
        let h = spawn(w, store.clone(), clock.clone(), opts());
        settled(&h);
        clock.advance(10);
        let f = wait_for(&h, 10, |f| f.step == STEPS_PER_DAY);
        // the copy waits for the day's solve of the water beside the tank
        let f = if f.storage_error.is_some() { f } else { wait_for(&h, 300, |f| f.storage_error.is_some()) };
        assert!(f.storage_error.as_ref().unwrap().contains("day-000001"), "{:?}", f.storage_error);
        let cmd = Command::SetTempTarget { celsius: 27.0 };
        assert_eq!(ask(&h, Request::Command(cmd)), Ok(json!({ "step": STEPS_PER_DAY, "saved": true })));
        assert_eq!(store.load_live().unwrap().0.equip.heater.target_c, 27.0);
        // the copies' folder back, so that the exit save succeeds
        std::fs::remove_file(dir.join("copies")).unwrap();
        std::fs::create_dir(dir.join("copies")).unwrap();
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_is_saved_when_only_the_adoption_record_fails() {
        let dir = temp_dir("command-record-fails");
        let store = Store::open(&dir, 10).unwrap();
        let w = small_world();
        store.save_live(&w).unwrap();
        // the record of adoption cannot be written: its temporary file's name is a folder
        std::fs::create_dir(dir.join("server.json.tmp")).unwrap();
        let clock = TestClock::new(0);
        let h = spawn(w, store.clone(), clock.clone(), opts());
        settled(&h);
        let cmd = Command::SetTempTarget { celsius: 27.0 };
        assert_eq!(ask(&h, Request::Command(cmd)), Ok(json!({ "step": 0, "saved": true })));
        assert_eq!(store.load_live().unwrap().0.equip.heater.target_c, 27.0);
        // the trouble shows in the frames
        clock.advance(10);
        wait_for(&h, 10, |f| f.storage_error.as_ref().is_some_and(|e| e.contains("server.json")));
        std::fs::remove_dir(dir.join("server.json.tmp")).unwrap();
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_exit_save_is_reported() {
        let dir = temp_dir("exit-save-fails");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        let live = dir.join("world.reef");
        std::fs::remove_file(&live).unwrap();
        std::fs::create_dir(&live).unwrap();
        let finished = h.finished();
        h.stop();
        assert!(finished.wait(Duration::from_secs(10)));
        let err = finished.exit_save().expect_err("the save cannot succeed");
        assert!(err.contains("world.reef"), "{err}");
        h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_good_exit_save_reports_ok() {
        let dir = temp_dir("exit-save-ok");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        settled(&h);
        let finished = h.finished();
        h.stop();
        assert!(finished.wait(Duration::from_secs(10)));
        assert_eq!(finished.exit_save(), Ok(()));
        h.join();
        // the same through a shutdown request
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        let finished = h.finished();
        assert!(ask(&h, Request::Shutdown).is_ok());
        assert!(finished.wait(Duration::from_secs(10)));
        assert_eq!(finished.exit_save(), Ok(()));
        h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_finished_flag_is_set_when_the_thread_ends() {
        let dir = temp_dir("finished");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        let finished = h.finished();
        assert!(!finished.wait(Duration::from_millis(50)));
        stop(h);
        assert!(finished.wait(Duration::ZERO));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_inspector_tells_not_found_from_bad_requests() {
        let dir = temp_dir("inspect");
        let clock = TestClock::new(0);
        let (_store, h) = start(&dir, small_world(), &clock, opts());
        assert!(ask(&h, Request::Inspect(Question::Cell { x: 3, y: 3 })).is_ok());
        assert!(matches!(ask(&h, Request::Inspect(Question::Strain { id: 99_999 })), Err(ReplyError::NotFound(_))));
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_species_are_judged_by_is_kept_until_the_tank_changes() {
        let dir = temp_dir("known");
        let store = Store::open(&dir, 10).unwrap();
        let world = small_world();
        let first = Arc::new(Frame::of(&world, None, Mode::Live, Vec::new()));
        let (frames_tx, _frames) = watch::channel(first.clone());
        let (_requests, queue) = mpsc::sync_channel(QUEUE);
        let mut sim = Sim::new(
            world,
            store,
            TestClock::new(0),
            opts(),
            queue,
            frames_tx,
            first,
            Arc::default(),
            Finished::default(),
        );
        let q = Question::Species { name: "pulsing_xenia".into() };
        let standable = |sim: &mut Sim<TestClock>| sim.inspect(&q, false).unwrap()["places"]["standable"].clone();
        let made = standable(&mut sim);
        // a mark in the kept counts shows whether the next answer is judged by them
        sim.known.as_mut().unwrap().known.places[1].standable = 777_777;
        assert_eq!(standable(&mut sim), 777_777);
        // a step with the shapes and kinds as they were keeps them
        sim.step_once();
        sim.publish(Mode::Live, false);
        assert_eq!(standable(&mut sim), 777_777);
        // the lamp's settings change the noon light
        sim.command(Command::SetLampLevelCap { channel: 0, cap: 0.5 }).unwrap();
        assert_eq!(standable(&mut sim), made);
        sim.known.as_mut().unwrap().known.places[1].standable = 777_777;
        // new shapes: the frame's picture is another allocation
        let mut frame = (*sim.last_frame).clone();
        frame.pictures.set(TAG_SHAPES, Arc::new(Vec::new()));
        sim.last_frame = Arc::new(frame);
        assert_eq!(standable(&mut sim), made);
        // during a fast forward the kept values answer, whatever changed
        sim.known.as_mut().unwrap().known.places[1].standable = 777_777;
        sim.command(Command::SetLampLevelCap { channel: 0, cap: 0.25 }).unwrap();
        assert_eq!(sim.inspect(&q, true).unwrap()["places"]["standable"], 777_777);
        // unless nothing is kept yet
        sim.known = None;
        assert_eq!(sim.inspect(&q, true).unwrap()["places"]["standable"], made);
        // a species the tank does not have is not found before anything is made
        sim.known = None;
        let stranger = Question::Fit { name: "a_stranger".into(), layer: reef_core::config::Layer::Rock, x: 3, y: 3 };
        assert!(matches!(sim.inspect(&stranger, false), Err(ReplyError::NotFound(_))));
        assert!(sim.known.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_field_is_solved_aside_and_applied_on_time() {
        let dir = temp_dir("flow-aside");
        let mut w = small_world();
        w.step = reef_core::world::FLOW_AT;
        let clock = TestClock::new(w.clock.start_unix_s + w.step as i64 * STEP_S);
        let apply_at = w.step + 1 + w.params.hydro.apply_after_steps;
        let mut twin = w.clone();
        let (store, h) = start(&dir, w, &clock, opts());
        settled(&h);
        clock.advance((apply_at + 2 - twin.step) as i64 * STEP_S);
        wait_for(&h, 600, |f| f.step == apply_at + 2);
        stop(h);
        assert!(has_note(&store, "solved beside the tank"), "the solve ran on its own thread");
        maintenance::adopt_for_live(&mut twin);
        while twin.step < apply_at + 2 {
            twin.drain_events();
            twin.step();
        }
        let (live, _) = store.load_live().unwrap();
        assert!(live.current == twin.current, "the field took effect as the tank's own solve would");
        assert!(live.to_bytes() == twin.to_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }


    #[test]
    fn a_command_while_the_water_is_solved_waits_for_its_save_not_the_tank() {
        let dir = temp_dir("command-in-window");
        let mut w = small_world();
        w.step = reef_core::world::FLOW_AT;
        let first = w.step;
        let clock = TestClock::new(w.clock.start_unix_s + first as i64 * STEP_S);
        let opts = SimOptions { solve_delay: Duration::from_secs(5), ..opts() };
        let (store, h) = start(&dir, w, &clock, opts);
        settled(&h);
        // the day ends: the day's solve starts beside the tank and takes its time
        clock.advance(STEP_S);
        wait_step(&h, first + 1);
        let answer = h.ask(Request::Command(Command::SetTempTarget { celsius: 27.0 }));
        // the tank goes on meanwhile
        clock.advance(5 * STEP_S);
        wait_for(&h, 2, |f| f.step == first + 6);
        // and the command is saved once the solve is in
        let reply = answer.blocking_recv().expect("the thread answers").unwrap();
        assert_eq!(reply["saved"], true, "{reply}");
        assert_eq!(store.load_live().unwrap().0.equip.heater.target_c, 27.0);
        stop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

}
