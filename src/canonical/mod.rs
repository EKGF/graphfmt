//! Canonical form 1.

mod body;
mod formatter;
mod omissions;
mod prepared;
mod source;
mod writer;

pub use {
    formatter::CanonicalFormatter,
    omissions::Omissions,
    prepared::PreparedDocument,
};
