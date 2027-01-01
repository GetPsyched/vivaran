//! Masks a spreadsheet so that its layout can be shared without its contents,
//! for people who add support for a statement.
//!
//! It works on any file that can be decoded, whether or not a parser knows it.
//! Words and dates stay readable. Other digits, email addresses, the part before
//! the `@` in a UPI ID, and what [`Hidden`] holds are masked.
//!
//! # Review before sharing
//!
//! **The library can't know which words are private.** Names, addresses and
//! birthdays stay readable unless they are in [`Hidden`]. The caller must have a
//! person review [`Redacted::readable`] before [`Redacted::json`] is shared.
//!
//! # Format
//!
//! The JSON is for people writing parsers. Its format can change in any release,
//! and [`schema_version`](crate::Statement::schema_version) doesn't cover it.

mod dates;
mod mask;

pub use mask::Hidden;

use crate::error::Result;
use crate::{ParseOptions, xls};

/// A masked spreadsheet, and what to review before it is shared.
//
// Both fields can hold private words, so it must not implement `Debug`.
#[non_exhaustive]
pub struct Redacted {
    /// The masked spreadsheet.
    pub json: String,
    /// Every word and date that is still readable, in order of appearance.
    pub readable: Vec<String>,
}

/// Masks one file. See the [module](self) for what a person must review.
///
/// # Errors
///
/// The file can't be read as a spreadsheet.
///
/// # Examples
///
/// ```no_run
/// use vivaran::ParseOptions;
/// use vivaran::redact::{Hidden, redact};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut hidden = Hidden::default();
/// hidden.add("Asha Example");
/// hidden.add("17/08/1993");
///
/// let input = std::fs::read("statement.xls")?;
/// let redacted = redact(&input, &ParseOptions::default(), &hidden)?;
/// // A person must review these before anyone shares `redacted.json`.
/// for text in &redacted.readable {
///     println!("{text}");
/// }
/// # Ok(())
/// # }
/// ```
pub fn redact(input: &[u8], _options: &ParseOptions, hidden: &Hidden) -> Result<Redacted> {
    let (grid, readable) = mask::mask(&xls::decode(input)?, hidden);
    Ok(Redacted {
        json: mask::to_json(&grid),
        readable,
    })
}
