//! Routes, the websocket fan-out, the cap on viewers and the key holder's controls.
//!
//! One task watches the simulation's frames, encodes each frame once and hands the messages
//! to every viewer through a bounded broadcast channel. A viewer that falls behind the
//! channel, or whose socket does not take a message in time, is closed; nobody else waits
//! for it, and the simulation never waits for any of this.
//!
//! The controls (`/api/command`, `/api/fast-forward`, `/api/rollback`, `/api/copies`) are
//! checked in this order before a byte of the body is read: a stated body length over
//! `MAX_BODY` (413), a configured key (401), the key, compared on every request; the right key
//! passes, a wrong or missing one is 429 while the throttle is closed and otherwise counted
//! and 401 (see `auth`). A body of no stated length is cut off at `MAX_BODY` while it is read
//! (413).
//!
//! The public questions (`/api/cell`, `/api/strain/{id}`, `/api/colony/{id}`, `/api/animal/{id}`, `/api/patch`,
//! `/api/layer/NAME`, `/api/equipment`, `/api/advice`, `/api/history`) need no key. Each client may ask
//! `QUESTIONS_PER_S` a second. A client is its peer address, an IPv6 one by its /64. Behind a
//! reverse proxy every peer is the proxy, so with `behind_proxy` the client is the last entry of
//! `X-Forwarded-For`: the entry the fronting proxy appended itself. Earlier entries are whatever
//! the client sent and could be forged to buy a new budget with every request, so they are ignored.
//! A missing or unparsable header falls back to the peer. Set `behind_proxy` only when the server
//! is reachable through the proxy alone: otherwise anyone could name their own address in the
//! header. Questions waiting for the simulation are capped at `MAX_ASKING` and history reads at
//! `MAX_READING`, so that questions leave room in the simulation's request queue for the key
//! holder's commands.

use crate::serve::maintenance::{FastForwardPlan, FeedChoice, WaterChoice};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request as HttpRequest, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use include_dir::{Dir, include_dir};
use reef_core::Command;
use reef_core::config::Layer;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, watch};

use super::auth::{Key, Throttle};
use super::frame::Frame;
use super::inspect::{self, InspectError, Question};
use super::pictures::{self, TAG_CORAL_STATE, TAG_FILMS, TAG_KINDS, TAG_SHAPES, WIRE_ORDER};
use super::sim::{MAX_FAST_FORWARD_DAYS, ReplyError, Request, SimHandle, WallClock};
use super::store::Store;
use super::wire;

/// Frames a viewer may fall behind before it is closed.
pub const BROADCAST_CAPACITY: usize = 8;
/// Longest wait for one message to go out to a viewer before it is closed.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// Told to viewers refused for being one too many: seconds to wait before trying again.
pub const RETRY_AFTER_S: u32 = 30;
/// Close code for a viewer refused because the server is full ("try again later").
pub const CLOSE_FULL: u16 = 1013;
/// Close code for a viewer that fell more than `BROADCAST_CAPACITY` frames behind.
pub const CLOSE_LAGGING: u16 = 4001;
/// Close code for viewers when the simulation has stopped ("going away").
pub const CLOSE_STOPPED: u16 = 1001;
/// Longest wait for a refusal or a close frame to go out; the socket is dropped after it.
const CLOSE_WAIT: Duration = Duration::from_secs(2);
/// Viewers have nothing to say; what they send is read, limited to this, and ignored.
pub(super) const MAX_VIEWER_MESSAGE: usize = 1024;
/// The largest body a control request may have.
pub const MAX_BODY: usize = 16 * 1024;
/// Told to a key holder whose request found the simulation's queue full.
const BUSY_RETRY_AFTER_S: &str = "1";
/// Questions one client address may ask in a second, across the inspector routes.
pub const QUESTIONS_PER_S: usize = 4;
/// Client addresses the limit remembers at once.
pub const MAX_CLIENTS: usize = 10_000;
/// Questions of the simulation in flight at once, server-wide: half its request queue.
pub const MAX_ASKING: usize = 32;
/// History reads at once, server-wide.
pub const MAX_READING: usize = 2;
const CONTROLS_OFF: &str = "controls are disabled: no access key is set";
const WRONG_KEY: &str = "the right access key is needed";

static CLIENT: Dir = include_dir!("$CARGO_MANIFEST_DIR/client");

#[derive(Clone, Debug)]
pub struct StreamOptions {
    pub broadcast_capacity: usize,
    pub send_timeout: Duration,
}

impl Default for StreamOptions {
    fn default() -> StreamOptions {
        StreamOptions { broadcast_capacity: BROADCAST_CAPACITY, send_timeout: SEND_TIMEOUT }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub sim: Arc<SimHandle>,
    /// The hello message, encoded.
    pub hello: Arc<String>,
    pub max_viewers: usize,
    pub store: Store,
    pub store_log_dir: PathBuf,
    pub stream: Stream,
    /// The access key; without one the controls are off.
    pub key: Option<Key>,
    pub throttle: Arc<Throttle>,
    /// The per-client limit on the public questions.
    pub questions: Arc<QuestionLimit>,
    /// Whether the clients of the questions are named by `X-Forwarded-For`; see the module's notes.
    pub behind_proxy: bool,
    /// Questions waiting for the simulation's reply, and history reads under way.
    pub asking: Gate,
    pub reading: Gate,
    /// Per-completed-day summary cache for `/api/living`.
    pub living_cache: Arc<super::living::LivingCache>,
}

/// What a viewer joining the frames gets: the latest full state's messages and the channel of
/// the frames after it.
type Joined = (Vec<Message>, broadcast::Receiver<Arc<Vec<Message>>>);

impl AppState {
    /// Starts the fan-out on the simulation's frames; needs a tokio runtime. `clock` is the
    /// simulation's, for the throttle on wrong keys.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sim: Arc<SimHandle>,
        hello: Arc<String>,
        max_viewers: usize,
        store: Store,
        key: Option<Key>,
        clock: Arc<dyn WallClock + Sync>,
        opts: StreamOptions,
        questions: QuestionLimit,
        behind_proxy: bool,
    ) -> AppState {
        let stream = Stream::start(sim.frames(), opts);
        let store_log_dir = store.log_dir();
        AppState {
            sim,
            hello,
            max_viewers,
            store,
            store_log_dir,
            stream,
            key,
            throttle: Arc::new(Throttle::new(clock)),
            questions: Arc::new(questions),
            behind_proxy,
            asking: Gate::new(MAX_ASKING),
            reading: Gate::new(MAX_READING),
            living_cache: Arc::new(super::living::LivingCache::new()),
        }
    }
}

pub fn router(app: AppState) -> Router {
    let controls = Router::new()
        .route("/api/command", post(command))
        .route("/api/fast-forward", post(fast_forward))
        .route("/api/rollback", post(rollback))
        .route("/api/copies", get(copies))
        .route_layer(middleware::from_fn_with_state(app.clone(), authorize))
        .layer(DefaultBodyLimit::max(MAX_BODY));
    // Public: no key, and nothing of the wrong-key throttle; only the per-client limit.
    let questions = Router::new()
        .route("/api/cell", get(cell))
        .route("/api/strain/{id}", get(strain))
        .route("/api/colony/{id}", get(colony))
        .route("/api/animal/{id}", get(animal))
        .route("/api/patch", get(patch))
        .route("/api/species", get(species_list))
        .route("/api/species/{name}", get(species))
        .route("/api/species/{name}/fit", get(fit))
        .route("/api/species/{name}/places", get(species_places))
        .route("/api/history", get(history))
        .route("/api/layer/{name}", get(layer))
        .route("/api/equipment", get(equipment))
        .route("/api/advice", get(advice))
        .route("/api/living", get(living))
        .route_layer(middleware::from_fn_with_state(app.clone(), limit_questions));
    Router::new()
        .merge(controls)
        .merge(questions)
        .route("/api/state", get(state))
        .route("/stream", get(stream))
        .route("/", get(file))
        .route("/{*path}", get(file))
        .with_state(app)
}

