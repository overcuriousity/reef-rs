//! The `reef` program, driven the way a person would drive it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use reef_core::config::STEPS_PER_DAY;

fn reef(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_reef")).current_dir(dir).args(args).output().expect("the program starts")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("reef-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Puts the smallest tank into `dir` as `a.reef`. It is made by `reef new` once per run of these
/// tests, as making a tank takes a second or two, and copied for each test.
fn small_world(dir: &Path) {
    static MADE: OnceLock<PathBuf> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let template = temp_dir("template");
        let new = ["new", "--seed", "7", "--length-cells", "75", "--depth-m", "0.3", "--start-unix", "0"];
        let o = reef(&template, &[&new[..], &["--out", "a.reef"]].concat());
        assert!(o.status.success(), "{}", stderr(&o));
        template.join("a.reef")
    });
    std::fs::copy(made, dir.join("a.reef")).unwrap();
}

/// Rewrites `dir/a.reef` with its clock moved so that the tank's step 0 is `start_unix`.
fn set_start(dir: &Path, start_unix: i64) {
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    w.clock.start_unix_s = start_unix;
    reef_core::save(&w, &dir.join("a.reef")).unwrap();
}

fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// The smallest tank as `a.reef` in `dir`, a minute behind real time: a server started on it
/// catches up six steps and then runs live, a step every ten seconds, instead of catching up
/// most of a day as it would on a tank whose clock starts in 1970.
fn live_world(dir: &Path) {
    small_world(dir);
    set_start(dir, now_unix() - 60);
}

