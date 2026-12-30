//! Quick answers for Sextant: math, units, currency and time zones.
//! Pure logic with no UI, so it builds and tests in seconds.

#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

mod calc;
mod related;
mod time;

pub use calc::{Calculator, Eval};
pub use calc_engine::Rates;
pub use related::connector;
pub use time::time_answer;

/// One quick answer: what Enter copies, plus an optional second line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What Enter copies, e.g. "8.04672 km", "393.75", "23:00".
    pub value: String,
    /// Second line, e.g. "Thursday, December 17 · London (GMT)".
    pub detail: Option<Detail>,
}

/// What the second line of an answer says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// The date of the European Central Bank rates used.
    Rates(String),
    /// A unit conversion with nothing more to say.
    Conversion,
    /// The day and place of a time.
    Text(String),
}
