//! Runs the real command. All values are invented.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../../vivaran/tests/support/xls.rs"]
mod xls;

use xls::{Value, Workbook};

/// Writes a file with a private-looking name for one test.
fn file(name: &str, content: &[u8]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("SECRET-{name}"));
    std::fs::write(&path, content).unwrap();
    path
}

fn run(command: &str, paths: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vivaran"))
        .arg(command)
        .args(paths)
        .output()
        .unwrap()
}

/// Runs the command and checks that it fails without naming the file. `check`
/// reports on stdout, so that there is one text to share.
fn fails(command: &str, path: &Path) -> String {
    let output = run(command, &[path]);
    assert!(!output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for text in [&stdout, &stderr] {
        assert!(!text.contains("SECRET"), "{text}");
    }
    let (used, unused) = match command {
        "check" => (stdout, stderr),
        _ => (stderr, stdout),
    };
    assert_eq!(unused, "");
    used
}

/// A folder with these files, and nothing from an earlier run.
fn folder(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("SECRET-{name}"));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir(&path).unwrap();
    for (name, content) in files {
        std::fs::write(path.join(name), content).unwrap();
    }
    path
}

#[test]
fn check_needs_a_file() {
    let empty = folder("empty", &[("notes.txt", b"SECRET")]);
    let output = run("check", &[&empty]);
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("there are no .xls files to check"));
    assert!(!stderr.contains("SECRET"));
    assert!(!run("check", &[]).status.success());
}

#[test]
fn an_unsupported_statement_fails() {
    let workbook = Workbook::new().sheet("SECRET", vec![(0, 0, Value::Text("SECRET"))]);
    let path = file("unsupported.xls", &workbook.build());
    for command in ["parse", "check"] {
        let error = fails(command, &path);
        assert!(error.contains("no parser recognises this statement"));
        assert!(error.contains("see `vivaran redact --help`"));
    }
}

#[test]
fn a_file_in_another_format_fails() {
    let path = file("html.xls", b"<table>SECRET</table>");
    let error = fails("parse", &path);
    assert!(error.contains("HTML or XML"));
    assert!(!error.contains("vivaran redact"));
}

#[test]
fn a_missing_file_fails() {
    let stderr = fails("parse", Path::new("SECRET-missing.xls"));
    assert!(stderr.contains("cannot read the file"));
}

#[test]
fn a_file_over_the_size_limit_fails() {
    let path = file("large.xls", &vec![0; vivaran::MAX_INPUT_BYTES + 1]);
    let stderr = fails("parse", &path);
    std::fs::remove_file(path).unwrap();
    assert!(stderr.contains("16 MiB"));
}
