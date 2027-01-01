use crate::model::Location;

pub type Result<T> = std::result::Result<T, Error>;

/// Why a file could not be parsed.
///
/// Messages never contain statement contents.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("only binary Excel files (.xls) are supported, and this looks like {found}")]
    UnsupportedFormat { found: &'static str },

    #[error("the file is damaged, or is not an Excel workbook")]
    Malformed,

    #[error("the file is encrypted, which is not supported")]
    Encrypted,

    #[error("the file is too large: the limit is {limit}")]
    TooLarge { limit: &'static str },

    #[error("no parser recognises this statement")]
    UnsupportedLayout,

    /// Each layout is a parser ID and a layout name.
    #[error("more than one parser recognises this statement: {}", .layouts.join(", "))]
    AmbiguousLayout { layouts: Vec<String> },

    #[error("expected {expected}{}", at(.location.as_ref()))]
    UnexpectedValue {
        /// The kind of value, never the value itself.
        expected: &'static str,
        location: Option<Location>,
    },
}

fn at(location: Option<&Location>) -> String {
    location.map_or_else(String::new, |location| format!(" at {location}"))
}