/// The fan-out: the latest full state, the channel to the viewers and the count of them.
#[derive(Clone)]
pub struct Stream {
    inner: Arc<Inner>,
}

struct Inner {
    latest: Mutex<Latest>,
    viewers: AtomicUsize,
    opts: StreamOptions,
}

/// What a joining viewer is sent, and the channel it then follows. Changed together, under
/// one lock, so that a viewer joins between two frames and misses none.
struct Latest {
    frame: Arc<Frame>,
    /// The frame's text for `/api/state`: no pictures follow it.
    state: Utf8Bytes,
    /// The newest picture sent per tag (indexed by `tag - 1`), as messages.
    pictures: [Option<Bytes>; pictures::N_TAGS],
    /// Taken away when the frames end, which closes the channel.
    tx: Option<broadcast::Sender<Arc<Vec<Message>>>>,
}

impl Inner {
    fn latest(&self) -> MutexGuard<'_, Latest> {
        self.latest.lock().expect("the fan-out never panics holding the lock")
    }
}

/// The pictures viewers hold: those last sent to them, one per tag (indexed by `tag - 1`).
struct Held {
    pictures: [Arc<Vec<u8>>; pictures::N_TAGS],
}

impl Held {
    /// Nothing sent yet.
    fn none() -> Held {
        Held { pictures: std::array::from_fn(|_| Arc::new(Vec::new())) }
    }

    /// `frame`, with the pictures it names as held added where it does not carry them and
    /// viewers hold something else, as when the frame that carried them was skipped. Owed shapes
    /// bring the coral state with them, and owed kinds the films, even where viewers hold the
    /// same bytes: a client drops its state with new shapes and its films with new kinds (an
    /// empty one is what the client then holds, and need not be sent).
    /// Viewers then hold what the frame names.
    fn complete(&mut self, frame: Arc<Frame>) -> Arc<Frame> {
        let differs = |sent: &Arc<Vec<u8>>, held: &Arc<Vec<u8>>| !Arc::ptr_eq(sent, held) && **sent != **held;
        let owes = |t: u8| {
            frame.pictures.sent(t).is_none() && differs(&self.pictures[pictures::index(t)], frame.pictures.held(t))
        };
        let (shapes_owed, kinds_owed) = (owes(TAG_SHAPES), owes(TAG_KINDS));
        let owed: Vec<u8> = WIRE_ORDER
            .into_iter()
            .filter(|t| {
                owes(*t)
                    || (frame.pictures.sent(*t).is_none()
                        && !frame.pictures.held(*t).is_empty()
                        && ((*t == TAG_CORAL_STATE && shapes_owed) || (*t == TAG_FILMS && kinds_owed)))
            })
            .collect();
        for tag in WIRE_ORDER {
            self.pictures[pictures::index(tag)] = frame.pictures.held(tag).clone();
        }
        if owed.is_empty() {
            return frame;
        }
        let mut f = (*frame).clone();
        for tag in owed {
            let bytes = f.pictures.held(tag).clone();
            f.pictures.set(tag, bytes);
        }
        Arc::new(f)
    }
}

/// A frame as messages to viewers, its text for `/api/state`, and the pictures it carries.
fn encode(frame: &Frame) -> (Vec<Message>, Utf8Bytes, Vec<(u8, Bytes)>) {
    let encoded = wire::encode(frame);
    let pictures: Vec<(u8, Bytes)> = encoded.pictures.into_iter().map(|(t, b)| (t, Bytes::from(b))).collect();
    let mut msgs = vec![Message::Text(encoded.text.into())];
    msgs.extend(pictures.iter().map(|(_, b)| Message::Binary(b.clone())));
    let state = wire::encode_text(frame, &[]).into();
    (msgs, state, pictures)
}

impl Stream {
    /// Starts the fan-out at the newest frame. That frame need not carry the pictures; the
    /// ones it names as held are what viewers are to hold.
    fn start(mut frames: watch::Receiver<Arc<Frame>>, opts: StreamOptions) -> Stream {
        let mut held = Held::none();
        let first = held.complete(frames.borrow_and_update().clone());
        let (_, state, carried) = encode(&first);
        let mut pictures: [Option<Bytes>; pictures::N_TAGS] = Default::default();
        for (tag, bytes) in carried {
            pictures[pictures::index(tag)] = Some(bytes);
        }
        let (tx, _) = broadcast::channel(opts.broadcast_capacity.max(1));
        let inner = Arc::new(Inner {
            latest: Mutex::new(Latest { frame: first, state, pictures, tx: Some(tx) }),
            viewers: AtomicUsize::new(0),
            opts,
        });
        tokio::spawn(fan_out(frames, held, inner.clone()));
        Stream { inner }
    }

    /// Viewers connected now.
    pub fn viewers(&self) -> usize {
        self.inner.viewers.load(Ordering::SeqCst)
    }

    /// A seat for one more viewer, if there is one below `max`.
    fn take_seat(&self, max: usize) -> Option<Seat> {
        self.inner
            .viewers
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < max).then_some(n + 1))
            .ok()
            .map(|_| Seat(self.inner.clone()))
    }

    /// The messages of the latest full state, and the channel that follows them; `None` once
    /// the frames have ended. The pictures may be older than the frame (see `wire`).
    fn join(&self) -> Option<Joined> {
        let (frame, pictures, rx) = {
            let latest = self.inner.latest();
            let rx = latest.tx.as_ref()?.subscribe();
            (latest.frame.clone(), latest.pictures.clone(), rx)
        };
        // the frame's text again, saying that the pictures follow; small, once per viewer
        let follow: Vec<u8> = WIRE_ORDER.into_iter().filter(|t| pictures[pictures::index(*t)].is_some()).collect();
        let text = wire::encode_text(&frame, &follow);
        let mut msgs = vec![Message::Text(text.into())];
        msgs.extend(follow.iter().filter_map(|t| pictures[pictures::index(*t)].clone()).map(Message::Binary));
        Some((msgs, rx))
    }

    fn state_text(&self) -> Utf8Bytes {
        self.inner.latest().state.clone()
    }
}

