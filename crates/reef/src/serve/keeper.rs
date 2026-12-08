//! The key holder's part in a tank's life cycle: a new aquarium, export and import, restoring
//! from the archive, and the run-in's two buttons; and the routes of a server without a tank.
//!
//! What replaces the tank (`Op`) is not done here. A handler hands it to the server's loop
//! (`serve::run_rounds`), which stops the simulation, applies it to the data directory
//! (`apply`, through `lifecycle`) and builds the server's inner parts again. One operation is
//! taken per round; a second one meanwhile is refused with 409.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Query, Request as HttpRequest, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use reef_core::config::STEPS_PER_DAY;
use reef_core::{Params, Rockwork, World, WorldConfig};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};

use super::auth::{Key, Throttle};
use super::http::{self, CLOSE_STOPPED};
use super::lifecycle::{self, MAX_IMPORT_BYTES, RunInState, Why};
use super::sim::{ReplyError, Request, SimHandle, WallClock};
use super::store::Store;
use super::wire::PROTOCOL;

/// What a key holder asks of the tank's life cycle.
pub enum Op {
    New { length_cells: usize, depth_m: f64, seed: u64, rocks: Rockwork },
    Import { world: Box<World>, from_format: Option<u32> },
    RestoreArchive { id: String },
    AbandonRunIn,
}

pub type OpReply = Result<Value, (StatusCode, String)>;
pub type OpMsg = (Op, oneshot::Sender<OpReply>);

/// The handlers' end of the way to the server's loop. The first operation of a round is
/// taken; every later one is refused.
#[derive(Clone)]
pub struct Ops {
    tx: mpsc::Sender<OpMsg>,
    taken: Arc<AtomicBool>,
}

impl Ops {
    pub fn new() -> (Ops, mpsc::Receiver<OpMsg>) {
        let (tx, rx) = mpsc::channel(1);
        (Ops { tx, taken: Arc::default() }, rx)
    }

    /// Hands `op` to the loop and waits for what it came to.
    pub async fn ask(&self, op: Op) -> OpReply {
        let busy = || (StatusCode::CONFLICT, "the aquarium is being replaced".to_string());
        if self.taken.swap(true, Ordering::SeqCst) {
            return Err(busy());
        }
        let (reply, answer) = oneshot::channel();
        if self.tx.send((op, reply)).await.is_err() {
            return Err(busy());
        }
        answer.await.unwrap_or_else(|_| Err((StatusCode::INTERNAL_SERVER_ERROR, "the server stopped".into())))
    }
}

/// Applies `op` to the data directory `dir`, in which no simulation runs. What replaces a tank
/// archives it first. Answers `{"archived": id or null}`, an import also `carried_over_from`.
pub fn apply(dir: &Path, op: Op, now_unix_s: i64) -> OpReply {
    let failed = |e: String| (StatusCode::INTERNAL_SERVER_ERROR, e);
    let archived = |note: Option<lifecycle::ArchiveNote>| note.map(|n| n.id);
    match op {
        Op::New { length_cells, depth_m, seed, rocks } => {
            let cfg = WorldConfig { length_cells, depth_m, seed };
            cfg.validate().map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
            let world = World::create_with(cfg, &rocks, Params::default_params(), now_unix_s)
                .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
            let old = lifecycle::archive_live(dir, Why::NewAquarium, now_unix_s).map_err(failed)?;
            let run_in = RunInState { started_step: world.step, clear_days: 0, failed: false };
            lifecycle::install(dir, &world, Some(run_in), false).map_err(failed)?;
            Ok(json!({ "archived": archived(old) }))
        }
        Op::Import { world, from_format } => {
            let old = lifecycle::archive_live(dir, Why::Import, now_unix_s).map_err(failed)?;
            lifecycle::install(dir, &world, None, false).map_err(failed)?;
            if let Some(from) = from_format {
                lifecycle::note_carried_over(dir, &world, from);
            }
            Ok(json!({ "archived": archived(old), "carried_over_from": from_format }))
        }
        Op::RestoreArchive { id } => {
            if !lifecycle::list_archive(dir).iter().any(|n| n.id == id) {
                return Err((StatusCode::NOT_FOUND, format!("the archive has no entry {id}")));
            }
            let before: Vec<String> = lifecycle::list_archive(dir).into_iter().map(|n| n.id).collect();
            lifecycle::restore_archive(dir, &id, now_unix_s).map_err(failed)?;
            let new = lifecycle::list_archive(dir).into_iter().map(|n| n.id).find(|i| !before.contains(i));
            Ok(json!({ "archived": new }))
        }
        Op::AbandonRunIn => {
            if lifecycle::read_server_json(dir).run_in.is_none() {
                return Err((StatusCode::CONFLICT, "no run-in is under way".into()));
            }
            let old = lifecycle::archive_live(dir, Why::AbandonedRunIn, now_unix_s).map_err(failed)?;
            Ok(json!({ "archived": archived(old) }))
        }
    }
}