#[test]
fn new_run_info() {
    let dir = temp_dir("new-run-info");
    small_world(&dir);
    assert!(dir.join("a.reef").exists());
    let o = reef(&dir, &["run", "a.reef", "--days", "0.01", "--log", "logs", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(dir.join("b.reef").exists());
    assert!(dir.join("logs/measurements-day-000000.jsonl").exists());
    let o = reef(&dir, &["info", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("step 86"), "0.01 days is 86.4 steps and rounds down:\n{text}");
    assert!(text.contains("72.9 L"), "{text}");
    assert!(text.contains("8 strains"), "{text}");
    let o = reef(&dir, &["info", "a.reef"]);
    assert!(stdout(&o).contains("step 0"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn info_lists_the_colonies() {
    use reef_core::config::{FINE, Layer};
    use reef_core::equipment::{BrainChoice, Command as TankCommand};
    let dir = temp_dir("info-colonies");
    small_world(&dir);
    // a frag of xenia on the first place of the front layer that takes one, set by command
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    let (x, y) = (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .find(|(x, y)| w.corals.can_place_shop([&w.grid, &w.front], 1, Layer::Front, *x, *y, &w.params).is_ok())
        .expect("room for a frag");
    w.apply(TankCommand::AddCoral {
        species: "pulsing_xenia".into(),
        form: w.corals.species[1].forms[0].name.clone(),
        brain: BrainChoice::Naive,
        layer: Layer::Front,
        x,
        y,
    })
    .unwrap();
    reef_core::save(&w, &dir.join("c.reef")).unwrap();
    let o = reef(&dir, &["info", "c.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    // (a 5 cm frag: as many patches as it has cells, a stalk being tissue throughout)
    let cells = w.corals.colonies[0].cells.len();
    assert!(cells > 12);
    assert!(text.contains(&format!("corals    1 colonies, 1 alive, {cells} patches")), "{text}");
    let line = text.lines().find(|l| l.contains("pulsing_xenia")).unwrap_or_else(|| panic!("no colony line:\n{text}"));
    assert!(
        line.contains("#1")
            && line.contains("front")
            && line.contains("alive")
            && line.contains(&format!("{cells} cells")),
        "{line}"
    );
    assert!(text.contains("rock layer:") && text.contains("front layer: 0 rock and"), "{text}");
    // every species in the file states its needs
    let needs: Vec<&str> = text.lines().map(str::trim).filter(|l| l.starts_with("needs: light from")).collect();
    assert_eq!(needs.len(), 2, "{text}");
    assert!(needs[0].contains("saturation above 1.0; feeds on particles, drifting microbes"), "{}", needs[0]);
    assert!(needs[1].contains("°C; feeds on"), "a soft coral states no saturation: {}", needs[1]);
    let stock = reef_core::coral::species::built_in()[1].stock.len();
    assert!(text.contains(&format!("species   pulsing_xenia, {stock} stock networks")), "{text}");
    // a tank without corals says so
    let o = reef(&dir, &["info", "a.reef"]);
    assert!(stdout(&o).contains("corals    0 colonies, 0 alive, 0 patches"), "{}", stdout(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

/// The one call of `reef hatch` through the program: 2 networks, 1 generation, 12 steps.
#[test]
fn hatch_writes_a_stock() {
    let dir = temp_dir("hatch");
    let args = ["hatch", "--species", "pulsing_xenia", "--population", "2", "--generations", "1", "--steps", "12"];
    let o = reef(&dir, &[&args[..], &["--threads", "2", "--out", "stock"]].concat());
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("generation 1 of 1"), "{text}");
    assert!(text.contains("crates/reef-core/species/pulsing_xenia/stock.bin"), "where to copy it: {text}");
    let stock = std::fs::read(dir.join("stock/stock.bin")).unwrap();
    assert_eq!(reef_core::coral::species::read_stock("pulsing_xenia", &stock).unwrap().len(), 2);
    let log = std::fs::read_to_string(dir.join("stock/hatch-log.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 3, "{log}");
    assert!(log.lines().last().unwrap().contains("\"seeded\""), "{log}");
    // an unknown species is an error, and nothing is written
    let o = reef(&dir, &["hatch", "--species", "acropora", "--out", "none"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("acropora"), "{}", stderr(&o));
    assert!(!dir.join("none").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn run_prints_one_line_per_tank_day() {
    let dir = temp_dir("progress");
    small_world(&dir);
    let day_lines = |o: &Output| stdout(o).lines().filter(|l| l.starts_with("day ")).count();
    // eight steps within day 0: no day ends, so no line
    let o = reef(&dir, &["run", "a.reef", "--days", "0.001", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(day_lines(&o), 0, "{}", stdout(&o));
    assert!(!dir.join("logs").exists(), "no log directory unless asked for");
    // the same eight steps from five steps before the end of day 0: one day ends, one line
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    w.step = STEPS_PER_DAY - 5;
    reef_core::save(&w, &dir.join("late.reef")).unwrap();
    let o = reef(&dir, &["run", "late.reef", "--days", "0.001", "--threads", "2", "--out", "c.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert_eq!(day_lines(&o), 1, "{text}");
    assert!(text.contains("day 1: ammonia"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn run_feeds_a_tank_with_coral_and_hands_the_feeder_back() {
    let dir = temp_dir("run-feeds");
    small_world(&dir);
    let feeding =
        |o: &Output| stdout(o).lines().filter(|l| l.starts_with("feeding: ")).map(String::from).collect::<Vec<_>>();
    // no coral and no animals: nothing to feed
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    w.animals.list.clear();
    w.animals.pools.clear();
    reef_core::save(&w, &dir.join("empty.reef")).unwrap();
    let o = reef(&dir, &["run", "empty.reef", "--days", "0.0005", "--out", "b.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(feeding(&o), ["feeding: none (nothing living that is fed)"]);
    // a frag: fed for the run (four steps), and the tank's feeder comes back as it was
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    reef::hatch::side_world::place(&mut w, 0, &reef_core::coral::brain::naive_net()).unwrap();
    reef_core::save(&w, &dir.join("frag.reef")).unwrap();
    let o = reef(&dir, &["run", "frag.reef", "--days", "0.0005", "--out", "c.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let lines = feeding(&o);
    assert!(
        lines.len() == 1
            && lines[0].ends_with("mg today at noon, by the living (corals 2 %, tisbe 10 % of their carbon a day)"),
        "{lines:?}"
    );
    assert_eq!(reef_core::load(&dir.join("c.reef")).unwrap().equip.feeder, w.equip.feeder);
    // --no-feed: the run says so and the feeder comes back as it was
    let o = reef(&dir, &["run", "frag.reef", "--days", "0.0005", "--no-feed", "--out", "d.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(feeding(&o), ["feeding: none (--no-feed)"]);
    assert_eq!(reef_core::load(&dir.join("d.reef")).unwrap().equip.feeder, w.equip.feeder);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_world_gone_wrong_is_not_saved() {
    use reef_core::fields::Field;
    let dir = temp_dir("gone-wrong");
    small_world(&dir);
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    w.pool[Field::Tan as usize] = f64::NAN;
    reef_core::save(&w, &dir.join("nan.reef")).unwrap();
    let o = reef(&dir, &["run", "nan.reef", "--days", "0.001", "--out", "b.reef"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("open water Tan is NaN"), "{}", stderr(&o));
    assert!(!dir.join("b.reef").exists(), "nothing is saved");
    // finite when loaded, but not after a step: caught by the run itself
    let mut w = reef_core::load(&dir.join("a.reef")).unwrap();
    w.pool[Field::Dic as usize] = f64::MAX;
    reef_core::save(&w, &dir.join("huge.reef")).unwrap();
    let o = reef(&dir, &["run", "huge.reef", "--days", "0.01", "--out", "c.reef"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("the world went wrong: open water"), "{}", stderr(&o));
    assert!(!dir.join("c.reef").exists(), "nothing is saved");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn info_of_reference_tank_shows_its_volume() {
    // a new tank of the default size, loaded and not stepped
    let dir = temp_dir("reference");
    let o = reef(&dir, &["new", "--seed", "7", "--out", "r.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let o = reef(&dir, &["info", "r.reef"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("454.9 L"), "{text}");
    assert!(text.contains("216 x 90"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unwritable_log_dir_fails_cleanly() {
    let dir = temp_dir("unwritable");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["run", "a.reef", "--days", "0.001", "--log", "/proc/nope", "--out", "b.reef"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("/proc/nope"), "{}", stderr(&o));
    assert!(!dir.join("b.reef").exists(), "nothing is written when the run cannot start");
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_to_overwrite_its_input() {
    let dir = temp_dir("overwrite");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    for out in ["a.reef", "./a.reef"] {
        let o = reef(&dir, &["run", "a.reef", "--days", "0.01", "--out", out]);
        assert_eq!(o.status.code(), Some(1), "--out {out}");
    }
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn layouts_writes_one_png_per_seed() {
    let dir = temp_dir("layouts");
    let o = reef(&dir, &["layouts", "--seeds", "1,2", "--length-cells", "75", "--out", "previews"]);
    assert!(o.status.success(), "{}", stderr(&o));
    for seed in [1, 2] {
        let path = dir.join(format!("previews/layout-{seed}.png"));
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let reader = dec.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (75, 90));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_input_is_an_error_not_a_crash() {
    let dir = temp_dir("bad");
    std::fs::write(dir.join("notes.txt"), b"this is not a world").unwrap();
    let o = reef(&dir, &["info", "notes.txt"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("not a reef world file"), "{}", stderr(&o));
    assert_eq!(reef(&dir, &["info", "missing.reef"]).status.code(), Some(1));
    // a tank outside the allowed sizes
    let o = reef(&dir, &["new", "--seed", "1", "--length-cells", "20", "--out", "tiny.reef"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(!dir.join("tiny.reef").exists());
    // a negative or absurd duration
    small_world(&dir);
    for days in ["-1", "nan", "1e12"] {
        let o = reef(&dir, &["run", "a.reef", "--days", days, "--out", "b.reef"]);
        assert_ne!(o.status.code(), Some(0), "--days {days} was accepted");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bench_reports_step_times() {
    let dir = temp_dir("bench");
    small_world(&dir);
    let before = std::fs::read(dir.join("a.reef")).unwrap();
    let o = reef(&dir, &["bench", "a.reef", "--steps", "20", "--threads", "1"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let text = stdout(&o);
    assert!(text.contains("mean") && text.contains("worst") && text.contains("ms"), "{text}");
    assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before, "bench never changes the file");
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- reef serve ----

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Stdio};

/// Makes the started program die with the thread that starts it, that is with its test, also
/// when the test process itself is killed (a timeout, an interrupted run) and nothing is dropped.
/// Servers left over that way were found still running hours later.
fn dies_with_its_test(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            cmd.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                // the test may have ended before the line above
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    cmd
}

/// A running `reef serve`; killed when dropped, so that a failing test leaves nothing behind.
struct Server {
    child: Child,
    lines: BufReader<ChildStdout>,
}

impl Server {
    fn start(dir: &Path, args: &[&str]) -> Server {
        Server::start_with_env(dir, args, &[])
    }

    fn start_with_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Server {
        let mut child = dies_with_its_test(&mut Command::new(env!("CARGO_BIN_EXE_reef")))
            .current_dir(dir)
            .envs(env.iter().copied())
            .arg("serve")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(std::fs::File::create(dir.join("server.err")).unwrap())
            .spawn()
            .expect("the program starts");
        let lines = BufReader::new(child.stdout.take().unwrap());
        Server { child, lines }
    }

    fn listening_line(&mut self) -> String {
        let mut line = String::new();
        self.lines.read_line(&mut line).expect("the server prints its line");
        line.trim_end().to_string()
    }

    /// Everything the server has written on stderr so far.
    fn stderr_text(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("server.err")).unwrap_or_default()
    }

    /// Waits at most `secs` seconds for the exit; panics if it does not come.
    fn wait_exit(&mut self, secs: u64) -> std::process::ExitStatus {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(std::time::Instant::now() < until, "the server did not exit within {secs} s");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn sigterm(&self) {
        let status = Command::new("kill").args(["-TERM", &self.child.id().to_string()]).status().unwrap();
        assert!(status.success());
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `(address, step)` from `listening on http://ADDR, tank day D, step N, controls on|off`.
fn parse_listening(line: &str) -> (String, u64) {
    let rest = line.strip_prefix("listening on http://").unwrap_or_else(|| panic!("not the listening line: {line}"));
    let (addr, rest) = rest.split_once(", tank day ").unwrap();
    let step = rest.split_once(", step ").unwrap().1.split_once(',').unwrap().0;
    (addr.to_string(), step.parse().unwrap())
}

/// The status line and body of a plain GET.
fn get(addr: &str, path: &str) -> (String, String) {
    get_with(addr, path, "")
}

/// The status line and body of a POST of a JSON body, with extra header lines.
fn post_with(addr: &str, path: &str, headers: &str, body: &str) -> (String, String) {
    let mut conn = std::net::TcpStream::connect(addr).unwrap();
    conn.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(
        conn,
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\n{headers}Content-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut text = String::new();
    conn.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

/// A GET with extra header lines, each ending in `\r\n`.
fn get_with(addr: &str, path: &str, headers: &str) -> (String, String) {
    let mut conn = std::net::TcpStream::connect(addr).unwrap();
    conn.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(conn, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n{headers}Connection: close\r\n\r\n").unwrap();
    let mut text = String::new();
    conn.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

/// A data directory without a tank is served all the same: the aquarium is made in the browser.
#[test]
fn serve_without_a_tank_starts_and_says_so() {
    let dir = temp_dir("serve-no-tank");
    let mut server = Server::start(&dir, &["--data", "data", "--listen", "127.0.0.1:0"]);
    let line = server.listening_line();
    assert!(line.starts_with("listening on http://127.0.0.1:"), "{line}");
    assert!(line.contains("no aquarium yet") && line.ends_with("controls off"), "{line}");
    let addr = line.trim_start_matches("listening on http://").split(',').next().unwrap().to_string();
    let (status, body) = get_with(&addr, "/api/state", "");
    assert!(status.contains("200") && body.contains("\"NoTank\""), "{status} {body}");
    server.sigterm();
    assert!(server.wait_exit(30).success());
    assert!(!dir.join("data/world.reef").exists(), "no tank was made");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_refuses_to_overwrite_a_tank() {
    let dir = temp_dir("serve-overwrite");
    live_world(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    parse_listening(&server.listening_line());
    server.sigterm();
    assert!(server.child.wait().unwrap().success());
    let before = std::fs::read(dir.join("data/world.reef")).unwrap();
    let o = reef(&dir, &["serve", "--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("already holds a tank"), "{}", stderr(&o));
    assert_eq!(std::fs::read(dir.join("data/world.reef")).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_starts_answers_and_saves_on_sigterm() {
    let dir = temp_dir("serve-run");
    live_world(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    let line = server.listening_line();
    assert!(line.ends_with("controls off"), "{line}");
    let (addr, start_step) = parse_listening(&line);
    assert!(!addr.ends_with(":0"), "the real port is printed: {line}");
    let (status, body) = get(&addr, "/api/state");
    assert!(status.contains("200"), "{status}");
    assert!(body.contains('{'), "{body}");
    let (status, page) = get(&addr, "/");
    assert!(status.contains("200"), "{status}");
    assert!(page.to_lowercase().contains("<html"), "{page}");
    server.sigterm();
    let status = server.child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
    let saved = reef_core::load(&dir.join("data/world.reef")).expect("the saved world loads");
    assert!(saved.step >= start_step, "saved step {} before the start {start_step}", saved.step);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_with_a_short_key_file_refuses_to_start() {
    let dir = temp_dir("serve-short-key");
    live_world(&dir);
    std::fs::write(dir.join("key"), "tooshort\n").unwrap();
    let o =
        reef(&dir, &["serve", "--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0", "--key-file", "key"]);
    assert_eq!(o.status.code(), Some(1));
    let text = stderr(&o);
    assert!(text.contains("24"), "{text}");
    assert!(!text.contains("tooshort"), "the key is never printed: {text}");
    assert!(!dir.join("data").exists(), "nothing is made when the start is refused");
    let o = reef(&dir, &["serve", "--data", "data", "--world", "a.reef", "--key-file", "missing"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("missing"), "{}", stderr(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_on_a_taken_address_says_so() {
    let dir = temp_dir("serve-taken");
    live_world(&dir);
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = taken.local_addr().unwrap().to_string();
    let o = reef(&dir, &["serve", "--data", "data", "--world", "a.reef", "--listen", &addr]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains(&addr), "{}", stderr(&o));
    assert!(!dir.join("data").exists(), "the data directory is left as it was");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_refuses_a_world_of_another_format() {
    let dir = temp_dir("serve-format");
    live_world(&dir);
    let mut bytes = std::fs::read(dir.join("a.reef")).unwrap();
    bytes[8..12].copy_from_slice(&99u32.to_le_bytes());
    std::fs::write(dir.join("new.reef"), bytes).unwrap();
    let o = reef(&dir, &["serve", "--data", "data", "--world", "new.reef", "--listen", "127.0.0.1:0"]);
    assert_eq!(o.status.code(), Some(1));
    let text = stderr(&o);
    assert!(text.contains("99") && text.contains("not supported"), "{text}");
    assert!(!dir.join("data").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Puts a copy of `a.reef` into `data/copies` as the copy of day 0, with no live file.
fn copy_only_data_dir(dir: &Path) {
    std::fs::create_dir_all(dir.join("data/copies")).unwrap();
    std::fs::copy(dir.join("a.reef"), dir.join("data/copies/day-000000.reef")).unwrap();
}

#[test]
fn serve_recovers_from_copies_when_the_live_file_is_gone() {
    let dir = temp_dir("serve-recover");
    live_world(&dir);
    copy_only_data_dir(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--listen", "127.0.0.1:0"]);
    parse_listening(&server.listening_line());
    let err = Server::stderr_text(&dir);
    assert!(err.contains("loaded the copy of day 0"), "{err}");
    server.sigterm();
    assert!(server.wait_exit(30).success());
    assert!(dir.join("data/world.reef").exists(), "the exit save makes the live file again");
    let log: String = std::fs::read_dir(dir.join("data/log"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    assert!(log.contains("loaded the copy of day 0"), "the log keeps the fall back: {log}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_refuses_a_world_over_copies() {
    let dir = temp_dir("serve-over-copies");
    live_world(&dir);
    copy_only_data_dir(&dir);
    let o = reef(&dir, &["serve", "--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("already holds a tank"), "{}", stderr(&o));
    assert!(!dir.join("data/world.reef").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_stops_with_a_viewer_connected() {
    let dir = temp_dir("serve-viewer");
    live_world(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    let (addr, _) = parse_listening(&server.listening_line());
    let mut viewer = std::net::TcpStream::connect(&addr).unwrap();
    viewer.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(
        viewer,
        "GET /stream HTTP/1.1\r\nHost: {addr}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    )
    .unwrap();
    let mut head = [0u8; 12];
    viewer.read_exact(&mut head).unwrap();
    assert!(String::from_utf8_lossy(&head).contains("101"), "{}", String::from_utf8_lossy(&head));
    server.sigterm();
    let status = server.wait_exit(15);
    assert_eq!(status.code(), Some(0));
    reef_core::load(&dir.join("data/world.reef")).expect("the saved world loads");
    drop(viewer);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_second_signal_does_not_spoil_the_save() {
    let dir = temp_dir("serve-two-signals");
    live_world(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    let (_, start_step) = parse_listening(&server.listening_line());
    server.sigterm();
    server.sigterm();
    assert_eq!(server.wait_exit(30).code(), Some(0));
    let saved = reef_core::load(&dir.join("data/world.reef")).expect("the saved world loads");
    assert!(saved.step >= start_step);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_with_a_key_file_says_controls_on() {
    let dir = temp_dir("serve-key");
    live_world(&dir);
    std::fs::write(dir.join("key"), "a-key-that-is-long-enough-1234\n").unwrap();
    let mut server =
        Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0", "--key-file", "key"]);
    let line = server.listening_line();
    assert!(line.ends_with("controls on"), "{line}");
    assert!(!line.contains("a-key-that"), "the key is never printed");
    server.sigterm();
    assert!(server.wait_exit(30).success());
    assert!(!Server::stderr_text(&dir).contains("a-key-that"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_behind_a_proxy_counts_forwarded_clients() {
    let dir = temp_dir("serve-proxy");
    live_world(&dir);
    let mut server =
        Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0", "--behind-proxy"]);
    let (addr, _) = parse_listening(&server.listening_line());
    let ask = |client: &str| {
        let header = format!("X-Forwarded-For: spoofed, {client}\r\n");
        get_with(&addr, "/api/cell?x=0&y=0", &header).0
    };
    // Four questions a second are allowed. Ask from A until it is refused (at most 40 times,
    // well over the limit however slow the machine); then B, with its own count, is answered.
    let mut refused_at = None;
    for n in 0..40 {
        let status = ask("203.0.113.1");
        if status.contains("429") {
            refused_at = Some(n);
            break;
        }
        assert!(status.contains("200"), "{status}");
    }
    assert!(refused_at.is_some(), "the forwarded client is limited");
    let second = ask("203.0.113.2");
    assert!(second.contains("200"), "another forwarded client is not: {second}");
    server.sigterm();
    assert!(server.wait_exit(30).success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_whose_exit_save_fails_says_so_and_exits_nonzero() {
    let dir = temp_dir("serve-save-fails");
    live_world(&dir);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    parse_listening(&server.listening_line());
    // a directory where the file goes: the save fails, also for root
    let live = dir.join("data/world.reef");
    std::fs::remove_file(&live).unwrap();
    std::fs::create_dir(&live).unwrap();
    server.sigterm();
    let status = server.wait_exit(30);
    assert!(!status.success(), "{status:?}");
    let err = Server::stderr_text(&dir);
    assert!(err.contains("exit save failed") && err.contains("world.reef"), "{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_moves_a_tank_run_ahead_offline_back_by_whole_days() {
    let dir = temp_dir("serve-ahead");
    // two days ahead of real time, less half an hour, as a tank run ahead offline
    let start = now_unix() + 2 * 86400 - 1800;
    small_world(&dir);
    set_start(&dir, start);
    let mut server = Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"]);
    parse_listening(&server.listening_line());
    let err = Server::stderr_text(&dir);
    assert!(err.contains("moved back 2 whole days"), "{err}");
    server.sigterm();
    assert!(server.wait_exit(30).success());
    // moved back two whole days: the time of day is the tank's own, and it is half an hour behind
    let saved = reef_core::load(&dir.join("data/world.reef")).expect("the saved world loads");
    assert_eq!(saved.clock.start_unix_s, start - 2 * 86400);
    let log: String = std::fs::read_dir(dir.join("data/log"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    assert!(log.contains("clock moved by -2 days"), "{log}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_whose_simulation_dies_says_so_and_exits_nonzero() {
    let dir = temp_dir("serve-sim-dies");
    // the tank is a minute behind real time, so it steps at once; the test hook makes it panic
    live_world(&dir);
    let mut server = Server::start_with_env(
        &dir,
        &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0"],
        &[("REEF_TEST_PANIC_AT_STEP", "3")],
    );
    // no signal: the dead simulation alone ends the server
    let status = server.wait_exit(60);
    assert_eq!(status.code(), Some(1), "{status:?}");
    let err = Server::stderr_text(&dir);
    assert!(err.contains("the simulation stopped") && err.contains("panicked"), "{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn serve_keeps_an_accepted_command_through_a_kill() {
    let dir = temp_dir("serve-command-kill");
    live_world(&dir);
    let key = "a-key-that-is-long-enough-1234";
    std::fs::write(dir.join("key"), format!("{key}\n")).unwrap();
    let mut server =
        Server::start(&dir, &["--data", "data", "--world", "a.reef", "--listen", "127.0.0.1:0", "--key-file", "key"]);
    let (addr, _) = parse_listening(&server.listening_line());
    let (status, body) = post_with(
        &addr,
        "/api/command",
        &format!("Authorization: Bearer {key}\r\n"),
        r#"{"SetTempTarget":{"celsius":27.0}}"#,
    );
    assert!(status.contains("200"), "{status} {body}");
    // killed: no exit save
    server.child.kill().unwrap();
    server.child.wait().unwrap();
    let saved = reef_core::load(&dir.join("data/world.reef")).expect("the live file loads");
    assert_eq!(saved.equip.heater.target_c, 27.0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn check_data_says_whether_the_program_reads_a_directory() {
    let dir = temp_dir("check-data");
    // an empty directory: no tank, readable
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    let o = reef(&dir, &["check-data", "empty"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("holds no tank"), "{}", stdout(&o));
    // a tank this program saved
    small_world(&dir);
    std::fs::create_dir_all(dir.join("good")).unwrap();
    std::fs::copy(dir.join("a.reef"), dir.join("good/world.reef")).unwrap();
    let o = reef(&dir, &["check-data", "good"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).starts_with("readable"), "{}", stdout(&o));
    // a live file that is no tank, and one of an older format
    std::fs::create_dir_all(dir.join("bad")).unwrap();
    std::fs::write(dir.join("bad/world.reef"), "not a tank").unwrap();
    let o = reef(&dir, &["check-data", "bad"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("world.reef"), "{}", stderr(&o));
    // (format 8: the header's version rewritten; the checksum covers the payload only)
    let mut old = std::fs::read(dir.join("a.reef")).unwrap();
    old[8..12].copy_from_slice(&8u32.to_le_bytes());
    std::fs::create_dir_all(dir.join("old")).unwrap();
    std::fs::write(dir.join("old/world.reef"), old).unwrap();
    let o = reef(&dir, &["check-data", "old"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("683fdf7"), "an older format names the program that carries it over: {}", stderr(&o));
    // a directory that is not there
    let o = reef(&dir, &["check-data", "missing"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("missing"), "{}", stderr(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

/// `install.sh` against a scratch root: it refuses what it cannot serve, and on a system it can
/// serve it installs the binary, the key and the unit, and leaves key and data alone when run
/// again. Nothing is downloaded: `REEF_BINARY` names the binary to install.
#[test]
fn the_installer_installs_into_a_scratch_root() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let checked = Command::new("sh").arg("-n").arg(&script).output().expect("sh runs");
    assert!(checked.status.success(), "install.sh is not valid sh: {}", stderr(&checked));
    let dir = temp_dir("installer");
    let run = |envs: &[(&str, &str)]| {
        let mut c = Command::new("sh");
        c.arg(&script).current_dir(&dir);
        c.env("REEF_PREFIX", dir.join("root"))
            .env("REEF_NO_SYSTEMD", "1")
            .env("REEF_BINARY", env!("CARGO_BIN_EXE_reef"));
        for (k, v) in envs {
            c.env(k, v);
        }
        c.output().expect("sh runs")
    };
    // another system is refused before anything is made
    let o = run(&[("REEF_UNAME_S", "Darwin")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("Linux"), "{}", stderr(&o));
    assert!(!dir.join("root").exists(), "nothing was made");
    let o = run(&[("REEF_UNAME_M", "aarch64")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("x86_64"), "{}", stderr(&o));

    let o = run(&[]);
    assert!(o.status.success(), "{}{}", stdout(&o), stderr(&o));
    let root = dir.join("root");
    assert!(root.join("usr/local/bin/reef").exists());
    let key = std::fs::read_to_string(root.join("etc/reef/key")).unwrap();
    assert!(key.trim().len() >= 32 && key.trim().chars().all(|c| c.is_ascii_alphanumeric()), "{key:?}");
    assert!(stdout(&o).contains(key.trim()), "the new key is shown once");
    let unit = std::fs::read_to_string(root.join("etc/systemd/system/reef.service")).unwrap();
    assert!(unit.contains("--listen 127.0.0.1:8080 --behind-proxy") && unit.contains("User=reef"), "{unit}");
    assert!(root.join("var/lib/reef").is_dir());

    // run again: the key stays and is not shown, the data stays
    std::fs::write(root.join("var/lib/reef/keep.txt"), "data").unwrap();
    let o = run(&[]);
    assert!(o.status.success(), "{}{}", stdout(&o), stderr(&o));
    assert_eq!(std::fs::read_to_string(root.join("etc/reef/key")).unwrap(), key);
    assert!(!stdout(&o).contains(key.trim()), "an old key is not shown again");
    assert_eq!(std::fs::read_to_string(root.join("var/lib/reef/keep.txt")).unwrap(), "data");

    // a new version that cannot read the data is not installed
    std::fs::write(root.join("var/lib/reef/world.reef"), "not a tank").unwrap();
    let before = std::fs::metadata(root.join("usr/local/bin/reef")).unwrap().modified().unwrap();
    let o = run(&[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("Moving to a new build"), "{}", stderr(&o));
    assert_eq!(std::fs::metadata(root.join("usr/local/bin/reef")).unwrap().modified().unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hatching_a_swarm_species_is_refused() {
    let dir = temp_dir("hatch-swarm");
    let o = reef(&dir, &["hatch", "--species", "tisbe", "--out", "none"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("swarm species have no hatchery"), "{}", stderr(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hatching_a_forager_runs_for_a_few_steps() {
    let dir = temp_dir("hatch-forager");
    small_world(&dir);
    let o = reef(&dir, &["hatch", "--species", "trochus", "--out", "out"]);
    assert!(!o.status.success() && stderr(&o).contains("--water"), "{}", stderr(&o));
    let args = ["hatch", "--species", "trochus", "--water", "a.reef", "--population", "2", "--generations", "1"];
    let o = reef(&dir, &[&args[..], &["--steps", "6", "--threads", "1", "--out", "out"]].concat());
    assert!(o.status.success(), "{}", stderr(&o));
    let bytes = std::fs::read(dir.join("out/stock.bin")).unwrap();
    let stock = reef_core::animal::forager::read_forager_stock("trochus", &bytes).unwrap();
    assert_eq!(stock.len(), 2);
    assert!(stdout(&o).contains("generation 1"), "{}", stdout(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn seed_forager_runs_on_a_tiny_tank() {
    let dir = temp_dir("seed-forager");
    small_world(&dir);
    let args = ["seed-forager", "trochus", "--tank", "a.reef", "--snails", "2", "--steps", "5", "--tries", "20"];
    let o = reef(&dir, &[&args[..], &["--out", "stock.bin"]].concat());
    assert!(o.status.success(), "{}", stderr(&o));
    let bytes = std::fs::read(dir.join("stock.bin")).unwrap();
    let stock = reef_core::animal::forager::read_forager_stock("trochus", &bytes).unwrap();
    assert_eq!(stock.len(), 8);
    assert_eq!(stdout(&o).lines().filter(|l| l.contains("agreement")).count(), 8, "{}", stdout(&o));
    let o = reef(&dir, &["seed-forager", "tisbe", "--tank", "a.reef", "--out", "x.bin"]);
    assert!(!o.status.success() && stderr(&o).contains("forager"), "{}", stderr(&o));
    std::fs::remove_dir_all(dir).unwrap();
}