/// One viewer's place under the cap, given back when dropped, however the viewer ends.
struct Seat(Arc<Inner>);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.viewers.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Encodes each frame once and sends it to all viewers.
///
/// The simulation replaces the frame it published, so frames can pass unseen here when they
/// come faster than they are encoded. The events of such a frame are lost to viewers; the
/// measurement log is their record. Its pictures are not lost: every frame names the pictures
/// viewers should hold (`Pictures::held`, the same allocation from one frame carrying the
/// picture to the next), so whenever that is not the picture last sent
/// here, it is sent with the frame seen (`Held::complete`). This needs no comparison of steps:
/// it holds after skipped frames, a rollback, or a fan-out started late.
async fn fan_out(mut frames: watch::Receiver<Arc<Frame>>, mut held: Held, inner: Arc<Inner>) {
    while frames.changed().await.is_ok() {
        let frame = held.complete(frames.borrow_and_update().clone());
        // compressing the pictures takes a while; keep it off the runtime's thread
        let to_encode = frame.clone();
        let Ok((msgs, state, carried)) = tokio::task::spawn_blocking(move || encode(&to_encode)).await else {
            break;
        };
        let mut latest = inner.latest();
        latest.frame = frame;
        latest.state = state;
        for (tag, bytes) in carried {
            latest.pictures[pictures::index(tag)] = Some(bytes);
        }
        if let Some(tx) = &latest.tx {
            // no viewers is not an error
            let _ = tx.send(Arc::new(msgs));
        }
    }
    // the simulation has stopped: close the channel, which ends every viewer
    inner.latest().tx = None;
}

async fn state(State(app): State<AppState>) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], app.stream.state_text().to_string()).into_response()
}

/// `GET /stream`. A browser cannot read the status of a refused websocket handshake, so a
/// viewer above the cap is upgraded all the same, without a seat or a place in the fan-out,
/// told `{"t":"full","retry_after_s":30}` and closed with `CLOSE_FULL` at once (`refuse`). A
/// request that is no upgrade is answered 503 with `Retry-After` while the server is full, and
/// refused as no upgrade otherwise.
async fn stream(State(app): State<AppState>, ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>) -> Response {
    // The seat is taken before the upgrade is answered and moves into the viewer's task;
    // when the upgrade fails, that task never starts and the seat is dropped with it.
    let seat = app.stream.take_seat(app.max_viewers);
    let ws = match ws {
        Ok(ws) => ws.max_message_size(MAX_VIEWER_MESSAGE).max_frame_size(MAX_VIEWER_MESSAGE),
        Err(_) if seat.is_none() => {
            let retry = RETRY_AFTER_S.to_string();
            return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, retry)], "too many viewers\n")
                .into_response();
        }
        Err(not_an_upgrade) => return not_an_upgrade.into_response(),
    };
    let Some(seat) = seat else {
        return ws.on_upgrade(refuse);
    };
    let hello = app.hello.clone();
    let stream = app.stream.clone();
    ws.on_upgrade(move |socket| viewer(socket, hello, stream, seat))
}

/// A viewer above the cap: one message saying so, the close, and the socket is dropped, within
/// twice `CLOSE_WAIT` (each of the two sends may take that long). It holds no seat and follows
/// no frames.
async fn refuse(mut socket: WebSocket) {
    let full = json!({ "t": "full", "retry_after_s": RETRY_AFTER_S }).to_string();
    if send(&mut socket, Message::Text(full.into()), CLOSE_WAIT).await {
        close(&mut socket, CLOSE_FULL, "full").await;
    }
}

/// Sends a close frame with `code` and `reason`, waiting at most `CLOSE_WAIT`; the caller then
/// drops the socket.
async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame { code, reason: reason.into() };
    send(socket, Message::Close(Some(frame)), CLOSE_WAIT).await;
}

/// One viewer: hello, the latest full state, then every frame until it falls behind (closed
/// with `CLOSE_LAGGING`), does not take a message in time (dropped: a close frame would not go
/// out either), goes away, or the frames end (closed with `CLOSE_STOPPED`).
async fn viewer(mut socket: WebSocket, hello: Arc<String>, stream: Stream, _seat: Seat) {
    let wait = stream.inner.opts.send_timeout;
    let Some((first, mut rx)) = stream.join() else {
        close(&mut socket, CLOSE_STOPPED, "stopped").await;
        return;
    };
    if !send(&mut socket, Message::Text((*hello).clone().into()), wait).await {
        return;
    }
    for msg in first {
        if !send(&mut socket, msg, wait).await {
            return;
        }
    }
    loop {
        tokio::select! {
            got = rx.recv() => match got {
                Ok(msgs) => {
                    for msg in msgs.iter() {
                        if !send(&mut socket, msg.clone(), wait).await {
                            return;
                        }
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    close(&mut socket, CLOSE_LAGGING, "lagging").await;
                    return;
                }
                Err(broadcast::error::RecvError::Closed) => {
                    close(&mut socket, CLOSE_STOPPED, "stopped").await;
                    return;
                }
            },
            got = socket.recv() => match got {
                Some(Ok(_)) => {}
                _ => return,
            },
        }
    }
}

/// Whether the message went out within `wait`.
async fn send(socket: &mut WebSocket, msg: Message, wait: Duration) -> bool {
    matches!(tokio::time::timeout(wait, socket.send(msg)).await, Ok(Ok(())))
}

/// A JSON error.
fn error(status: StatusCode, message: &str) -> Response {
    (status, axum::Json(json!({ "error": message }))).into_response()
}

/// The checks every control request passes before its body is read; see the module's notes.
async fn authorize(State(app): State<AppState>, req: HttpRequest, next: Next) -> Response {
    let stated = req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if stated.is_some_and(|n| n > MAX_BODY as u64) {
        return error(StatusCode::PAYLOAD_TOO_LARGE, &format!("the body may be at most {MAX_BODY} bytes"));
    }
    match check_key(app.key.as_ref(), &app.throttle, req.headers()) {
        Ok(()) => next.run(req).await,
        Err(refused) => refused,
    }
}

/// Whether the request's bearer is the access key; else the answer that refuses it: 401
/// without a key set or with a wrong one, 429 while the throttle on wrong keys is closed.
pub(super) fn check_key(key: Option<&Key>, throttle: &Throttle, headers: &HeaderMap) -> Result<(), Response> {
    let Some(key) = key else {
        return Err(error(StatusCode::UNAUTHORIZED, CONTROLS_OFF));
    };
    // compared on every request, a missing key too, before the throttle is asked
    if key.matches(presented(headers).unwrap_or("")) {
        return Ok(());
    }
    if let Some(left) = throttle.wrong_key() {
        let mut r = error(StatusCode::TOO_MANY_REQUESTS, "too many wrong keys; try again later");
        r.headers_mut().insert(header::RETRY_AFTER, left.into());
        return Err(r);
    }
    Err(error(StatusCode::UNAUTHORIZED, WRONG_KEY))
}

/// The bearer token of a request, if it has one.
fn presented(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, token) = value.split_once(|c: char| c.is_ascii_whitespace())?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token.trim())
}

/// The body as `T`; 400 when it is not.
fn parse<T: for<'de> Deserialize<'de>>(body: &Bytes) -> Result<T, Response> {
    serde_json::from_slice(body).map_err(|e| error(StatusCode::BAD_REQUEST, &format!("bad request body: {e}")))
}

/// Asks the simulation and answers with `ok` and its reply, or with the status for the error.
/// `failed` is the status for `ReplyError::Failed`.
/// `bad` is the status for `ReplyError::BadRequest`.
async fn ask(app: &AppState, request: Request, ok: StatusCode, failed: StatusCode, bad: StatusCode) -> Response {
    let Ok(reply) = app.sim.ask(request).await else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped");
    };
    match reply {
        Ok(value) => (ok, axum::Json(value)).into_response(),
        Err(e) => reply_error(&e, failed, bad),
    }
}

/// 503, asking to try again in a second.
fn busy() -> Response {
    let mut r = error(StatusCode::SERVICE_UNAVAILABLE, "the simulation is busy; try again");
    r.headers_mut().insert(header::RETRY_AFTER, header::HeaderValue::from_static(BUSY_RETRY_AFTER_S));
    r
}

