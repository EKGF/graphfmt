//! RDF/XML.

mod error;
mod format;
mod losses;
mod reader;
mod writer;

pub use losses::VersionedPart;
pub(crate) use {
    error::{exit_code, unresolved},
    reader::RdfXmlSource,
};
pub(super) use {format::FORMAT, reader::open};