/// What the life cycle's handlers work with: the key, the way to the loop, the data directory,
/// and the simulation and its store if the server has a tank.
#[derive(Clone)]
pub struct Keeper {
    pub key: Option<Key>,
    pub throttle: Arc<Throttle>,
    pub ops: Ops,
    pub dir: PathBuf,
    pub tank: Option<(Arc<SimHandle>, Store)>,
    pub clock: Arc<dyn WallClock + Sync>,
    /// Becomes true when the round ends: connections that only wait then close.
    pub over: watch::Receiver<bool>,
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, axum::Json(json!({ "error": message }))).into_response()
}

fn answer(reply: OpReply) -> Response {
    match reply {
        Ok(value) => axum::Json(value).into_response(),
        Err((status, why)) => error(status, &why),
    }
}

async fn authorize(State(k): State<Keeper>, req: HttpRequest, next: Next) -> Response {
    match http::check_key(k.key.as_ref(), &k.throttle, req.headers()) {
        Ok(()) => next.run(req).await,
        Err(refused) => refused,
    }
}

/// The key holder's life-cycle routes, for a server with or without a tank.
pub fn routes(keeper: Keeper) -> Router {
    Router::new()
        .route("/api/import", post(import))
        .layer(DefaultBodyLimit::max(MAX_IMPORT_BYTES))
        .route("/api/layout", get(layout))
        .route("/api/tank/new", post(new_tank))
        .route("/api/export", get(export))
        .route("/api/restore", get(restore_list).post(restore))
        .route("/api/run-in/abandon", post(abandon))
        .route("/api/run-in/go-live", post(go_live))
        .route_layer(middleware::from_fn_with_state(keeper.clone(), authorize))
        .with_state(keeper)
}

/// The state and hello of a server without a tank.
pub fn no_tank_text(hello: bool) -> String {
    if hello {
        json!({ "t": "hello", "protocol": PROTOCOL, "mode": "NoTank" }).to_string()
    } else {
        json!({ "protocol": PROTOCOL, "mode": "NoTank" }).to_string()
    }
}

/// The routes of a server without a tank: the page, the state and a stream that say so, the
/// life-cycle routes, and 404 `no aquarium` for every other question.
pub fn no_tank_router(keeper: Keeper) -> Router {
    let over = keeper.over.clone();
    Router::new()
        .merge(routes(keeper))
        .route(
            "/api/state",
            get(|| async { ([(header::CONTENT_TYPE, "application/json")], no_tank_text(false)).into_response() }),
        )
        .route(
            "/stream",
            get(move |ws: WebSocketUpgrade| {
                let over = over.clone();
                // (a viewer has nothing long to say: as for a tank's viewers)
                let ws = ws.max_message_size(http::MAX_VIEWER_MESSAGE).max_frame_size(http::MAX_VIEWER_MESSAGE);
                async move { ws.on_upgrade(move |socket| no_tank_viewer(socket, over)) }
            }),
        )
        .route("/api/{*rest}", get(no_aquarium).post(no_aquarium))
        .route("/", get(http::file))
        .route("/{*path}", get(http::file))
}

