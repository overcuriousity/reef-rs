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

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request as HttpRequest, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use include_dir::{Dir, include_dir};
use reef_core::Command;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, watch};

use super::auth::{Key, Throttle};
use super::frame::Frame;
use super::inspect::{self, InspectError, Question};
use super::sim::{MAX_FAST_FORWARD_DAYS, ReplyError, Request, SimHandle, WallClock};
use super::store::Store;
use super::wire;

/// Frames a viewer may fall behind before it is closed.
pub const BROADCAST_CAPACITY: usize = 8;
/// Longest wait for one message to go out to a viewer before it is closed.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// Told to viewers refused for being one too many.
const RETRY_AFTER_S: &str = "30";
/// Viewers have nothing to say; what they send is read, limited to this, and ignored.
const MAX_VIEWER_MESSAGE: usize = 1024;
/// The largest body a control request may have.
pub const MAX_BODY: usize = 16 * 1024;
/// Told to a key holder whose request found the simulation's queue full.
const BUSY_RETRY_AFTER_S: &str = "1";
/// Questions one client address may ask in a second, across the inspector routes.
pub const QUESTIONS_PER_S: usize = 4;
/// Client addresses the limit remembers at once.
const MAX_CLIENTS: usize = 10_000;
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
}

impl AppState {
    /// Starts the fan-out on the simulation's frames; needs a tokio runtime. `clock` is the
    /// simulation's, for the throttle on wrong keys.
    pub fn new(
        sim: Arc<SimHandle>,
        hello: Arc<String>,
        max_viewers: usize,
        store: Store,
        key: Option<Key>,
        clock: Arc<dyn WallClock + Sync>,
        opts: StreamOptions,
        questions_per_s: usize,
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
            questions: Arc::new(QuestionLimit::new(questions_per_s, MAX_CLIENTS)),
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
        .route("/api/history", get(history))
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
    /// The newest films and light pictures sent, as messages.
    films: Option<Bytes>,
    light: Option<Bytes>,
    /// Taken away when the frames end, which closes the channel.
    tx: Option<broadcast::Sender<Arc<Vec<Message>>>>,
}

impl Inner {
    fn latest(&self) -> MutexGuard<'_, Latest> {
        self.latest.lock().expect("the fan-out never panics holding the lock")
    }
}

/// The pictures viewers hold: those last sent to them.
struct Held {
    films: Arc<Vec<u8>>,
    light: Arc<Vec<u8>>,
}

impl Held {
    /// Nothing sent yet.
    fn none() -> Held {
        Held { films: Arc::new(Vec::new()), light: Arc::new(Vec::new()) }
    }

    /// `frame`, with the pictures it names as held (`films_held`, `light_held`) added where it
    /// does not carry them and viewers hold something else, as when the frame that carried them
    /// was skipped. Viewers then hold what the frame names.
    fn complete(&mut self, frame: Arc<Frame>) -> Arc<Frame> {
        let differs = |sent: &Arc<Vec<u8>>, held: &Arc<Vec<u8>>| !Arc::ptr_eq(sent, held) && **sent != **held;
        let films = frame.films.is_none() && differs(&self.films, &frame.films_held);
        let light = frame.light.is_none() && differs(&self.light, &frame.light_held);
        self.films = frame.films_held.clone();
        self.light = frame.light_held.clone();
        if !films && !light {
            return frame;
        }
        let mut f = (*frame).clone();
        if films {
            f.films = Some(f.films_held.clone());
        }
        if light {
            f.light = Some(f.light_held.clone());
        }
        Arc::new(f)
    }
}

/// A frame as messages to viewers, and its text for `/api/state`.
fn encode(frame: &Frame) -> (Vec<Message>, Utf8Bytes, Option<Bytes>, Option<Bytes>) {
    let encoded = wire::encode(frame);
    let films = encoded.films.map(Bytes::from);
    let light = encoded.light.map(Bytes::from);
    let mut msgs = vec![Message::Text(encoded.text.into())];
    msgs.extend(films.clone().map(Message::Binary));
    msgs.extend(light.clone().map(Message::Binary));
    let state = wire::encode_text(frame, false, false).into();
    (msgs, state, films, light)
}

