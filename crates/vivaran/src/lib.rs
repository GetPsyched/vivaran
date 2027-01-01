//! Turn financial statements into typed data.
//!
//! # Types from other crates
//!
//! Money is a [`rust_decimal::Decimal`], and dates are from [`jiff::civil`].
//! Both crates are re-exported, so that you can name these types without adding
//! a matching version of each.

pub mod model;

pub use jiff;
pub use model::Statement;
pub use rust_decimal;