async fn no_aquarium() -> Response {
    error(StatusCode::NOT_FOUND, "no aquarium")
}

/// A viewer of a server without a tank: told so once, then held until it leaves or the round
/// ends (a tank has come).
async fn no_tank_viewer(mut socket: WebSocket, mut over: watch::Receiver<bool>) {
    if socket.send(Message::Text(no_tank_text(true).into())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            changed = over.changed() => {
                if changed.is_err() || *over.borrow() {
                    break;
                }
            }
            msg = socket.recv() => {
                if !matches!(msg, Some(Ok(_))) {
                    return;
                }
            }
        }
    }
    let frame = axum::extract::ws::CloseFrame { code: CLOSE_STOPPED, reason: "stopped".into() };
    let _ = socket.send(Message::Close(Some(frame))).await;
}

#[derive(Deserialize)]
struct Size {
    length_cells: usize,
    depth_m: f64,
    seed: u64,
    /// Pieces of rock; what the length gets if missing (`Rockwork::for_length`).
    rocks: Option<usize>,
    /// The share of the water the rock rises into; what the length gets if missing.
    rock_height: Option<f64>,
}

impl Size {
    fn cfg(&self) -> Result<WorldConfig, Response> {
        let cfg = WorldConfig { length_cells: self.length_cells, depth_m: self.depth_m, seed: self.seed };
        cfg.validate().map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
        Ok(cfg)
    }

    fn rocks(&self) -> Result<Rockwork, Response> {
        let default = Rockwork::for_length(self.length_cells);
        let rocks =
            Rockwork { rocks: self.rocks.unwrap_or(default.rocks), height: self.rock_height.unwrap_or(default.height) };
        rocks.validate().map_err(|why| error(StatusCode::BAD_REQUEST, &why))?;
        Ok(rocks)
    }
}

/// `GET api/layout?length_cells=&depth_m=&seed=[&rocks=&rock_height=]`: the rockscape of that
/// seed and rock as a PNG, a pixel per cell, with the tank's litres in `X-Reef-Litres`.
async fn layout(query: Result<Query<Size>, QueryRejection>) -> Response {
    let Ok(Query(size)) = query else {
        return error(StatusCode::BAD_REQUEST, "length_cells, depth_m and seed are needed");
    };
    let (cfg, rocks) = match (size.cfg(), size.rocks()) {
        (Ok(cfg), Ok(rocks)) => (cfg, rocks),
        (Err(refused), _) | (_, Err(refused)) => return refused,
    };
    let litres = format!("{:.1}", cfg.gross_litres());
    let made = tokio::task::spawn_blocking(move || {
        reef_core::layout::layout_png(&reef_core::generate_layout_with(&cfg, &rocks))
    });
    match made.await {
        Ok(png) => (
            [
                (header::CONTENT_TYPE, "image/png".to_string()),
                (header::HeaderName::from_static("x-reef-litres"), litres),
            ],
            png,
        )
            .into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "the layout could not be drawn"),
    }
}

/// `POST api/tank/new {"length_cells","depth_m","seed"[,"rocks","rock_height"]}`: archives the
/// live tank, makes the new one and starts its run-in.
async fn new_tank(State(k): State<Keeper>, body: Bytes) -> Response {
    let size: Size = match serde_json::from_slice(&body) {
        Ok(size) => size,
        Err(e) => return error(StatusCode::BAD_REQUEST, &format!("bad request body: {e}")),
    };
    if let Err(refused) = size.cfg() {
        return refused;
    }
    let rocks = match size.rocks() {
        Ok(rocks) => rocks,
        Err(refused) => return refused,
    };
    // a fast forward refuses the save, and with it the new aquarium
    if let Some((sim, _)) = &k.tank
        && !run_in_under_way(&k)
        && let Err(refused) = ask_sim(sim, Request::Save).await
    {
        return refused;
    }
    answer(k.ops.ask(Op::New { length_cells: size.length_cells, depth_m: size.depth_m, seed: size.seed, rocks }).await)
}

