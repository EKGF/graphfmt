//! Canonical form 1.

mod body;
mod carrier;
#[cfg(feature = "lsp")]
mod check;
mod comments;
mod document_comments;
mod formatter;
mod graph_names;
mod intake;
mod lines;
mod loose_comments;
mod omissions;
mod options;
mod parts;
mod prepared;

pub(crate) use carrier::InSyntax;
pub use {
    carrier::LeftOutComments,
    comments::Comments,
    formatter::CanonicalFormatter,
    omissions::Omissions,
    options::CanonicalOptions,
    prepared::PreparedDocument,
};