/// `failed` and `bad` are the statuses for `ReplyError::Failed` and `BadRequest`: a command the
/// tank refuses is 422 (`bad`), a question that makes no sense is 400.
pub(super) fn reply_error(e: &ReplyError, failed: StatusCode, bad: StatusCode) -> Response {
    let status = match e {
        ReplyError::Busy => return busy(),
        ReplyError::NotFound(_) => StatusCode::NOT_FOUND,
        ReplyError::BadRequest(_) => bad,
        ReplyError::Conflict(_) => StatusCode::CONFLICT,
        ReplyError::Failed(_) => failed,
    };
    error(status, &e.to_string())
}

/// `POST /api/command`: a `Command`; `{"step": n, "saved": b}`, or 422 with why it was refused.
async fn command(State(app): State<AppState>, body: Bytes) -> Response {
    let cmd: Command = match parse(&body) {
        Ok(cmd) => cmd,
        Err(r) => return r,
    };
    ask(
        &app,
        Request::Command(cmd),
        StatusCode::OK,
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await
}

#[derive(Deserialize)]
struct FastForwardBody {
    days: u64,
    #[serde(default)]
    feeding: FeedChoice,
    #[serde(default)]
    water: Option<WaterChoice>,
}

impl FastForwardBody {
    fn plan(&self) -> FastForwardPlan {
        FastForwardPlan { feeding: self.feeding.clone(), water: self.water.clone() }
    }
}

/// `POST /api/fast-forward`: `{"days": n, "feeding"?: "livestock"|"feeder"|"none", "water"?:
/// "changer"|"due"|"none"|{"every_days": d, "fraction": f}}` (`maintenance::FastForwardPlan`); 202 `{"days": n}` as soon as it starts. The
/// simulation answers when it starts, not when it ends; frames show the progress.
async fn fast_forward(State(app): State<AppState>, body: Bytes) -> Response {
    let parsed: FastForwardBody = match parse(&body) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let (days, plan) = (parsed.days, parsed.plan());
    let Some(days) = u32::try_from(days).ok().filter(|d| (1..=MAX_FAST_FORWARD_DAYS).contains(d)) else {
        let why = format!("days must be between 1 and {MAX_FAST_FORWARD_DAYS}");
        return error(StatusCode::UNPROCESSABLE_ENTITY, &why);
    };
    ask(
        &app,
        Request::FastForward { days, plan },
        StatusCode::ACCEPTED,
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await
}

#[derive(Deserialize)]
struct RollbackBody {
    day: u64,
}

/// `POST /api/rollback`: `{"day": n}`; `{"step": n}`, or 422 with the reason, as when there is
/// no copy of that day.
async fn rollback(State(app): State<AppState>, body: Bytes) -> Response {
    let RollbackBody { day } = match parse(&body) {
        Ok(b) => b,
        Err(r) => return r,
    };
    // The simulation reports a copy it cannot load as `Failed`; to the key holder that is a
    // reason not to roll back, not a fault of the server.
    let resp = ask(
        &app,
        Request::Rollback { day },
        StatusCode::OK,
        StatusCode::UNPROCESSABLE_ENTITY,
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    if resp.status().is_success() {
        app.living_cache.clear();
    }
    resp
}

/// `GET /api/copies`: `[{"day": n, "bytes": n}]`, oldest first, read off the runtime's threads.
async fn copies(State(app): State<AppState>) -> Response {
    let store = app.store.clone();
    match tokio::task::spawn_blocking(move || store.copies()).await {
        Ok(list) => {
            let list: Vec<Value> = list.iter().map(|c| json!({ "day": c.day, "bytes": c.bytes })).collect();
            axum::Json(list).into_response()
        }
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "listing the copies failed"),
    }
}

/// Where the limiter reads the time: the monotonic clock, or a test's own.
type Now = Arc<dyn Fn() -> Instant + Send + Sync>;

/// A monotonic clock that moves only when told to, for tests of the limit.
#[derive(Debug)]
pub struct ManualInstants {
    base: Instant,
    advanced_ms: AtomicU64,
}

impl ManualInstants {
    pub fn new() -> ManualInstants {
        ManualInstants { base: Instant::now(), advanced_ms: AtomicU64::new(0) }
    }

    pub fn now(&self) -> Instant {
        self.base + Duration::from_millis(self.advanced_ms.load(Ordering::SeqCst))
    }

    pub fn advance(&self, by: Duration) {
        self.advanced_ms.fetch_add(by.as_millis() as u64, Ordering::SeqCst);
    }
}

impl Default for ManualInstants {
    fn default() -> ManualInstants {
        ManualInstants::new()
    }
}

/// Each client may ask `per_s` questions in any second. Clients are remembered only while they
/// have asked within the last second, and at most `max_clients` at a time; a new client finding
/// the table full of live ones is refused, so the table never outgrows its cap. A full table is
/// swept for stale entries at most once a second, so that refused requests stay cheap.
pub struct QuestionLimit {
    per_s: usize,
    max_clients: usize,
    now: Now,
    table: Mutex<Table>,
}

#[derive(Default)]
struct Table {
    /// For each client, when it asked within the last second, oldest first.
    asked: HashMap<IpAddr, VecDeque<Instant>>,
    last_sweep: Option<Instant>,
    sweeps: usize,
}

const WINDOW: Duration = Duration::from_secs(1);

/// The client an address stands for: an IPv6 address is its /64, which one subscriber holds
/// whole and can take any address of.
fn client_of(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => {
            let net = u128::from(v6) & (u128::MAX << 64);
            IpAddr::V6(Ipv6Addr::from(net))
        }
    }
}

impl QuestionLimit {
    pub fn new(per_s: usize, max_clients: usize) -> QuestionLimit {
        QuestionLimit::with_clock(per_s, max_clients, Arc::new(Instant::now))
    }

    pub fn with_clock(per_s: usize, max_clients: usize, now: Now) -> QuestionLimit {
        QuestionLimit { per_s, max_clients, now, table: Mutex::new(Table::default()) }
    }

    /// With the table's size as `MAX_CLIENTS` and the clock `clock`.
    pub fn with_manual_clock(per_s: usize, clock: Arc<ManualInstants>) -> QuestionLimit {
        QuestionLimit::with_clock(per_s, MAX_CLIENTS, Arc::new(move || clock.now()))
    }

    /// Whether the client at `ip` may ask now; counts the question when it may.
    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = (self.now)();
        let ip = client_of(ip);
        let fresh = |t: &Instant| now.saturating_duration_since(*t) < WINDOW;
        let mut table = self.table.lock().expect("nothing panics holding the lock");
        if !table.asked.contains_key(&ip) && table.asked.len() >= self.max_clients {
            let due = table.last_sweep.is_none_or(|t| now.saturating_duration_since(t) >= WINDOW);
            if due {
                table.asked.retain(|_, times| times.back().is_some_and(fresh));
                table.last_sweep = Some(now);
                table.sweeps += 1;
            }
            if table.asked.len() >= self.max_clients {
                return false;
            }
        }
        let times = table.asked.entry(ip).or_default();
        while times.front().is_some_and(|t| !fresh(t)) {
            times.pop_front();
        }
        if times.len() >= self.per_s {
            return false;
        }
        times.push_back(now);
        true
    }
}

