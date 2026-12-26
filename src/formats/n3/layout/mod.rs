//! The layout: from pieces to lines.
//!
//! Four spaces, 120 columns. What fits stays on one line, apart from formulas
//! with several statements and subjects with several properties: those get a
//! line for each. No decision depends on the white space of the author, so a
//! second run changes nothing.

mod ahead;
mod level;
mod measure;
mod page;
mod place;
mod printer;
mod separate;

pub(super) use printer::Printer;
