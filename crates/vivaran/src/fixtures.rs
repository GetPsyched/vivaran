//! Parses every case in `fixtures/` and compares it with `expected.json`. See
//! `fixtures/README.md`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::parser::{self, Entry};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

#[test]
fn every_fixture_parses_as_expected() {
    let failures: Vec<String> = cases(Path::new(ROOT))
        .iter()
        .flat_map(|case| run(parser::REGISTRY, case))
        .collect();
    assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
}

/// Every `<parser id>/<layout>/<case>` directory.
fn cases(root: &Path) -> Vec<PathBuf> {
    directories(root)
        .iter()
        .flat_map(|parser| directories(parser))
        .flat_map(|layout| directories(&layout))
        .collect()
}

fn directories(path: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

/// Returns one line for each difference.
fn run(registry: &[Entry], case: &Path) -> Vec<String> {
    let parts: Vec<_> = case
        .iter()
        .rev()
        .take(3)
        .map(|p| p.to_string_lossy())
        .collect();
    let name = format!("{}/{}/{}", parts[2], parts[1], parts[0]);

    let differences = match outputs(registry, case) {
        Ok((mut actual, expected)) => {
            actual.as_object_mut().unwrap().remove("vivaran_version");
            let mut differences = Vec::new();
            for (field, directory) in [("id", &parts[2]), ("layout", &parts[1])] {
                if actual["parser"][field] != **directory {
                    differences.push(format!("parser.{field} does not match the directory"));
                }
            }
            compare("", Some(&expected), Some(&actual), &mut differences);
            differences
        }
        Err(problem) => vec![problem],
    };
    differences
        .into_iter()
        .map(|difference| format!("{name}: {difference}"))
        .collect()
}

/// The actual and the expected output.
fn outputs(registry: &[Entry], case: &Path) -> Result<(Value, Value), String> {
    let read = |file: &str| {
        fs::read_to_string(case.join(file)).map_err(|error| format!("{file}: {error}"))
    };
    let grid = serde_json::from_str(&read("grid.json")?).map_err(|e| format!("grid.json: {e}"))?;
    let expected =
        serde_json::from_str(&read("expected.json")?).map_err(|e| format!("expected.json: {e}"))?;
    let statement =
        parser::parse(registry, &grid, "0".repeat(64)).map_err(|error| error.to_string())?;
    Ok((serde_json::to_value(statement).unwrap(), expected))
}

/// Describes each difference by its path, such as `body.transactions[2].amount`.
fn compare(path: &str, expected: Option<&Value>, actual: Option<&Value>, out: &mut Vec<String>) {
    match (expected, actual) {
        (Some(Value::Object(expected)), Some(Value::Object(actual))) => {
            let mut keys: Vec<_> = expected.keys().chain(actual.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                compare(&path, expected.get(key), actual.get(key), out);
            }
        }
        (Some(Value::Array(expected)), Some(Value::Array(actual))) => {
            for index in 0..expected.len().max(actual.len()) {
                let path = format!("{path}[{index}]");
                compare(&path, expected.get(index), actual.get(index), out);
            }
        }
        _ if expected == actual => {}
        _ => {
            let show = |value: Option<&Value>| {
                value.map_or_else(|| "nothing".to_owned(), Value::to_string)
            };
            out.push(format!(
                "{path}: expected {}, got {}",
                show(expected),
                show(actual)
            ));
        }
    }
}

/// Tests the harness with a parser that exists only in tests.
mod harness {
    use serde_json::json;

    use super::*;
    use crate::parser::entry;
    use crate::parser::tests::ExampleA;

    static EXAMPLES: &[Entry] = &[entry::<ExampleA>()];

    /// A `fixtures` directory that is deleted after the test.
    struct Fixtures(PathBuf);

    impl Fixtures {
        fn new(test: &str) -> Self {
            let name = format!("vivaran-{}-{test}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn add(&self, case: &str, files: &[(&str, &Value)]) {
            let directory = self.0.join(case);
            fs::create_dir_all(&directory).unwrap();
            for (name, content) in files {
                fs::write(directory.join(name), content.to_string()).unwrap();
            }
        }

        fn run(&self) -> Vec<String> {
            cases(&self.0)
                .iter()
                .flat_map(|case| run(EXAMPLES, case))
                .collect()
        }
    }

    impl Drop for Fixtures {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn grid() -> Value {
        json!({ "sheets": [{ "name": "S", "rows": [
            { "row": 1, "cells": [{ "text": "Example A" }] }
        ] }] })
    }

    fn expected() -> Value {
        let unverifiable = |name| {
            json!({
                "name": name,
                "status": "unverifiable",
                "stated": null,
                "computed": null,
                "location": null
            })
        };
        json!({
            "schema_version": 1,
            "parser": { "id": "in.example_a.account", "layout": "xls-2026-12", "revision": 1 },
            "source_sha256": "0".repeat(64),
            "institution": "Example A",
            "generated_at": null,
            "period": null,
            "holders": [],
            "customer": { "id": null, "address": [], "email": null, "tier": null },
            "kind": "deposit_account",
            "body": {
                "account_number": null,
                "status": null,
                "opened_on": null,
                "nomination": null,
                "branch": null,
                "currency": "INR",
                "opening_balance": null,
                "closing_balance": null,
                "overdraft_limit": null,
                "total_debits": null,
                "total_credits": null,
                "debit_count": null,
                "credit_count": null,
                "transactions": []
            },
            "details": [{ "label": null, "value": "an invented detail" }],
            "checks": [
                unverifiable("running_balance"),
                unverifiable("closing_balance"),
                unverifiable("total_debits"),
                unverifiable("total_credits"),
                unverifiable("debit_count"),
                unverifiable("credit_count")
            ],
            "warnings": ["an invented warning"],
            "leftovers": [{
                "text": "Example A",
                "location": { "type": "sheet_row", "sheet": 1, "row": 1 }
            }]
        })
    }

    #[test]
    fn a_matching_case_passes() {
        let fixtures = Fixtures::new("match");
        fixtures.add(
            "in.example_a.account/xls-2026-12/normal",
            &[("grid.json", &grid()), ("expected.json", &expected())],
        );
        assert_eq!(cases(&fixtures.0).len(), 1);
        assert_eq!(fixtures.run(), [""; 0]);
    }

    #[test]
    fn each_difference_is_named() {
        let mut wrong = expected();
        wrong["institution"] = json!("Example Z");
        wrong["warnings"] = json!([]);
        wrong["body"]["typo"] = Value::Null;
        wrong["leftovers"][0]["location"]["row"] = json!(2);

        let fixtures = Fixtures::new("differences");
        fixtures.add(
            "in.example_a.account/xls-2026-12/wrong",
            &[("grid.json", &grid()), ("expected.json", &wrong)],
        );
        let case = "in.example_a.account/xls-2026-12/wrong";
        assert_eq!(
            fixtures.run(),
            [
                format!("{case}: body.typo: expected null, got nothing"),
                format!(r#"{case}: institution: expected "Example Z", got "Example A""#),
                format!("{case}: leftovers[0].location.row: expected 2, got 1"),
                format!(r#"{case}: warnings[0]: expected nothing, got "an invented warning""#),
            ]
        );
    }

    #[test]
    fn a_case_in_the_wrong_directory_fails() {
        let fixtures = Fixtures::new("directory");
        fixtures.add(
            "in.example_a.account/xls-2020-01/normal",
            &[("grid.json", &grid()), ("expected.json", &expected())],
        );
        assert_eq!(
            fixtures.run(),
            ["in.example_a.account/xls-2020-01/normal: \
              parser.layout does not match the directory"]
        );
    }

    #[test]
    fn a_case_that_cannot_run_fails() {
        let fixtures = Fixtures::new("broken");
        let unknown = json!({ "sheets": [] });
        let typo = json!({ "sheets": [], "extra": 1 });
        fixtures.add("p/l/a", &[("grid.json", &grid())]);
        fixtures.add(
            "p/l/b",
            &[("grid.json", &unknown), ("expected.json", &expected())],
        );
        fixtures.add(
            "p/l/c",
            &[("grid.json", &typo), ("expected.json", &expected())],
        );

        let failures = fixtures.run();
        assert_eq!(failures.len(), 3, "{failures:?}");
        assert!(failures[0].starts_with("p/l/a: expected.json: "));
        assert_eq!(failures[1], "p/l/b: no parser recognises this statement");
        assert!(failures[2].starts_with("p/l/c: grid.json: unknown field `extra`"));
    }
}
