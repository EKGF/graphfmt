//! RDF/XML.

mod error;
mod format;
mod reader;
mod writer;

pub(crate) use {
    error::{exit_code, failure, unresolved},
    reader::remark,
};
pub(super) use {format::FORMAT, reader::open};
