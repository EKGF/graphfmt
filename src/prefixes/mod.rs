//! Which prefixes a document gets.

mod collector;
mod links;
mod namespaces;
mod rename;
mod standard;
mod subjects;
mod vocabulary;

pub use rename::PrefixRename;
pub(crate) use {
    collector::{ChosenPrefixes, PrefixCollector},
    standard::{FullIris, StandardName},
};