impl Stream {
    /// Starts the fan-out at the newest frame. That frame need not carry the pictures; the
    /// ones it names as held are what viewers are to hold.
    fn start(mut frames: watch::Receiver<Arc<Frame>>, opts: StreamOptions) -> Stream {
        let mut held = Held::none();
        let first = held.complete(frames.borrow_and_update().clone());
        let (_, state, films, light) = encode(&first);
        let (tx, _) = broadcast::channel(opts.broadcast_capacity.max(1));
        let inner = Arc::new(Inner {
            latest: Mutex::new(Latest { frame: first, state, films, light, tx: Some(tx) }),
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
    fn join(&self) -> Option<(Vec<Message>, broadcast::Receiver<Arc<Vec<Message>>>)> {
        let (frame, films, light, rx) = {
            let latest = self.inner.latest();
            let rx = latest.tx.as_ref()?.subscribe();
            (latest.frame.clone(), latest.films.clone(), latest.light.clone(), rx)
        };
        // the frame's text again, saying that the pictures follow; small, once per viewer
        let text = wire::encode_text(&frame, films.is_some(), light.is_some());
        let mut msgs = vec![Message::Text(text.into())];
        msgs.extend(films.map(Message::Binary));
        msgs.extend(light.map(Message::Binary));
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
/// measurement log is their record. Its pictures are not lost: every frame names the films and
/// the light viewers should hold (`films_held`, `light_held`, the same allocation from one
/// frame carrying the picture to the next), so whenever that is not the picture last sent
/// here, it is sent with the frame seen (`Held::complete`). This needs no comparison of steps:
/// it holds after skipped frames, a rollback, or a fan-out started late.
async fn fan_out(mut frames: watch::Receiver<Arc<Frame>>, mut held: Held, inner: Arc<Inner>) {
    while frames.changed().await.is_ok() {
        let frame = held.complete(frames.borrow_and_update().clone());
        // compressing the pictures takes a while; keep it off the runtime's thread
        let to_encode = frame.clone();
        let Ok((msgs, state, films, light)) = tokio::task::spawn_blocking(move || encode(&to_encode)).await else {
            break;
        };
        let mut latest = inner.latest();
        latest.frame = frame;
        latest.state = state;
        if films.is_some() {
            latest.films = films;
        }
        if light.is_some() {
            latest.light = light;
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

async fn stream(State(app): State<AppState>, ws: WebSocketUpgrade) -> Response {
    // The seat is taken before the upgrade is answered and moves into the viewer's task;
    // when the upgrade fails, that task never starts and the seat is dropped with it.
    let Some(seat) = app.stream.take_seat(app.max_viewers) else {
        return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, RETRY_AFTER_S)], "too many viewers\n")
            .into_response();
    };
    let hello = app.hello.clone();
    let stream = app.stream.clone();
    ws.max_message_size(MAX_VIEWER_MESSAGE)
        .max_frame_size(MAX_VIEWER_MESSAGE)
        .on_upgrade(move |socket| viewer(socket, hello, stream, seat))
}

/// One viewer: hello, the latest full state, then every frame until it falls behind, does
/// not take a message in time, goes away, or the frames end.
async fn viewer(mut socket: WebSocket, hello: Arc<String>, stream: Stream, _seat: Seat) {
    let wait = stream.inner.opts.send_timeout;
    let Some((first, mut rx)) = stream.join() else {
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
                // fell behind, or the frames ended
                Err(_) => return,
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
    let Some(key) = &app.key else {
        return error(StatusCode::UNAUTHORIZED, CONTROLS_OFF);
    };
    // compared on every request, a missing key too, before the throttle is asked
    if key.matches(presented(req.headers()).unwrap_or("")) {
        return next.run(req).await;
    }
    if let Some(left) = app.throttle.wrong_key() {
        let mut r = error(StatusCode::TOO_MANY_REQUESTS, "too many wrong keys; try again later");
        r.headers_mut().insert(header::RETRY_AFTER, left.into());
        return r;
    }
    error(StatusCode::UNAUTHORIZED, WRONG_KEY)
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
async fn ask(app: &AppState, request: Request, ok: StatusCode, failed: StatusCode) -> Response {
    let Ok(reply) = app.sim.ask(request).await else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped");
    };
    match reply {
        Ok(value) => (ok, axum::Json(value)).into_response(),
        Err(e) => reply_error(&e, failed),
    }
}

fn reply_error(e: &ReplyError, failed: StatusCode) -> Response {
    let status = match e {
        ReplyError::Busy => {
            let mut r = error(StatusCode::SERVICE_UNAVAILABLE, "the simulation is busy; try again");
            r.headers_mut().insert(header::RETRY_AFTER, header::HeaderValue::from_static(BUSY_RETRY_AFTER_S));
            return r;
        }
        ReplyError::NotFound(_) => StatusCode::NOT_FOUND,
        ReplyError::BadRequest(_) => StatusCode::UNPROCESSABLE_ENTITY,
        ReplyError::Conflict(_) => StatusCode::CONFLICT,
        ReplyError::Failed(_) => failed,
    };
    error(status, &e.to_string())
}

/// `POST /api/command`: a `Command`; `{"step": n}`, or 422 with why it was refused.
async fn command(State(app): State<AppState>, body: Bytes) -> Response {
    let cmd: Command = match parse(&body) {
        Ok(cmd) => cmd,
        Err(r) => return r,
    };
    ask(&app, Request::Command(cmd), StatusCode::OK, StatusCode::INTERNAL_SERVER_ERROR).await
}

#[derive(Deserialize)]
struct FastForwardBody {
    days: u64,
}

/// `POST /api/fast-forward`: `{"days": n}`; 202 `{"days": n}` as soon as it starts. The
/// simulation answers when it starts, not when it ends; frames show the progress.
async fn fast_forward(State(app): State<AppState>, body: Bytes) -> Response {
    let FastForwardBody { days } = match parse(&body) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let Some(days) = u32::try_from(days).ok().filter(|d| (1..=MAX_FAST_FORWARD_DAYS).contains(d)) else {
        let why = format!("days must be between 1 and {MAX_FAST_FORWARD_DAYS}");
        return error(StatusCode::UNPROCESSABLE_ENTITY, &why);
    };
    ask(&app, Request::FastForward { days }, StatusCode::ACCEPTED, StatusCode::INTERNAL_SERVER_ERROR).await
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
    ask(&app, Request::Rollback { day }, StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY).await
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

/// Each client address may ask `per_s` questions in any second. Addresses are remembered only
/// while they have asked within the last second, and at most `max_clients` at a time; a new
/// address finding the table full of live ones is refused, so the table never outgrows its cap.
pub struct QuestionLimit {
    per_s: usize,
    max_clients: usize,
    /// For each address, when it asked within the last second, oldest first.
    asked: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

const WINDOW: Duration = Duration::from_secs(1);

impl QuestionLimit {
    pub fn new(per_s: usize, max_clients: usize) -> QuestionLimit {
        QuestionLimit { per_s, max_clients, asked: Mutex::new(HashMap::new()) }
    }

    /// Whether `ip` may ask now; counts the question when it may.
    pub fn allow(&self, ip: IpAddr) -> bool {
        self.allow_at(ip, Instant::now())
    }

    fn allow_at(&self, ip: IpAddr, now: Instant) -> bool {
        let fresh = |t: &Instant| now.saturating_duration_since(*t) < WINDOW;
        let mut asked = self.asked.lock().expect("nothing panics holding the lock");
        if !asked.contains_key(&ip) && asked.len() >= self.max_clients {
            asked.retain(|_, times| times.back().is_some_and(fresh));
            if asked.len() >= self.max_clients {
                return false;
            }
        }
        let times = asked.entry(ip).or_default();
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

/// 429 for a client that has asked too many questions in the last second.
async fn limit_questions(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: HttpRequest,
    next: Next,
) -> Response {
    if !app.questions.allow(peer.ip()) {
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

async fn inspect_reply(app: &AppState, q: Question) -> Response {
    ask(app, Request::Inspect(q), StatusCode::OK, StatusCode::INTERNAL_SERVER_ERROR).await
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
    let dir = app.store_log_dir.clone();
    let read = tokio::task::spawn_blocking(move || inspect::history(&dir, &field, from_day, to_day)).await;
    match read {
        Ok(Ok(value)) => axum::Json(value).into_response(),
        Ok(Err(InspectError::NotFound(m))) => error(StatusCode::NOT_FOUND, &m),
        Ok(Err(InspectError::BadRequest(m))) => error(StatusCode::BAD_REQUEST, &m),
        Ok(Err(InspectError::Internal(m))) => error(StatusCode::INTERNAL_SERVER_ERROR, &m),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "reading the history failed"),
    }
}

/// The embedded files of the page.
async fn file(uri: Uri) -> Response {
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
    use reef_core::{Params, World, WorldConfig};
    use serde_json::Value;
    use std::io::Read;

    /// The first frame of a tank, which carries films and light, and the light it carries.
    fn first_frame() -> Frame {
        let w = World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 }, Params::default_params(), 0)
            .unwrap();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert!(f.films.is_some() && f.light.is_some());
        f
    }

    /// The frame after `previous`, with new films and light where given (each byte that
    /// value), the held ones otherwise.
    fn next_with(previous: &Frame, films: Option<u8>, light: Option<u8>) -> Arc<Frame> {
        let new = |v: Option<u8>, held: &Arc<Vec<u8>>| match v {
            Some(v) => (true, Arc::new(vec![v; held.len()])),
            None => (false, held.clone()),
        };
        let (films_new, films_held) = new(films, &previous.films_held);
        let (light_new, light_held) = new(light, &previous.light_held);
        Arc::new(Frame {
            step: previous.step + 1,
            films: films_new.then(|| films_held.clone()),
            light: light_new.then(|| light_held.clone()),
            films_held,
            light_held,
            ..previous.clone()
        })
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
        assert_eq!((t["films"].as_bool(), t["light"].as_bool()), (Some(false), Some(true)));
        assert_eq!(msgs.len(), 2);
        let (tag, step, light) = picture(&msgs[1]);
        assert_eq!((tag, step), (wire::TAG_LIGHT, 2));
        assert_eq!(light, *f2.light_held);
        // the light is not sent again while it stays what viewers hold
        let f3 = next(&f2, None);
        tx.send_replace(f3);
        let msgs = viewer.recv().await.unwrap();
        assert_eq!(msgs.len(), 1);
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 3);
        assert_eq!(t["light"], false);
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
        assert_eq!((t["films"].as_bool(), t["light"].as_bool()), (Some(true), Some(false)));
        assert_eq!(msgs.len(), 2);
        let (tag, step, films) = picture(&msgs[1]);
        assert_eq!((tag, step), (wire::TAG_FILMS, 2));
        assert_eq!(films, *f2.films_held);
        // a joining viewer gets them too
        let (msgs, _) = stream.join().unwrap();
        assert_eq!(picture(&msgs[1]).2, *f2.films_held);
        // and they are not sent again while they stay what viewers hold
        tx.send_replace(next(&f2, None));
        let msgs = viewer.recv().await.unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(text(&msgs[0])["films"], false);
    }

    #[tokio::test]
    async fn the_state_text_says_no_pictures_follow() {
        let (_tx, rx) = watch::channel(Arc::new(first_frame()));
        let stream = Stream::start(rx, StreamOptions::default());
        let v: Value = serde_json::from_str(stream.state_text().as_str()).unwrap();
        assert_eq!(v["t"], "frame");
        assert_eq!((v["films"].as_bool(), v["light"].as_bool()), (Some(false), Some(false)));
    }

    #[tokio::test]
    async fn a_joining_viewer_gets_films_and_light_when_the_newest_frame_has_neither() {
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
        assert_eq!(msgs.len(), 3);
        let t = text(&msgs[0]);
        assert_eq!(t["step"], 3);
        assert_eq!((t["films"].as_bool(), t["light"].as_bool()), (Some(true), Some(true)));
        let (tag, step, films) = picture(&msgs[1]);
        assert_eq!((tag, step), (wire::TAG_FILMS, 0));
        assert_eq!(films, **f0.films.as_ref().unwrap());
        let (tag, _, light) = picture(&msgs[2]);
        assert_eq!(tag, wire::TAG_LIGHT);
        assert_eq!(light, *f2.light_held);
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
        assert_eq!(t["light"], true);
        let (tag, _, light) = picture(msgs.last().unwrap());
        assert_eq!(tag, wire::TAG_LIGHT);
        assert_eq!(light, *f2.light_held);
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
        let busy = reply_error(&ReplyError::Busy, StatusCode::INTERNAL_SERVER_ERROR);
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
            assert_eq!(reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR).status(), status, "{e:?}");
        }
        let failed = reply_error(&ReplyError::Failed(m()), StatusCode::UNPROCESSABLE_ENTITY);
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

    #[test]
    fn a_client_may_ask_four_a_second_and_the_table_stays_bounded() {
        let ip = |n: u8| IpAddr::from([10, 0, 0, n]);
        let limit = QuestionLimit::new(4, 3);
        let t0 = Instant::now();
        for _ in 0..4 {
            assert!(limit.allow_at(ip(1), t0));
        }
        assert!(!limit.allow_at(ip(1), t0));
        assert!(limit.allow_at(ip(2), t0));
        // others are not held back by the first
        assert!(limit.allow_at(ip(3), t0));
        // full of live addresses: a new one is refused
        assert!(!limit.allow_at(ip(4), t0));
        // a second later, the old are dropped and the first may ask again
        let t1 = t0 + Duration::from_millis(1100);
        assert!(limit.allow_at(ip(4), t1));
        assert!(limit.allow_at(ip(1), t1));
        assert!(limit.asked.lock().unwrap().len() <= 3);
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
}