/// The client of a question: the peer, or behind a proxy the last `X-Forwarded-For` entry.
fn client_ip(peer: IpAddr, headers: &HeaderMap, behind_proxy: bool) -> IpAddr {
    if !behind_proxy {
        return peer;
    }
    headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .and_then(|last| last.trim().parse().ok())
        .unwrap_or(peer)
}

/// A count of things in flight, capped. `enter` gives a permit that gives its place back when
/// dropped, however the work ends.
#[derive(Clone)]
pub struct Gate {
    inner: Arc<GateInner>,
}

struct GateInner {
    n: AtomicUsize,
    max: usize,
}

/// One place in a `Gate`.
pub struct Permit(Arc<GateInner>);

impl Gate {
    pub fn new(max: usize) -> Gate {
        Gate { inner: Arc::new(GateInner { n: AtomicUsize::new(0), max }) }
    }

    /// A place, if fewer than the maximum are taken.
    pub fn enter(&self) -> Option<Permit> {
        self.inner
            .n
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < self.inner.max).then_some(n + 1))
            .ok()
            .map(|_| Permit(self.inner.clone()))
    }

    pub fn in_flight(&self) -> usize {
        self.inner.n.load(Ordering::SeqCst)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.n.fetch_sub(1, Ordering::SeqCst);
    }
}

/// 429 for a client that has asked too many questions in the last second.
async fn limit_questions(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: HttpRequest,
    next: Next,
) -> Response {
    if !app.questions.allow(client_ip(peer.ip(), req.headers(), app.behind_proxy)) {
        let mut r = error(StatusCode::TOO_MANY_REQUESTS, "too many questions; try again in a second");
        r.headers_mut().insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
        return r;
    }
    next.run(req).await
}

#[derive(Deserialize)]
struct CellQuery {
    x: usize,
    y: usize,
}

