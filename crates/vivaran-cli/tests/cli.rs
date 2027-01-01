//! Runs the real command. All values are invented.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../../vivaran/tests/support/xls.rs"]
mod xls;

use xls::{MERGE_CELLS, Value, Workbook};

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

fn fixture(case: &str) -> Workbook {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/in.hdfc_bank.account/xls-2026-01")
        .join(case)
        .join("grid.json");
    Workbook::from_fixture(&std::fs::read_to_string(path).unwrap())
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
fn check_goes_through_files_and_folders() {
    let folder = folder(
        "folder",
        &[
            ("SECRET-2.XLS", &fixture("does-not-add-up").build()),
            ("SECRET-1.xls", b"<table>SECRET</table>"),
            ("notes.txt", b"SECRET"),
        ],
    );
    let normal = file("normal.xls", &fixture("normal").build());
    let output = run("check", &[&normal, &folder]);
    assert!(!output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "\
file 1
  parser: in.hdfc_bank.account
  layout: xls-2026-01
  transactions: 4
  checks:
    running_balance: verified
    closing_balance: verified
    total_debits: verified
    total_credits: verified
    debit_count: verified
    credit_count: verified
  warnings: 0
  leftovers: 0

file 2
  error: cannot parse the file: only binary Excel files (.xls) are supported, and this looks like HTML or XML

file 3
  parser: in.hdfc_bank.account
  layout: xls-2026-01
  transactions: 3
  checks:
    running_balance: discrepancy at sheet 1, row 24
    closing_balance: discrepancy
    total_debits: verified
    total_credits: discrepancy
    debit_count: verified
    credit_count: discrepancy
  warnings: 0
  leftovers: 0

total
  files: 3
  failed: 1
  with a discrepancy: 1
"
    );
}

/// The decoder panics on this damage, and that must not stop the others.
#[test]
fn check_goes_on_after_a_damaged_file() {
    let good = file("before-damaged.xls", &fixture("normal").build());
    let damaged = fixture("normal").sheet_record(MERGE_CELLS, &[]);
    let damaged = file("damaged.xls", &damaged.build());
    let output = run("check", &[&good, &damaged, &good]);
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.matches("  transactions: 4\n").count(), 2, "{text}");
    for part in [
        "file 2\n  error: cannot parse the file: the file is damaged",
        "file 3\n  parser: in.hdfc_bank.account\n",
        "total\n  files: 3\n  failed: 1\n  with a discrepancy: 0\n",
    ] {
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn check_fails_only_for_errors_and_discrepancies() {
    let good = file("good.xls", &fixture("normal").build());
    assert!(run("check", &[&good, &good]).status.success());

    // Adds text that the parser doesn't know.
    let grid = include_str!("../../../fixtures/in.hdfc_bank.account/xls-2026-01/normal/grid.json")
        .replace("Account Status :Regular", "SECRET");
    let leftover = file("leftover.xls", &Workbook::from_fixture(&grid).build());
    let output = run("check", &[&leftover]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("leftovers: 1\n    sheet 1, row 17\n"),
        "{text}"
    );
    assert!(!text.contains("SECRET"));

    let wrong = file("wrong.xls", &fixture("does-not-add-up").build());
    assert!(!run("check", &[&wrong]).status.success());
    assert!(!run("check", &[&good, Path::new("SECRET")]).status.success());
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
