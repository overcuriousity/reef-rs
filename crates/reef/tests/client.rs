//! The view's own tests: the pure modules of the page under Node, and the page in a browser.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use reef::serve::{TestOptions, start_for_test};
use reef_core::{Params, World, WorldConfig};

/// Runs each `*.test.mjs` in `client-tests/` under Node's test module; fails when a test fails
/// or a file runs no test. Without `node` on the path it says so and passes.
#[test]
fn client_unit_tests_pass() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("client-tests/ exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test.mjs")))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no tests in {}", dir.display());
    // One run per file, so that each file must run a test of its own. The file is run as a
    // script, not under `--test`: that runner counts a file without tests as one passing test,
    // while a script that registers none prints no summary at all.
    for file in &files {
        let out = match Command::new("node").arg("--test-reporter=tap").arg(file).current_dir(&dir).output() {
            Ok(out) => out,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // straight to stderr, past the test harness's capture, so that it is seen
                let _ = writeln!(std::io::stderr(), "skipped: node is not installed");
                return;
            }
            Err(e) => panic!("cannot run node: {e}"),
        };
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let name = file.display();
        assert!(out.status.success(), "the client tests in {name} failed:\n{text}");
        // the runner's summary, `# tests N`: a file that registers no test must not pass
        let ran = tests_run(&text).unwrap_or_else(|| panic!("no summary from node for {name}:\n{text}"));
        assert!(ran > 0, "{name} ran no tests:\n{text}");
    }
}

/// N from the line `# tests N` of node's summary.
fn tests_run(output: &str) -> Option<u64> {
    output.lines().find_map(|l| l.trim().strip_prefix("# tests ")?.trim().parse().ok())
}

#[test]
fn the_summary_is_read() {
    assert_eq!(tests_run("ok 1 - a\n# tests 3\n# suites 0\n# pass 3\n"), Some(3));
    assert_eq!(tests_run("# tests 0\n"), Some(0));
    assert_eq!(tests_run("ok 1 - a\n"), None);
}

/// The page in Chromium (Playwright), on the reference tank at the tank's noon in windows of
/// several sizes (`VIEWPORTS`) and at 02:00: `client-tests/browser.mjs` checks the canvas, the
/// whole-number scale, the lamp and the cabinet, the menu, the readouts, the lens, the key and Care, the drag, the
/// requests and the console, and
/// saves a screenshot of each in `target/client-screenshots/`. Every window is shown, also
/// after one failed: the failures of all are reported together at the end. Ignored: it needs
/// Chromium and Playwright, and making the full-size tank takes about half a minute.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs Chromium and Playwright; makes a full-size tank"]
async fn the_view_in_a_browser() {
    let made = Instant::now();
    // step 0 at 12:00 UTC, the tank's local time (offset 0)
    let noon = World::create(WorldConfig::reference(7), Params::default_params(), 12 * 3600).unwrap();
    eprintln!("the reference tank was made in {:.1} s", made.elapsed().as_secs_f64());
    let mut night = noon.clone();
    night.clock.start_unix_s = 2 * 3600;
    // art pixels: a cell of 6 mm is 4 art pixels of 1.5 mm across and down
    let scene = format!("{}x{}", 4 * noon.grid.w, 4 * noon.grid.h);
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/client-screenshots");

    // For comparing degrees of the eye's adaptation by eye: REEF_VIEW_DEGREES=0.3,0.5 adds
    // screenshots `noon-d03.png`, `noon-d05.png` made with the page's `?adapt=` test hook.
    let mut pages = vec![("tank-1920x1080.png".to_string(), String::new(), LEAST_AT_NOON, DEFAULT_VIEWPORT)];
    for viewport in VIEWPORTS {
        let name = viewport.replace('@', "-at-");
        pages.push((format!("tank-{name}.png"), String::new(), LEAST_AT_NOON, viewport));
    }
    for d in std::env::var("REEF_VIEW_DEGREES").unwrap_or_default().split(',').filter(|d| !d.is_empty()) {
        let tenths = (d.trim().parse::<f64>().expect("a degree is a number") * 10.0).round() as u32;
        pages.push((format!("noon-d{tenths:02}.png"), format!("?adapt={}", d.trim()), 0.0, DEFAULT_VIEWPORT));
    }
    let mut failures = Vec::new();
    let lit = run_in_browser(noon, &out, &pages, &scene, &mut failures).await[0];
    let at_night = [("tank-night.png".to_string(), String::new(), 0.0, DEFAULT_VIEWPORT)];
    let dark = run_in_browser(night, &out, &at_night, &scene, &mut failures).await[0];
    eprintln!("mean brightness: noon {lit:.2}, 02:00 {dark:.2}");
    // night is dark and not black: the picture is lifted (client/js/night.js), well below noon
    if dark.is_nan() || lit.is_nan() || dark >= lit / 2.0 || dark < 2.0 {
        failures.push(format!("night {dark} is not dark beside noon {lit}, or it is black"));
    }
    assert!(failures.is_empty(), "{} of the checks failed:\n{}", failures.len(), failures.join("\n"));
}

