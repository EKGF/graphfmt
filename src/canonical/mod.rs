//! Canonical form 1.

mod body;
mod comments;
mod document_comments;
mod formatter;
mod intake;
mod loose_comments;
mod omissions;
mod options;
mod prepared;
mod source;
mod top;
mod writer;

pub use {
    comments::Comments,
    formatter::CanonicalFormatter,
    omissions::Omissions,
    options::CanonicalOptions,
    prepared::PreparedDocument,
};
