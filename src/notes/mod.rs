//! Turns comments into `skos:editorialNote` statements.

mod group;
mod kind;
mod ledger;
mod ontologies;
mod owl_api;
mod taker;

pub use ledger::{EditorialNote, EditorialNotes};
pub(crate) use {
    kind::CommentKind,
    owl_api::OwlApiComments,
    taker::{NoteTaker, Taken},
};