/// A server with one seat: the second page says the tank has all the viewers it can take and
/// when it tries again (`client-tests/full.mjs`; screenshot `full.png`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs Chromium and Playwright"]
async fn a_full_server_is_explained() {
    let small = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
    let world = World::create(small, Params::default_params(), 12 * 3600).unwrap();
    let server = start_for_test(world, TestOptions { max_viewers: 1, ..TestOptions::default() }).await;
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/client-screenshots");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests/full.mjs");
    let args = [script.display().to_string(), format!("http://{}/", server.addr), out.display().to_string()];
    let run = tokio::task::spawn_blocking(move || Command::new("node").args(&args).output()).await.unwrap();
    let output = run.expect("node runs");
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    eprintln!("{text}");
    server.shutdown().await;
    assert!(output.status.success(), "the page at a full server:\n{text}");
}

/// The corals in Chromium (`client-tests/corals-browser.mjs`): the smallest tank at its noon
/// with one frag of each species and a frag of Pocillopora's green form beside them (for the
/// glow), the Pocillopora frags set where `tools/place-frags` sets them, xenia in still water
/// (so that nothing but its beat moves its crown), next to the same tank without corals. The
/// canvas shows coral at each colony's cells, xenia's crown moves while it pulses, a click
/// on a coral opens the inspector with its species, and the Species panel lists two species.
/// Screenshots at noon and at night under a full moon go to `target/client-screenshots/`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs Chromium and Playwright"]
async fn corals_in_a_browser() {
    let small = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
    let bare = World::create(small, Params::default_params(), 12 * 3600).unwrap();
    let mut noon = bare.clone();
    // Pocillopora pink, xenia (in still water), Pocillopora green
    for (species, form, still) in [(0, 0, false), (1, 0, true), (0, 1, false)] {
        place_frag(&mut noon, species, form, still);
    }
    // Xenia's polyps out as far as a frag's network asks (half), where the simulation brings
    // them by itself in 300 s (out from 0 at `extend_s` = 600 s); the six steps served before
    // the page opens bring them only to 0.1, under the extension where the crown is drawn as
    // buds. Out and pulsing at half strength, its crown beats on the screen.
    for colony in noon.corals.colonies.iter_mut().filter(|c| c.species == 1) {
        for cell in &mut colony.cells {
            cell.ext = 0.5;
        }
    }
    // 02:00 of the night of a full moon (the moonlight shines then, at full strength)
    let mut night = noon.clone();
    let full = reef_core::light::NEW_MOON_UNIX_S + (reef_core::light::SYNODIC_DAYS * 43_200.0) as i64;
    night.clock.start_unix_s = full.div_euclid(86_400) * 86_400 + 2 * 3600;
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/client-screenshots");
    std::fs::create_dir_all(&out).unwrap();
    let colonies = out.join("corals-colonies.json");
    std::fs::write(&colonies, colonies_json(&noon)).unwrap();

    let (with, with_ticking) = serve_for_browser(noon).await;
    let (without, without_ticking) = serve_for_browser(bare).await;
    let (dark, dark_ticking) = serve_for_browser(night).await;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests/corals-browser.mjs");
    let args = [
        script.display().to_string(),
        format!("http://{}/", with.addr),
        format!("http://{}/", without.addr),
        format!("http://{}/", dark.addr),
        out.display().to_string(),
        colonies.display().to_string(),
    ];
    let run = tokio::task::spawn_blocking(move || Command::new("node").args(&args).output()).await.unwrap();
    let output = run.expect("node runs");
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    eprintln!("{text}");
    for ticking in [with_ticking, without_ticking, dark_ticking] {
        ticking.abort();
    }
    for server in [with, without, dark] {
        server.shutdown().await;
    }
    assert!(output.status.success(), "the corals in a browser:\n{text}");
}

