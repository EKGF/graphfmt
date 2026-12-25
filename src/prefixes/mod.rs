//! Which prefixes a document gets.

mod collector;
mod links;
mod namespaces;
mod rename;
mod subjects;
mod vocabulary;

pub(crate) use collector::{ChosenPrefixes, PrefixCollector};
pub use rename::PrefixRename;
