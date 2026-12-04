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

/// The page in Chromium (Playwright), on the reference tank at the tank's noon and at 02:00:
/// `client-tests/browser.mjs` checks the canvas, the scaling, the requests and the console,
/// and saves a screenshot of each in `target/client-screenshots/`. Ignored: it needs Chromium
/// and Playwright, and making the full-size tank takes about half a minute.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs Chromium and Playwright; makes a full-size tank"]
async fn the_view_in_a_browser() {
    let made = Instant::now();
    // step 0 at 12:00 UTC, the tank's local time (offset 0)
    let noon = World::create(WorldConfig::reference(7), Params::default_params(), 12 * 3600).unwrap();
    eprintln!("the reference tank was made in {:.1} s", made.elapsed().as_secs_f64());
    let mut night = noon.clone();
    night.clock.start_unix_s = 2 * 3600;
    let scene = format!("{}x{}", 2 * noon.grid.w, 2 * noon.grid.h);
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/client-screenshots");

    let lit = run_in_browser(noon, &out, "tank-1920x1080.png", &scene, 20.0).await;
    let dark = run_in_browser(night, &out, "tank-night.png", &scene, 0.0).await;
    eprintln!("mean brightness: noon {lit:.2}, 02:00 {dark:.2}");
    assert!(dark < lit / 5.0, "night {dark} is not below a fifth of noon {lit}");
}

/// Serves `world`, lets the server run its first six steps (one light step: the light field is
/// recomputed for the world's own time of day, and the frame of step 6 compares and resends the
/// light), then runs `browser.mjs` on the page; returns the mean brightness it measured.
async fn run_in_browser(world: World, out: &Path, name: &str, scene: &str, least: f64) -> f64 {
    let server = start_for_test(world, TestOptions::default()).await;
    server.clock.advance(60);
    let deadline = Instant::now() + Duration::from_secs(120);
    while server.sim.frames().borrow().step < 6 {
        assert!(Instant::now() < deadline, "the server did not run six steps");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let script: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("client-tests/browser.mjs");
    let args = [
        script.display().to_string(),
        format!("http://{}/", server.addr),
        out.display().to_string(),
        name.to_string(),
        scene.to_string(),
        least.to_string(),
    ];
    let run = tokio::task::spawn_blocking(move || Command::new("node").args(&args).output()).await.unwrap();
    let output = run.expect("node runs");
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    eprintln!("{name}:\n{text}");
    server.shutdown().await;
    assert!(output.status.success(), "the browser test failed for {name}:\n{text}");
    text.lines()
        .find_map(|l| l.strip_prefix("mean_brightness=")?.trim().parse().ok())
        .unwrap_or_else(|| panic!("no mean brightness in:\n{text}"))
}