/// Sets a frag of `species` in colour form `form` as `tools/place-frags` does: on rock-layer
/// sites where it can stand, at least 16 fine cells (along and down) from the frags set before,
/// in water of 0.15 m/s or more where there is such a site, the highest of them, among equals
/// the fastest water. With `still`, in water under 0.05 m/s (the page's `LEAN_SLIGHT_M_S`: no
/// lean, no flutter) in place of the fast water, among equals the slowest, and where the top
/// of its stalk pulses.
fn place_frag(w: &mut World, species: usize, form: usize, still: bool) {
    use reef_core::config::{FINE, Layer};
    let placed: Vec<(usize, usize)> =
        w.corals.colonies.iter().map(|c| (c.cells[0].x as usize, c.cells[0].y as usize)).collect();
    let occ = &w.corals.occ[Layer::Rock as usize];
    let (fw, fh) = (occ.w, occ.h);
    let (gw, gh) = (w.grid.w, fh / FINE);
    let speeds = w.speeds();
    let flow_at = |x: usize, y: usize| {
        let (ex, ey) = (x / FINE, y / FINE);
        let mut best = 0.0f32;
        for ny in ey.saturating_sub(1)..=(ey + 1).min(gh - 1) {
            for nx in ex.saturating_sub(1)..=(ex + 1).min(gw - 1) {
                best = best.max(speeds[Layer::Rock as usize].speed[ny * gw + nx]);
            }
        }
        best
    };
    let mut sites: Vec<(usize, usize, f32)> = (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .filter(|(x, y)| placed.iter().all(|(px, py)| px.abs_diff(*x) + py.abs_diff(*y) >= 16))
        .filter(|(x, y)| w.corals.can_place([&w.grid, &w.front], species, Layer::Rock, *x, *y, &w.params).is_ok())
        .map(|(x, y)| (x, y, flow_at(x, y)))
        .collect();
    if still {
        sites.retain(|s| s.2 < 0.05);
        sites.sort_by(|p, q| p.1.cmp(&q.1).then(p.2.total_cmp(&q.2)));
    } else {
        let fast: Vec<_> = sites.iter().filter(|s| s.2 >= 0.15).cloned().collect();
        if !fast.is_empty() {
            sites = fast;
        }
        sites.sort_by(|p, q| p.1.cmp(&q.1).then(q.2.total_cmp(&p.2)));
    }
    if still {
        // a sheltered site can hold a crown that touches no water, and does not pulse: the
        // first site whose crown pulses after the first six steps (one step of the bodies) of a
        // copy of the tank
        let pulses = |&(x, y, _): &(usize, usize, f32)| {
            let mut probe = w.clone();
            probe.add_frag(species, form, Layer::Rock, x, y).unwrap();
            for _ in 0..6 {
                probe.step();
            }
            let c = probe.corals.colonies.last().unwrap();
            let s = &c.stalks[0];
            // (the left cell of the stalk's far end)
            let end = s.far_end();
            c.cells.iter().any(|cell| cell.x == end.0 - 1 && cell.y == end.1 && cell.pulse > 0.0)
        };
        sites = sites.into_iter().filter(pulses).take(1).collect();
    }
    let (x, y, _) = *sites.first().expect("a site where the frag can stand");
    w.add_frag(species, form, Layer::Rock, x, y).unwrap();
}

/// The colonies for the browser script: id, species name, Latin name, layer (0 rock, 1 front),
/// fine cells, those of them with tissue, and for a soft coral its stalks as `{steps, angle}`.
fn colonies_json(w: &World) -> String {
    let rows: Vec<String> = w
        .corals
        .colonies
        .iter()
        .map(|c| {
            let sp = &w.corals.species[c.species as usize];
            let cells: Vec<String> = c.cells.iter().map(|cell| format!("[{},{}]", cell.x, cell.y)).collect();
            let patches: Vec<String> = c
                .cells
                .iter()
                .filter(|cell| cell.host_c > 0.0)
                .map(|cell| format!("[{},{}]", cell.x, cell.y))
                .collect();
            let stalks: Vec<String> = c
                .stalks
                .iter()
                .map(|s| {
                    let steps: Vec<String> = s.steps.iter().map(|p| format!("[{},{}]", p.x, p.y)).collect();
                    format!(r#"{{"steps":[{}],"angle":{}}}"#, steps.join(","), s.angle)
                })
                .collect();
            format!(
                r#"{{"id":{},"species":"{}","latin":"{}","layer":{},"cells":[{}],"patches":[{}],"stalks":[{}]}}"#,
                c.id,
                sp.name,
                sp.latin,
                c.layer as u8,
                cells.join(","),
                patches.join(","),
                stalks.join(",")
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// Serves `world` and lets the server run its first six steps (one light step: the light field
/// is recomputed for the world's own time of day); the limit on questions then counts by real
/// time, as the page's own budget does, for as long as the returned task runs.
async fn serve_for_browser(world: World) -> (reef::serve::TestServer, tokio::task::JoinHandle<()>) {
    let server = start_for_test(world, TestOptions::default()).await;
    server.clock.advance(60);
    let deadline = Instant::now() + Duration::from_secs(120);
    while server.sim.frames().borrow().step < 6 {
        assert!(Instant::now() < deadline, "the server did not run six steps");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let questions = server.question_clock.clone();
    let ticking = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            questions.advance(Duration::from_millis(100));
        }
    });
    (server, ticking)
}

/// The least mean brightness (0 to 255) of the tank as shown at the tank's noon. The whole
/// tank measured about 35.8 with the display constants of 2026-12-04 (38.6 on the 1920 × 1080
/// screenshot). With the picture of 2026-12-07 (rounded rock bodies shaded on their sides, the
/// bed's top, haze) the 1920 × 1080 screenshot measures 27.7. That this is no loss of light was
/// checked on one tank under one lamp, every channel full, in the program before that picture
/// and in this one (`docs/art/ui/screens-2026-12-07/before-branch-tank-lamp-full.png` and
/// `tank-fully-out.png`): the tank's mean is 21.8 before and 24.7 now, the sand 40.9 and 50.3,
/// a rock face 44.7 and 37.5.
const LEAST_AT_NOON: f64 = 24.0;

/// The window the page is otherwise shown in: CSS pixels at a device pixel ratio.
const DEFAULT_VIEWPORT: &str = "1920x1080@2";

/// The other windows: a small and a common laptop (the second with height left over for the
/// lamp and the cabinet), a phone held upright, an ultrawide screen (as good as the tank's
/// length), a 4K screen, and a laptop at a device pixel ratio that is not whole.
const VIEWPORTS: [&str; 6] = ["1280x720@1", "1366x768@1", "390x844@3", "3440x1440@1", "3840x2160@1", "1280x720@1.5"];

/// The key of the servers the page is shown from.
const KEY: &str = "a-key-for-the-browser-test-0123456789";

/// One showing of the page: screenshot name, query, least mean brightness, viewport.
type Page = (String, String, f64, &'static str);

/// Serves `world`, lets the server run its first six steps (one light step: the light field is
/// recomputed for the world's own time of day, and the frame of step 6 compares and resends the
/// light), then runs `browser.mjs` on the page once per entry of `pages` (screenshot name,
/// query, least mean brightness, viewport); returns the mean brightness measured on each (NaN
/// where none was printed). A page that failed adds its failed checks to `failures`.
async fn run_in_browser(world: World, out: &Path, pages: &[Page], scene: &str, failures: &mut Vec<String>) -> Vec<f64> {
    let options = TestOptions { key: Some(reef::serve::auth::Key::parse(KEY).unwrap()), ..TestOptions::default() };
    let server = start_for_test(world, options).await;
    server.clock.advance(60);
    let deadline = Instant::now() + Duration::from_secs(120);
    while server.sim.frames().borrow().step < 6 {
        assert!(Instant::now() < deadline, "the server did not run six steps");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // the limit on questions counts by a clock that stands still in tests: here it runs with
    // real time, as the page's own budget does
    let questions = server.question_clock.clone();
    let ticking = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            questions.advance(Duration::from_millis(100));
        }
    });
    let script: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests/browser.mjs");
    let mut means = Vec::new();
    for (name, query, least, viewport) in pages {
        let args = [
            script.display().to_string(),
            format!("http://{}/{query}", server.addr),
            out.display().to_string(),
            name.clone(),
            scene.to_string(),
            least.to_string(),
            viewport.to_string(),
            KEY.to_string(),
        ];
        let run = tokio::task::spawn_blocking(move || Command::new("node").args(&args).output()).await.unwrap();
        let output = run.expect("node runs");
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        eprintln!("{name}:\n{text}");
        let mean = text.lines().find_map(|l| l.strip_prefix("mean_brightness=")?.trim().parse().ok());
        if !output.status.success() {
            let failed: Vec<&str> = text.lines().filter(|l| l.starts_with("FAILED: ")).collect();
            if failed.is_empty() {
                failures.push(format!("{name} ({viewport}): the browser test failed:\n{text}"));
            }
            failures.extend(failed.iter().map(|l| format!("{name} ({viewport}): {}", &l["FAILED: ".len()..])));
        } else if mean.is_none() {
            failures.push(format!("{name} ({viewport}): no mean brightness in:\n{text}"));
        }
        means.push(mean.unwrap_or(f64::NAN));
    }
    ticking.abort();
    server.shutdown().await;
    means
}

/// The keeper's app in Chromium (`client-tests/keeper-browser.mjs`): on a server without a
/// tank the page says so; with the key a new aquarium is chosen from four rockscapes and runs
/// in; live, a frag from the shop is set by dragging and taken out again, and the aquarium is
/// saved to a file and loaded. On a second server, whose run-in cannot end, the run-in's
/// caption and progress show and abandoning it leaves no aquarium. The run-in's days are six
/// steps long here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs Chromium and Playwright"]
async fn the_keepers_app_in_a_browser() {
    use reef::serve::runin::Rule;
    use reef::serve::start_rounds_for_test;
    let rule = |min_days: u32| Rule {
        steps_per_day: 6,
        min_days,
        max_days: min_days.saturating_mul(2).max(4),
        need_clear_days: 1,
        tan_limit: f64::INFINITY,
        no2_limit: f64::INFINITY,
    };
    let key = || Some(reef::serve::auth::Key::parse(KEY).unwrap());
    let options = |min_days| TestOptions { key: key(), run_in_rule: rule(min_days), ..TestOptions::default() };
    let quick = start_rounds_for_test(None, options(2)).await;
    let stuck = start_rounds_for_test(None, options(1_000_000)).await;
    // the tanks' clocks stand still in tests: here they run, a step every 100 ms
    let clocks = [quick.clock.clone(), stuck.clock.clone()];
    let ticking = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            for clock in &clocks {
                clock.advance(10);
            }
        }
    });
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/client-screenshots");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests/keeper-browser.mjs");
    let args = [
        script.display().to_string(),
        format!("http://{}/", quick.addr),
        format!("http://{}/", stuck.addr),
        out.display().to_string(),
        KEY.to_string(),
    ];
    // its lines come as it runs (seen with --nocapture): each check says ok or FAILED
    let run = tokio::task::spawn_blocking(move || Command::new("node").args(&args).status()).await.unwrap();
    let status = run.expect("node runs");
    ticking.abort();
    quick.shutdown().await.unwrap();
    stuck.shutdown().await.unwrap();
    assert!(status.success(), "the keeper's app in a browser: checks failed (run with --nocapture to see which)");
}