/// `GET /api/cell?x=&y=`: the cell's kind, light or pore contents; 404 outside the tank.
async fn cell(State(app): State<AppState>, query: Result<Query<CellQuery>, QueryRejection>) -> Response {
    match query {
        Ok(Query(CellQuery { x, y })) => inspect_reply(&app, Question::Cell { x, y }).await,
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `GET /api/strain/{id}`: the strain's abilities, line of descent and network; 404 when there
/// is no such strain.
async fn strain(State(app): State<AppState>, id: Result<Path<u32>, PathRejection>) -> Response {
    match id {
        Ok(Path(id)) => inspect_reply(&app, Question::Strain { id }).await,
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `GET /api/colony/{id}`: a coral colony's stores and its patches' mean senses and answers;
/// 404 when no colony has the id.
async fn colony(State(app): State<AppState>, id: Result<Path<u32>, PathRejection>) -> Response {
    match id {
        Ok(Path(id)) => inspect_reply(&app, Question::Colony { id }).await,
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `GET /api/animal/{id}`: an animal by the low 32 bits of its id; 404 when none has it.
async fn animal(State(app): State<AppState>, id: Result<Path<u32>, PathRejection>) -> Response {
    match id {
        Ok(Path(id)) => inspect_reply(&app, Question::Animal { id }).await,
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct PatchQuery {
    layer: String,
    x: usize,
    y: usize,
}

/// `GET /api/patch?layer=rock|front&x=&y=`: a coral patch (a fine cell) with its light and what
/// its network senses and answers; 404 where no coral stands or outside the tank, 400 for a
/// missing or malformed number or layer.
async fn patch(State(app): State<AppState>, query: Result<Query<PatchQuery>, QueryRejection>) -> Response {
    let Query(PatchQuery { layer, x, y }) = match query {
        Ok(q) => q,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let layer = match layer_of(&layer) {
        Ok(layer) => layer,
        Err(response) => return response,
    };
    inspect_reply(&app, Question::Patch { layer, x, y }).await
}

/// A layer by its name in a query, or the 400 answer.
fn layer_of(name: &str) -> Result<Layer, Response> {
    match name {
        "rock" => Ok(Layer::Rock),
        "front" => Ok(Layer::Front),
        _ => Err(error(StatusCode::BAD_REQUEST, "layer must be rock or front")),
    }
}

/// `GET /api/species`: every species of the tank, its name, plan and colour forms.
async fn species_list(State(app): State<AppState>) -> Response {
    inspect_reply(&app, Question::SpeciesList).await
}

/// `GET /api/species/{name}`: the species' sheet, needs and each need checked against the
/// tank now; 404 for a species the tank does not have.
async fn species(State(app): State<AppState>, Path(name): Path<String>) -> Response {
    inspect_reply(&app, Question::Species { name }).await
}

/// `GET /api/species/{name}/fit?layer=rock|front&x=&y=`: whether a frag can stand at the fine
/// cell and how its noon light and current compare with the species' needs; 404 for an unknown
/// species or outside the tank, 400 for a missing or malformed number or layer.
async fn fit(
    State(app): State<AppState>,
    Path(name): Path<String>,
    query: Result<Query<PatchQuery>, QueryRejection>,
) -> Response {
    let Query(PatchQuery { layer, x, y }) = match query {
        Ok(q) => q,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let layer = match layer_of(&layer) {
        Ok(layer) => layer,
        Err(response) => return response,
    };
    inspect_reply(&app, Question::Fit { name, layer, x, y }).await
}

/// `GET /api/species/{name}/places`: every place of both layers where a frag of the species
/// can stand, with its light, current and whether it lies over rock (`inspect::places_of`);
/// 404 for a species the tank does not have.
async fn species_places(State(app): State<AppState>, Path(name): Path<String>) -> Response {
    inspect_reply(&app, Question::Places { name }).await
}

/// `GET /api/layer/{name}`: one of the tank's layers for the overlay; 404 for a name that is
/// none of `inspect::LAYERS`.
async fn layer(State(app): State<AppState>, Path(name): Path<String>) -> Response {
    inspect_reply(&app, Question::Layer { name }).await
}

/// `GET /api/equipment`: the equipment's settings and the tank's UTC offset.
async fn equipment(State(app): State<AppState>) -> Response {
    inspect_reply(&app, Question::Equipment).await
}

/// The simulation's answer to a question, if it has room for it: at most `MAX_ASKING` wait at
/// once, so that the queue keeps room for commands. A question the tank finds meaningless
/// (`BadRequest`) is 400.
async fn inspect_reply(app: &AppState, q: Question) -> Response {
    let Some(_place) = app.asking.enter() else {
        return busy();
    };
    ask(app, Request::Inspect(q), StatusCode::OK, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST).await
}

/// `GET /api/advice`: the keeper's advice (`advice::world_part`) from the simulation, with the
/// trends read from the log files off the runtime's threads. A log that cannot be read gives
/// no trends, not an error.
async fn advice(State(app): State<AppState>) -> Response {
    let world_part = {
        let Some(_place) = app.asking.enter() else {
            return busy();
        };
        let Ok(reply) = app.sim.ask(Request::Inspect(Question::Advice)).await else {
            return error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped");
        };
        match reply {
            Ok(v) => v,
            Err(e) => return reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST),
        }
    };
    let Some(place) = app.reading.enter() else {
        return busy();
    };
    let dir = app.store_log_dir.clone();
    let step = world_part["step"].as_u64().unwrap_or(0);
    let days = crate::serve::advice::AdviceParams::builtin().trend_days;
    let read = tokio::task::spawn_blocking(move || {
        let _place = place;
        crate::serve::advice::trends(&dir, step, days)
    })
    .await;
    // a log that stays unreadable is told once, not with every request
    static TOLD: crate::serve::advice::OnceLog = crate::serve::advice::OnceLog::new();
    let trends = match read {
        Ok(Ok(t)) => {
            TOLD.succeeded();
            Some(t)
        }
        Ok(Err(why)) => {
            if TOLD.failed() {
                eprintln!("advice: the trends could not be read (told once until they can): {why}");
            }
            None
        }
        Err(_) => None,
    };
    axum::Json(crate::serve::advice::with_trends(world_part, trends)).into_response()
}

/// `GET /api/living`: living species summary (`living::world_part`) with 30-day history from
/// the log files read off the runtime's threads and cached per completed tank day.
async fn living(State(app): State<AppState>) -> Response {
    let world_part = {
        let Some(_place) = app.asking.enter() else {
            return busy();
        };
        let Ok(reply) = app.sim.ask(Request::Inspect(Question::Living)).await else {
            return error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped");
        };
        match reply {
            Ok(v) => v,
            Err(e) => return reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST),
        }
    };
    let Some(place) = app.reading.enter() else {
        return busy();
    };
    let dir = app.store_log_dir.clone();
    let cache = app.living_cache.clone();
    let step = world_part["step"].as_u64().unwrap_or(0);
    let out = tokio::task::spawn_blocking(move || {
        let _place = place;
        crate::serve::living::with_history(world_part, &dir, step, &cache)
    })
    .await;
    match out {
        Ok(v) => axum::Json(v).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "living summary failed"),
    }
}

#[derive(Deserialize)]
struct HistoryQuery {
    field: String,
    from_day: u64,
    to_day: u64,
}

/// `GET /api/history?field=&from_day=&to_day=`: read from the log files off the runtime's
/// threads; the simulation is not asked.
async fn history(State(app): State<AppState>, query: Result<Query<HistoryQuery>, QueryRejection>) -> Response {
    let Query(HistoryQuery { field, from_day, to_day }) = match query {
        Ok(q) => q,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let Some(place) = app.reading.enter() else {
        return busy();
    };
    let dir = app.store_log_dir.clone();
    // the step of the newest frame: rows above it are of a timeline that no longer holds
    let current_step = app.sim.frames().borrow().step;
    // the place is given back when the read ends
    let read = tokio::task::spawn_blocking(move || {
        let _place = place;
        inspect::history(&dir, &field, from_day, to_day, current_step)
    })
    .await;
    match read {
        Ok(Ok(value)) => axum::Json(value).into_response(),
        Ok(Err(InspectError::NotFound(m))) => error(StatusCode::NOT_FOUND, &m),
        Ok(Err(InspectError::BadRequest(m))) => error(StatusCode::BAD_REQUEST, &m),
        Ok(Err(InspectError::Internal(m))) => error(StatusCode::INTERNAL_SERVER_ERROR, &m),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "reading the history failed"),
    }
}

/// The embedded files of the page.
pub(super) async fn file(uri: Uri) -> Response {
    let mut path = uri.path().trim_start_matches('/').to_string();
    if path.is_empty() || path.ends_with('/') {
        path.push_str("index.html");
    }
    let Some(f) = CLIENT.get_file(&path) else {
        return (StatusCode::NOT_FOUND, "not found\n").into_response();
    };
    let kind = match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], Body::from(f.contents())).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::frame::Mode;
    use crate::serve::pictures::{
        Pictures, TAG_ANIMALS, TAG_CORAL_STATE, TAG_CURRENT, TAG_FILMS, TAG_FOOD, TAG_GLASS, TAG_KINDS, TAG_LIGHT, TAG_POLYPS, TAG_SHAPES,
    };
    use serde_json::Value;
    use std::io::Read;

    /// The first frame of a tank, which carries the kinds, films and light.
    fn first_frame() -> Frame {
        let w = crate::test_world::small(3, 0);
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert!([TAG_KINDS, TAG_FILMS, TAG_LIGHT].iter().all(|t| f.pictures.sent(*t).is_some()));
        f
    }

    /// The frame after `previous`, with new films and light where given (each byte that
    /// value), the held pictures otherwise.
    fn next_with(previous: &Frame, films: Option<u8>, light: Option<u8>) -> Arc<Frame> {
        let mut pictures = Pictures::none();
        for tag in WIRE_ORDER {
            pictures.keep(tag, &previous.pictures);
        }
        for (tag, v) in [(TAG_FILMS, films), (TAG_LIGHT, light)] {
            if let Some(v) = v {
                pictures.set(tag, Arc::new(vec![v; previous.pictures.held(tag).len()]));
            }
        }
        Arc::new(Frame { step: previous.step + 1, pictures, ..previous.clone() })
    }

    /// The frame after `previous`, without films, and with `light` if it carries a new one.
    fn next(previous: &Frame, light: Option<u8>) -> Arc<Frame> {
        next_with(previous, None, light)
    }

    fn text(msg: &Message) -> Value {
        match msg {
            Message::Text(t) => serde_json::from_str(t.as_str()).unwrap(),
            other => panic!("expected text, got {other:?}"),
        }
    }

    /// The tag, the step and the picture of a binary message.
    fn picture(msg: &Message) -> (u8, u64, Vec<u8>) {
        let Message::Binary(b) = msg else { panic!("expected a picture, got {msg:?}") };
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&b[9..]).read_to_end(&mut out).unwrap();
        (b[0], u64::from_le_bytes(b[1..9].try_into().unwrap()), out)
    }

    #[tokio::test]
    async fn a_skipped_frame_with_light_still_reaches_viewers() {
        let f0 = Arc::new(first_frame());
        let (tx, rx) = watch::channel(f0.clone());
        let stream = Stream::start(rx, StreamOptions::default());
        let (_, mut viewer) = stream.join().unwrap();
        // replaced before the fan-out runs: it sees only the frame without the light
        let f1 = next(&f0, Some(77));
        let f2 = next(&f1, None);
        tx.send_replace(f1);
        tx.send_replace(f2.clone());
        let msgs = viewer.recv().await.unwrap();
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 2);
        assert_eq!(t["pictures"], serde_json::json!([TAG_LIGHT]));
        assert_eq!(msgs.len(), 2);
        let (tag, step, light) = picture(&msgs[1]);
        assert_eq!((tag, step), (TAG_LIGHT, 2));
        assert_eq!(light, **f2.pictures.held(TAG_LIGHT));
        // the light is not sent again while it stays what viewers hold
        let f3 = next(&f2, None);
        tx.send_replace(f3);
        let msgs = viewer.recv().await.unwrap();
        assert_eq!(msgs.len(), 1);
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 3);
        assert_eq!(t["pictures"], serde_json::json!([]));
    }

    #[tokio::test]
    async fn a_skipped_frame_with_films_still_reaches_viewers() {
        let f0 = Arc::new(first_frame());
        let (tx, rx) = watch::channel(f0.clone());
        let stream = Stream::start(rx, StreamOptions::default());
        let (_, mut viewer) = stream.join().unwrap();
        // replaced before the fan-out runs: it sees only the frame without the films
        let f1 = next_with(&f0, Some(33), None);
        let f2 = next(&f1, None);
        tx.send_replace(f1);
        tx.send_replace(f2.clone());
        let msgs = viewer.recv().await.unwrap();
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 2);
        assert_eq!(t["pictures"], serde_json::json!([TAG_FILMS]));
        assert_eq!(msgs.len(), 2);
        let (tag, step, films) = picture(&msgs[1]);
        assert_eq!((tag, step), (TAG_FILMS, 2));
        assert_eq!(films, **f2.pictures.held(TAG_FILMS));
        // a joining viewer gets them too, after the kinds
        let (msgs, _) = stream.join().unwrap();
        assert_eq!(picture(&msgs[2]).2, **f2.pictures.held(TAG_FILMS));
        // and they are not sent again while they stay what viewers hold
        tx.send_replace(next(&f2, None));
        let msgs = viewer.recv().await.unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(text(&msgs[0])["pictures"], serde_json::json!([]));
    }

    /// A frame that viewers receive carrying `same`; then one that carries `new` with bytes of
    /// its own and `same` with the bytes viewers already hold (another allocation), as a frame
    /// does that carries new shapes or new kinds; then the frame after it, carrying nothing,
    /// which is all the fan-out sees of the two. Returns what the viewer is sent for it.
    async fn skipped_carrying(new: u8, same: u8) -> Arc<Vec<Message>> {
        let f0 = Arc::new(first_frame());
        let (tx, rx) = watch::channel(f0.clone());
        let stream = Stream::start(rx, StreamOptions::default());
        let (_, mut viewer) = stream.join().unwrap();
        let mut fa = (*next(&f0, None)).clone();
        fa.pictures.set(same, Arc::new(vec![3; 20]));
        let fa = Arc::new(fa);
        tx.send_replace(fa.clone());
        assert_eq!(text(&viewer.recv().await.unwrap()[0])["pictures"], serde_json::json!([same]));
        let mut f1 = (*next(&fa, None)).clone();
        f1.pictures.set(new, Arc::new(vec![7; 12]));
        f1.pictures.set(same, Arc::new(vec![3; 20]));
        let f1 = Arc::new(f1);
        let f2 = next(&f1, None);
        tx.send_replace(f1);
        tx.send_replace(f2);
        viewer.recv().await.unwrap()
    }

    #[tokio::test]
    async fn skipped_shapes_bring_the_coral_state_with_them() {
        let msgs = skipped_carrying(TAG_SHAPES, TAG_CORAL_STATE).await;
        assert_eq!(text(&msgs[0])["pictures"], serde_json::json!([TAG_SHAPES, TAG_CORAL_STATE]));
        assert_eq!(msgs.len(), 3);
        assert_eq!(picture(&msgs[1]).0, TAG_SHAPES);
        assert_eq!(picture(&msgs[2]).0, TAG_CORAL_STATE);
    }

    #[tokio::test]
    async fn skipped_kinds_bring_the_films_with_them() {
        let msgs = skipped_carrying(TAG_KINDS, TAG_FILMS).await;
        assert_eq!(text(&msgs[0])["pictures"], serde_json::json!([TAG_KINDS, TAG_FILMS]));
        assert_eq!(msgs.len(), 3);
    }

    #[tokio::test]
    async fn the_state_text_says_no_pictures_follow() {
        let (_tx, rx) = watch::channel(Arc::new(first_frame()));
        let stream = Stream::start(rx, StreamOptions::default());
        let v: Value = serde_json::from_str(stream.state_text().as_str()).unwrap();
        assert_eq!(v["t"], "frame");
        assert_eq!(v["pictures"], serde_json::json!([]));
    }

    #[tokio::test]
    async fn a_joining_viewer_gets_every_picture_when_the_newest_frame_has_none() {
        let f0 = Arc::new(first_frame());
        let (tx, rx) = watch::channel(f0.clone());
        let stream = Stream::start(rx, StreamOptions::default());
        let (_, mut watcher) = stream.join().unwrap();
        // a light-carrying frame the fan-out never sees, then frames that carry nothing
        let f1 = next(&f0, Some(77));
        let f2 = next(&f1, None);
        tx.send_replace(f1);
        tx.send_replace(f2.clone());
        watcher.recv().await.unwrap();
        let f3 = next(&f2, None);
        tx.send_replace(f3);
        watcher.recv().await.unwrap();

        let (msgs, _) = stream.join().unwrap();
        // the first frame carried every picture, the corals' too (an empty state: no corals)
        assert_eq!(msgs.len(), 1 + WIRE_ORDER.len());
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 3);
        assert_eq!(t["pictures"], serde_json::json!(WIRE_ORDER));
        let (tag, step, kinds) = picture(&msgs[1]);
        assert_eq!((tag, step), (TAG_KINDS, 0));
        assert_eq!(kinds, **f0.pictures.sent(TAG_KINDS).unwrap());
        let (tag, step, films) = picture(&msgs[2]);
        assert_eq!((tag, step), (TAG_FILMS, 0));
        assert_eq!(films, **f0.pictures.sent(TAG_FILMS).unwrap());
        let (tag, _, light) = picture(&msgs[3]);
        assert_eq!(tag, TAG_LIGHT);
        assert_eq!(light, **f2.pictures.held(TAG_LIGHT));
    }

    #[tokio::test]
    async fn a_fan_out_started_late_still_has_the_light() {
        // the newest frame when the fan-out starts carries no light
        let f0 = first_frame();
        let f1 = next(&f0, Some(5));
        let f2 = next(&f1, None);
        let (_tx, rx) = watch::channel(f2.clone());
        let stream = Stream::start(rx, StreamOptions::default());
        let (msgs, _) = stream.join().unwrap();
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 2);
        // the coral state of a tank without corals is empty, as viewers hold it from the start;
        // the copepods the live rock brought are not
        assert_eq!(
            t["pictures"],
            serde_json::json!([TAG_KINDS, TAG_FILMS, TAG_LIGHT, TAG_SHAPES, TAG_CURRENT, TAG_ANIMALS, TAG_GLASS, TAG_POLYPS, TAG_FOOD])
        );
        let (tag, _, light) = picture(&msgs[3]);
        assert_eq!(tag, TAG_LIGHT);
        assert_eq!(light, **f2.pictures.held(TAG_LIGHT));
    }

    #[tokio::test]
    async fn viewers_end_when_the_frames_end() {
        let (tx, rx) = watch::channel(Arc::new(first_frame()));
        let stream = Stream::start(rx, StreamOptions::default());
        let (_, mut viewer) = stream.join().unwrap();
        drop(tx);
        assert!(matches!(viewer.recv().await, Err(broadcast::error::RecvError::Closed)));
        assert!(stream.join().is_none());
    }

    #[test]
    fn replies_map_to_statuses() {
        let busy = reply_error(&ReplyError::Busy, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(busy.headers()[header::RETRY_AFTER], BUSY_RETRY_AFTER_S);
        let m = || "why".to_string();
        let cases = [
            (ReplyError::NotFound(m()), StatusCode::NOT_FOUND),
            (ReplyError::BadRequest(m()), StatusCode::UNPROCESSABLE_ENTITY),
            (ReplyError::Conflict(m()), StatusCode::CONFLICT),
            (ReplyError::Failed(m()), StatusCode::INTERNAL_SERVER_ERROR),
        ];
        for (e, status) in cases {
            assert_eq!(
                reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::UNPROCESSABLE_ENTITY).status(),
                status,
                "{e:?}"
            );
        }
        let failed =
            reply_error(&ReplyError::Failed(m()), StatusCode::UNPROCESSABLE_ENTITY, StatusCode::UNPROCESSABLE_ENTITY);
        // on the question routes a meaningless question is 400
        let bad = reply_error(&ReplyError::BadRequest(m()), StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST);
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
        assert_eq!(failed.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn only_a_bearer_token_is_a_key() {
        let with = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::AUTHORIZATION, v.parse().unwrap());
            h
        };
        assert_eq!(presented(&with("Bearer abc")), Some("abc"));
        assert_eq!(presented(&with("bearer abc")), Some("abc"));
        // more white space between, or after, still presents the key
        assert_eq!(presented(&with("Bearer   abc")), Some("abc"));
        assert_eq!(presented(&with("Bearer abc  ")), Some("abc"));
        assert_eq!(presented(&with("Bearer\tabc")), Some("abc"));
        assert_eq!(presented(&with("Basic abc")), None);
        assert_eq!(presented(&with("abc")), None);
        assert_eq!(presented(&HeaderMap::new()), None);
    }

    fn limit(per_s: usize, max: usize) -> (QuestionLimit, Arc<ManualInstants>) {
        let clock = Arc::new(ManualInstants::new());
        let c = clock.clone();
        (QuestionLimit::with_clock(per_s, max, Arc::new(move || c.now())), clock)
    }

    #[test]
    fn a_client_may_ask_four_a_second_and_the_table_stays_bounded() {
        let ip = |n: u8| IpAddr::from([10, 0, 0, n]);
        let (limit, clock) = limit(4, 3);
        for _ in 0..4 {
            assert!(limit.allow(ip(1)));
        }
        assert!(!limit.allow(ip(1)));
        assert!(limit.allow(ip(2)));
        // others are not held back by the first
        assert!(limit.allow(ip(3)));
        // full of live addresses: a new one is refused
        assert!(!limit.allow(ip(4)));
        // a second later, the old are dropped and the first may ask again
        clock.advance(Duration::from_millis(1100));
        assert!(limit.allow(ip(4)));
        assert!(limit.allow(ip(1)));
        assert!(limit.table.lock().unwrap().asked.len() <= 3);
    }

    #[test]
    fn a_full_table_is_swept_at_most_once_a_second() {
        let ip = |n: u8| IpAddr::from([10, 0, 0, n]);
        let (limit, clock) = limit(4, 2);
        assert!(limit.allow(ip(1)) && limit.allow(ip(2)));
        for n in 3..50 {
            assert!(!limit.allow(ip(n)));
            clock.advance(Duration::from_millis(10));
        }
        // refused requests over 470 ms swept once, at the first
        assert_eq!(limit.table.lock().unwrap().sweeps, 1);
        clock.advance(Duration::from_secs(1));
        assert!(limit.allow(ip(60)));
        assert_eq!(limit.table.lock().unwrap().sweeps, 2);
    }

    #[test]
    fn an_ipv6_client_is_its_sixty_four() {
        let a: IpAddr = "2001:db8:1:2::1".parse().unwrap();
        let same_net: IpAddr = "2001:db8:1:2:aaaa:bbbb:cccc:dddd".parse().unwrap();
        let other_net: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        let (limit, _) = limit(1, 10);
        assert!(limit.allow(a));
        assert!(!limit.allow(same_net));
        assert!(limit.allow(other_net));
        assert_eq!(client_of("192.0.2.7".parse().unwrap()), "192.0.2.7".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn behind_a_proxy_the_last_forwarded_entry_is_the_client() {
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        let with = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert("x-forwarded-for", v.parse().unwrap());
            h
        };
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert_eq!(client_ip(peer, &with("1.2.3.4, 5.6.7.8"), true), ip("5.6.7.8"));
        assert_eq!(client_ip(peer, &with("5.6.7.8"), true), ip("5.6.7.8"));
        assert_eq!(client_ip(peer, &with("1.2.3.4, 5.6.7.8"), false), peer);
        assert_eq!(client_ip(peer, &HeaderMap::new(), true), peer);
        assert_eq!(client_ip(peer, &with("1.2.3.4, nonsense"), true), peer);
    }

    #[test]
    fn a_gate_caps_what_is_in_flight_and_gives_places_back() {
        let gate = Gate::new(2);
        let a = gate.enter().unwrap();
        let _b = gate.enter().unwrap();
        assert!(gate.enter().is_none());
        assert_eq!(gate.in_flight(), 2);
        drop(a);
        assert_eq!(gate.in_flight(), 1);
        assert!(gate.enter().is_some());
        // the caps leave half the simulation's queue to commands
        const _: () = assert!(MAX_ASKING * 2 <= 64);
    }

    #[tokio::test]
    async fn seats_are_limited_and_given_back() {
        let (_tx, rx) = watch::channel(Arc::new(first_frame()));
        let stream = Stream::start(rx, StreamOptions::default());
        let a = stream.take_seat(2).unwrap();
        let _b = stream.take_seat(2).unwrap();
        assert!(stream.take_seat(2).is_none());
        assert_eq!(stream.viewers(), 2);
        drop(a);
        assert_eq!(stream.viewers(), 1);
        assert!(stream.take_seat(2).is_some());
    }

    /// Every sprite and shop picture the client embeds is byte for byte the delivered one
    /// in `assets/`.
    #[test]
    fn the_embedded_sprites_are_the_delivered_ones() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut checked = 0;
        for (folder, from) in [("sprites", "sprites"), ("shop", "shop")] {
            let dir = CLIENT.get_dir(folder).unwrap_or_else(|| panic!("no embedded {folder}"));
            for f in dir.files() {
                let name = f.path().file_name().unwrap();
                let delivered = std::fs::read(assets.join(from).join(name)).unwrap_or_else(|e| panic!("{name:?}: {e}"));
                assert_eq!(f.contents(), delivered.as_slice(), "{name:?} differs from assets/");
                checked += 1;
            }
        }
        assert_eq!(checked, 31 + 10);
    }

    #[tokio::test]
    async fn a_sprite_is_served_as_a_png() {
        let r = file("/sprites/pocillopora_pink_polyp_upright_base.png".parse().unwrap()).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
    }

    #[test]
    fn fast_forward_body_parses_choices() {
        use crate::serve::maintenance::{FeedChoice, WaterChoice, WaterName};
        let body = |text: &str| parse::<FastForwardBody>(&Bytes::from(text.to_string()));
        let plain = body(r#"{"days": 3}"#).unwrap();
        assert_eq!((plain.days, plain.plan()), (3, FastForwardPlan::default()));
        for (text, feeding) in
            [("livestock", FeedChoice::Livestock), ("feeder", FeedChoice::Feeder), ("none", FeedChoice::None)]
        {
            assert_eq!(body(&format!(r#"{{"days": 1, "feeding": "{text}"}}"#)).unwrap().plan().feeding, feeding);
        }
        for (text, water) in [
            (r#""changer""#, WaterChoice::Named(WaterName::Changer)),
            (r#""due""#, WaterChoice::Named(WaterName::Due)),
            (r#""none""#, WaterChoice::Named(WaterName::None)),
            (r#"{"every_days": 7, "fraction": 0.15}"#, WaterChoice::Custom { every_days: 7.0, fraction: 0.15 }),
        ] {
            assert_eq!(body(&format!(r#"{{"days": 1, "water": {text}}}"#)).unwrap().plan().water, Some(water));
        }
        assert!(body(r#"{"days": 1, "feeding": "lots"}"#).is_err());
        assert!(body(r#"{"days": 1, "water": "sometimes"}"#).is_err());
    }
}