/// Asks the simulation; its refusals as HTTP answers.
async fn ask_sim(sim: &SimHandle, request: Request) -> Result<Value, Response> {
    match sim.ask(request).await {
        Err(_) => Err(error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped")),
        Ok(Ok(value)) => Ok(value),
        Ok(Err(ReplyError::Conflict(why))) => Err(error(StatusCode::CONFLICT, &why)),
        Ok(Err(e)) => Err(http::reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST)),
    }
}

fn run_in_under_way(k: &Keeper) -> bool {
    lifecycle::read_server_json(&k.dir).run_in.is_some()
}

/// `GET api/export`: the live tank as a file, written between two steps.
async fn export(State(k): State<Keeper>) -> Response {
    let Some((sim, _)) = &k.tank else { return no_aquarium().await };
    if run_in_under_way(&k) {
        return error(StatusCode::CONFLICT, "the run-in is not finished");
    }
    let step = match ask_sim(sim, Request::Save).await {
        Ok(saved) => saved["step"].as_u64().unwrap_or(0),
        Err(refused) => return refused,
    };
    let live = super::store::live_file_in(&k.dir);
    let Ok(Ok(bytes)) = tokio::task::spawn_blocking(move || std::fs::read(live)).await else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "the live file could not be read");
    };
    let (y, m, d) = lifecycle::utc_date(k.clock.now_unix_s());
    let name = format!("attachment; filename=\"reef-{y:04}-{m:02}-{d:02}-day{}.reef\"", step / STEPS_PER_DAY);
    ([(header::CONTENT_TYPE, "application/octet-stream".to_string()), (header::CONTENT_DISPOSITION, name)], bytes)
        .into_response()
}

/// `POST api/import`: the body is a tank file. It is read and checked before anything is
/// stopped or archived.
async fn import(State(k): State<Keeper>, body: Bytes) -> Response {
    if run_in_under_way(&k) {
        return error(StatusCode::CONFLICT, "the run-in is under way");
    }
    let read = tokio::task::spawn_blocking(move || lifecycle::read_import(&body)).await;
    let (world, from_format) = match read {
        Ok(Ok(read)) => read,
        Ok(Err(why)) => return error(StatusCode::BAD_REQUEST, &why),
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "the file could not be read"),
    };
    // a fast forward refuses the save, and with it the import
    if let Some((sim, _)) = &k.tank
        && let Err(refused) = ask_sim(sim, Request::Save).await
    {
        return refused;
    }
    answer(k.ops.ask(Op::Import { world: Box::new(world), from_format }).await)
}

/// `GET api/restore`: the daily copies and the archive, both newest first.
async fn restore_list(State(k): State<Keeper>) -> Response {
    let mut copies = k.tank.as_ref().map_or_else(Vec::new, |(_, store)| store.copies());
    copies.reverse();
    let copies: Vec<Value> = copies.iter().map(|c| json!({ "day": c.day, "bytes": c.bytes })).collect();
    axum::Json(json!({ "copies": copies, "archive": lifecycle::list_archive(&k.dir) })).into_response()
}

#[derive(Deserialize)]
struct RestoreBody {
    copy: Option<u64>,
    archive: Option<String>,
}

