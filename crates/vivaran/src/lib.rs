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

mod error;
mod grid;
pub mod model;
mod xls;

#[cfg(test)]
#[path = "../tests/support/xls.rs"]
mod test_xls;

pub use error::{Error, Result};
pub use jiff;
pub use model::Statement;
pub use rust_decimal;
pub use xls::{MAX_INPUT_BYTES, MAX_ROWS};

/// Options for [`parse`]. There are none yet.
//
// This will hold a password, so it must not implement `Debug`.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct ParseOptions {}

/// Parses one statement.
///
/// # Errors
///
/// Returns an error when the file can't be read as a spreadsheet, and
/// [`Error::UnsupportedLayout`] when no parser recognises it. No layout is
/// supported yet.
pub fn parse(input: &[u8], _options: &ParseOptions) -> Result<Statement> {
    xls::decode(input)?;
    Err(Error::UnsupportedLayout)
}
