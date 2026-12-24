//! Turns comments into `skos:editorialNote` statements.

mod group;
mod kind;
mod ledger;
mod ontologies;
mod taker;

pub use ledger::{EditorialNote, EditorialNotes};
pub(crate) use {
    kind::CommentKind,
    taker::{NoteTaker, Taken},
};
