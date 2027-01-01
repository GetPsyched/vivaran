mod redact;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use vivaran::model::CheckStatus;
use vivaran::{Error, MAX_INPUT_BYTES, ParseOptions, Statement};

/// Turn financial statements into typed data.
#[derive(Parser)]
#[command(name = "vivaran", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print everything in a statement as JSON
    Parse { file: PathBuf },
    /// Print only what is safe to share: no names, numbers or amounts
    ///
    /// Files are numbered in the order given, because their names can hold
    /// account numbers. The .xls files in a folder are in order of name. Fails if
    /// a file can't be parsed or has a discrepancy.
    Check {
        /// Files, or folders of .xls files
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Mask a statement so that support for it can be added
    Redact {
        /// The real statement
        input: PathBuf,
        /// Where to write the masked JSON; the file must not exist yet
        output: PathBuf,
    },
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Parse { file } => {
            let mut json = serde_json::to_string_pretty(&parse(&file)?)?;
            json.push('\n');
            io::stdout().write_all(json.as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Check { paths } => check(&paths),
        Command::Redact { input, output } => {
            redact::run(&input, &output)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Goes on after a file that fails, so that one run covers them all.
fn check(paths: &[PathBuf]) -> Result<ExitCode> {
    let files = find_files(paths)?;
    if files.is_empty() {
        bail!("there are no .xls files to check");
    }
    let mut out = io::stdout().lock();
    let (mut failed, mut with_discrepancy) = (0, 0);
    for (file, number) in files.iter().zip(1..) {
        let text = match parse(file) {
            Ok(statement) => {
                let mut checks = statement.checks.iter();
                if checks.any(|check| check.status == CheckStatus::Discrepancy) {
                    with_discrepancy += 1;
                }
                summary(&statement)
            }
            Err(error) => {
                failed += 1;
                format!("error: {error:#}\n")
            }
        };
        writeln!(out, "file {number}\n{}", indent(&text))?;
    }
    writeln!(
        out,
        "total\n  files: {}\n  failed: {failed}\n  with a discrepancy: {with_discrepancy}",
        files.len()
    )?;
    Ok(if failed + with_discrepancy == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn find_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in paths {
        if !path.is_dir() {
            files.push(path.clone());
            continue;
        }
        let mut found = Vec::new();
        for entry in fs::read_dir(path).context("cannot read a folder")? {
            let file = entry.context("cannot read a folder")?.path();
            let is_xls = file
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("xls"));
            if is_xls && !file.is_dir() {
                found.push(file);
            }
        }
        found.sort();
        files.append(&mut found);
    }
    Ok(files)
}

fn indent(text: &str) -> String {
    text.lines().map(|line| format!("  {line}\n")).collect()
}

/// Errors leave out the path, because banks put account numbers in file names.
fn read(path: &Path) -> Result<Vec<u8>> {
    let mut input = Vec::new();
    // One byte over the limit is enough for the library to refuse the file.
    File::open(path)
        .and_then(|file| {
            file.take(MAX_INPUT_BYTES as u64 + 1)
                .read_to_end(&mut input)
        })
        .context("cannot read the file")?;
    Ok(input)
}

fn parse(path: &Path) -> Result<Statement> {
    vivaran::parse(&read(path)?, &ParseOptions::default())
        .map_err(|error| match error {
            Error::UnsupportedLayout => {
                anyhow!("{error}; to help add support for it, see `vivaran redact --help`")
            }
            _ => error.into(),
        })
        .context("cannot parse the file")
}

fn summary(statement: &Statement) -> String {
    let mut lines = vec![
        format!("parser: {}", statement.parser.id),
        format!("layout: {}", statement.parser.layout),
        format!("transactions: {}", statement.body.transaction_count()),
        "checks:".to_owned(),
    ];
    for check in &statement.checks {
        let status = match check.status {
            CheckStatus::Verified => "verified",
            CheckStatus::Discrepancy => "discrepancy",
            CheckStatus::Unverifiable => "unverifiable",
        };
        // The stated and computed amounts stay out, because they are private.
        let location = match &check.location {
            Some(location) => format!(" at {location}"),
            None => String::new(),
        };
        lines.push(format!("  {}: {status}{location}", check.name));
    }
    lines.push(format!("warnings: {}", statement.warnings.len()));
    lines.push(format!("leftovers: {}", statement.leftovers.len()));
    for leftover in &statement.leftovers {
        lines.push(format!("  {}", leftover.location));
    }
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything that must stay private contains "SECRET" or a 7.
    const STATEMENT: &str = r#"{
        "schema_version": 1,
        "vivaran_version": "0.0.0",
        "parser": { "id": "in.example_bank.account", "layout": "xls-2026-12", "revision": 1 },
        "source_sha256": "7777",
        "institution": "SECRET",
        "generated_at": "2027-07-17T07:07:07",
        "period": { "start": "2027-07-07", "end": "2027-07-17" },
        "holders": ["SECRET"],
        "customer": { "id": "777", "address": ["SECRET"], "email": "SECRET", "tier": "SECRET" },
        "kind": "deposit_account",
        "body": {
            "account_number": "777",
            "status": "SECRET",
            "opened_on": "2027-07-07",
            "nomination": "SECRET",
            "branch": {
                "name": "SECRET",
                "address": ["SECRET"],
                "city": "SECRET",
                "state": "SECRET",
                "phone": "777",
                "ifsc": "SECRET",
                "micr": "777"
            },
            "currency": "INR",
            "opening_balance": "7.00",
            "closing_balance": "77.00",
            "overdraft_limit": "7.00",
            "total_debits": "7.00",
            "total_credits": "7.00",
            "debit_count": 7,
            "credit_count": 7,
            "transactions": [{
                "date": "2027-07-07",
                "value_date": "2027-07-07",
                "description": "SECRET",
                "amount": "7.00",
                "currency": "INR",
                "direction": "credit",
                "balance": "17.00",
                "reference": "SECRET"
            }]
        },
        "details": [{ "label": "SECRET", "value": "SECRET" }],
        "checks": [
            {
                "name": "running_balance",
                "status": "discrepancy",
                "stated": "17.00",
                "computed": "14.07",
                "location": { "type": "sheet_row", "sheet": 1, "row": 7 }
            },
            {
                "name": "closing_balance",
                "status": "verified",
                "stated": null,
                "computed": null,
                "location": null
            }
        ],
        "warnings": ["SECRET"],
        "leftovers": [
            { "text": "SECRET", "location": { "type": "sheet_row", "sheet": 1, "row": 30 } },
            { "text": "SECRET", "location": { "type": "sheet_row", "sheet": 2, "row": 1 } }
        ]
    }"#;

    #[test]
    fn check_shows_only_what_is_safe_to_share() {
        let statement = serde_json::from_str(STATEMENT).unwrap();
        assert_eq!(
            summary(&statement),
            "\
parser: in.example_bank.account
layout: xls-2026-12
transactions: 1
checks:
  running_balance: discrepancy at sheet 1, row 7
  closing_balance: verified
warnings: 1
leftovers: 2
  sheet 1, row 30
  sheet 2, row 1
"
        );
    }
}