/// `POST api/restore`: `{"copy": day}` goes back to a daily copy (a rollback);
/// `{"archive": "id"}` archives the live tank and puts the archived one in its place.
async fn restore(State(k): State<Keeper>, body: Bytes) -> Response {
    let body: RestoreBody = match serde_json::from_slice(&body) {
        Ok(body) => body,
        Err(e) => return error(StatusCode::BAD_REQUEST, &format!("bad request body: {e}")),
    };
    match (body.copy, body.archive) {
        (Some(day), None) => {
            let Some((sim, _)) = &k.tank else { return no_aquarium().await };
            match sim.ask(Request::Rollback { day }).await {
                Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "the simulation has stopped"),
                Ok(Ok(value)) => axum::Json(value).into_response(),
                Ok(Err(e)) => http::reply_error(&e, StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_REQUEST),
            }
        }
        (None, Some(id)) => {
            if !lifecycle::list_archive(&k.dir).iter().any(|n| n.id == id) {
                return error(StatusCode::NOT_FOUND, &format!("the archive has no entry {id}"));
            }
            if let Some((sim, _)) = &k.tank
                && !run_in_under_way(&k)
                && let Err(refused) = ask_sim(sim, Request::Save).await
            {
                return refused;
            }
            answer(k.ops.ask(Op::RestoreArchive { id }).await)
        }
        _ => error(StatusCode::BAD_REQUEST, "give either copy (a tank day) or archive (an entry's id)"),
    }
}

/// `POST api/run-in/abandon`: stops the run-in and leaves no tank; the unfinished tank is archived.
async fn abandon(State(k): State<Keeper>) -> Response {
    if !run_in_under_way(&k) {
        return error(StatusCode::CONFLICT, "no run-in is under way");
    }
    answer(k.ops.ask(Op::AbandonRunIn).await)
}

