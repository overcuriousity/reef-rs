//! The view's own tests: the pure modules of the page under Node.

use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::Command;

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
