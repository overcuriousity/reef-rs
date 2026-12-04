//! The view's own tests: the pure modules of the page under Node.

use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

/// Runs `node --test` on every `*.test.mjs` in `client-tests/`; fails when one fails. Without
/// `node` on the path it says so and passes.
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
    let out = match Command::new("node").arg("--test").args(&files).current_dir(&dir).output() {
        Ok(out) => out,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            println!("skipped: node is not installed");
            return;
        }
        Err(e) => panic!("cannot run node: {e}"),
    };
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the client tests failed:\n{text}");
}
