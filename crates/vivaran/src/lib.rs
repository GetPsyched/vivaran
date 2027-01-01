//! Turn financial statements into typed data.
//!
//! The library takes bytes and returns owned, serialisable types. It never
//! prints, prompts or reads files; that belongs to the caller.
//!
//! # Limits
//!
//! Input is untrusted, so a file is refused with [`Error::TooLarge`] when it
//! has more than [`MAX_INPUT_BYTES`], [`MAX_ROWS`] or two million cells.
//!
//! # Types from other crates
//!
//! Money is a [`rust_decimal::Decimal`], and dates are from [`jiff::civil`].
//! Both crates are re-exported, so that you can name these types without adding
//! a matching version of each.
//!
//! # Features
//!
//! - `redact`, off by default, adds a module that masks a file so that its
//!   layout can be shared.

mod error;
#[cfg(test)]
mod fixtures;
mod grid;
pub mod model;
mod parser;
#[cfg(feature = "redact")]
pub mod redact;
mod verify;
mod xls;

#[cfg(test)]
#[path = "../tests/support/xls.rs"]
mod test_xls;

use sha2::{Digest, Sha256};

pub use error::{Error, Result};
pub use jiff;
pub use model::Statement;
pub use rust_decimal;
pub use xls::{MAX_INPUT_BYTES, MAX_ROWS};

/// Options for reading a file. There are none yet.
//
// This will hold a password, so it must not implement `Debug`.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct ParseOptions {}

/// Parses one statement.
///
/// # Errors
///
/// - The file can't be read as a spreadsheet.
/// - No parser recognises it, or more than one does. Vivaran refuses rather
///   than guesses.
/// - A value isn't what the layout promises.
///
/// Balances that don't add up are not an error. They are a discrepancy in
/// [`Statement::checks`].
///
/// # Examples
///
/// ```no_run
/// use vivaran::model::Body;
/// use vivaran::{ParseOptions, parse};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let input = std::fs::read("statement.xls")?;
/// let statement = parse(&input, &ParseOptions::default())?;
/// if let Body::DepositAccount(account) = &statement.body {
///     for transaction in &account.transactions {
///         println!("{} {}", transaction.date, transaction.amount);
///     }
/// }
/// # Ok(())
/// # }
/// ```
pub fn parse(input: &[u8], _options: &ParseOptions) -> Result<Statement> {
    let grid = xls::decode(input)?;
    parser::parse(parser::REGISTRY, &grid, sha256(input))
}

fn sha256(input: &[u8]) -> String {
    use std::fmt::Write;

    Sha256::digest(input)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn hashes_as_lowercase_hex() {
        assert_eq!(
            super::sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