/// `POST api/run-in/go-live`: after a failed run-in, the tank goes live as it is.
async fn go_live(State(k): State<Keeper>) -> Response {
    let Some((sim, _)) = &k.tank else { return no_aquarium().await };
    match ask_sim(sim, Request::GoLive).await {
        Ok(value) => axum::Json(value).into_response(),
        Err(refused) => refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::lifecycle::{ServerJson, install, list_archive, read_server_json, write_server_json};
    use crate::test_world::small;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-keeper-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed_of(dir: &Path) -> u64 {
        reef_core::load(&super::super::store::live_file_in(dir)).unwrap().cfg.seed
    }

    #[test]
    fn a_new_tank_archives_the_old_and_starts_a_run_in() {
        let dir = temp("new");
        install(&dir, &small(3, 0), None, false).unwrap();
        let reply =
            apply(&dir, Op::New { length_cells: 75, depth_m: 0.3, seed: 4, rocks: Rockwork::for_length(75) }, 1000)
                .unwrap();
        let archive = list_archive(&dir);
        assert_eq!(archive.len(), 1);
        assert_eq!(reply["archived"], archive[0].id.as_str());
        assert_eq!(archive[0].why, Why::NewAquarium);
        assert_eq!(seed_of(&dir), 4);
        let run_in = read_server_json(&dir).run_in.expect("a new tank runs in");
        assert_eq!((run_in.started_step, run_in.clear_days, run_in.failed), (0, 0, false));
        // into an empty directory: nothing to archive
        let empty = temp("new-empty");
        let reply =
            apply(&empty, Op::New { length_cells: 75, depth_m: 0.3, seed: 4, rocks: Rockwork::for_length(75) }, 1000)
                .unwrap();
        assert!(reply["archived"].is_null());
        assert!(list_archive(&empty).is_empty());
        for d in [dir, empty] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn a_new_tank_of_a_wrong_size_changes_nothing() {
        let dir = temp("wrong-size");
        install(&dir, &small(3, 0), None, false).unwrap();
        let (status, _) =
            apply(&dir, Op::New { length_cells: 10, depth_m: 0.3, seed: 4, rocks: Rockwork::for_length(10) }, 1000)
                .unwrap_err();
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let no_rock = Rockwork { rocks: 0, height: 0.6 };
        let (status, _) =
            apply(&dir, Op::New { length_cells: 75, depth_m: 0.3, seed: 4, rocks: no_rock }, 1000).unwrap_err();
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(list_archive(&dir).is_empty());
        assert_eq!(seed_of(&dir), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abandoning_without_a_run_in_is_a_conflict() {
        let dir = temp("abandon");
        install(&dir, &small(3, 0), None, false).unwrap();
        assert_eq!(apply(&dir, Op::AbandonRunIn, 1000).unwrap_err().0, StatusCode::CONFLICT);
        assert_eq!(seed_of(&dir), 3);
        // with one: the tank goes to the archive and none is left
        let state = RunInState { started_step: 0, clear_days: 0, failed: false };
        write_server_json(&dir, &ServerJson { adopted: false, run_in: Some(state) }).unwrap();
        apply(&dir, Op::AbandonRunIn, 1000).unwrap();
        assert!(!super::super::store::holds_tank(&dir));
        assert_eq!(list_archive(&dir)[0].why, Why::AbandonedRunIn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restoring_an_unknown_entry_is_not_found() {
        let dir = temp("unknown");
        install(&dir, &small(3, 0), None, false).unwrap();
        assert_eq!(apply(&dir, Op::RestoreArchive { id: "none".into() }, 1000).unwrap_err().0, StatusCode::NOT_FOUND);
        assert!(list_archive(&dir).is_empty(), "the live tank was not archived for it");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_import_replaces_the_tank_and_says_where_it_came_from() {
        let dir = temp("import");
        install(&dir, &small(3, 0), None, false).unwrap();
        let reply = apply(&dir, Op::Import { world: Box::new(small(5, 0)), from_format: Some(6) }, 1000).unwrap();
        assert_eq!(reply["carried_over_from"], 6);
        assert_eq!(seed_of(&dir), 5);
        assert_eq!(read_server_json(&dir).run_in, None);
        assert!(!read_server_json(&dir).adopted, "an imported tank is still set for live running at the start");
        assert_eq!(list_archive(&dir)[0].why, Why::Import);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An import of an older format is in the current format on disk before the tank runs a
    /// step, and its log says that it was carried over.
    #[test]
    fn an_import_of_an_older_format_is_saved_in_the_current_one_and_noted() {
        let dir = temp("import-v7");
        install(&dir, &small(3, 0), None, false).unwrap();
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-v7.reef");
        let (world, from_format) = crate::serve::lifecycle::read_import(&std::fs::read(fixture).unwrap()).unwrap();
        assert_eq!(from_format, Some(7));
        let step = world.step;
        apply(&dir, Op::Import { world: Box::new(world), from_format }, 1000).unwrap();
        let (live, format) = reef_core::save::load_any(&dir.join("world.reef")).unwrap();
        assert_eq!((format, live.step), (reef_core::save::VERSION, step));
        let log = log_text(&dir);
        assert!(log.contains("file format 7 upgraded to 9"), "{log}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Everything in the log files of `dir`.
    fn log_text(dir: &std::path::Path) -> String {
        let mut text = String::new();
        for entry in std::fs::read_dir(dir.join("log")).into_iter().flatten().flatten() {
            text.push_str(&std::fs::read_to_string(entry.path()).unwrap_or_default());
        }
        text
    }

    #[test]
    fn only_the_first_operation_of_a_round_is_taken() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        rt.block_on(async {
            let (ops, mut rx) = Ops::new();
            let second = ops.clone();
            let first = tokio::spawn(async move { ops.ask(Op::AbandonRunIn).await });
            let (_, reply) = rx.recv().await.unwrap();
            assert_eq!(second.ask(Op::AbandonRunIn).await.unwrap_err().0, StatusCode::CONFLICT);
            reply.send(Ok(json!({ "archived": null }))).unwrap();
            assert!(first.await.unwrap().is_ok());
        });
    }

    #[test]
    fn no_tank_says_so_with_the_protocol() {
        let state: Value = serde_json::from_str(&no_tank_text(false)).unwrap();
        assert_eq!((state["protocol"].as_u64(), state["mode"].as_str()), (Some(PROTOCOL as u64), Some("NoTank")));
        assert_eq!(serde_json::from_str::<Value>(&no_tank_text(true)).unwrap()["t"], "hello");
    }
}
