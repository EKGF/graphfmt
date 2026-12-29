//! JSON-LD. It is formatted as it is written: the context, the names and the
//! shape stay. Only the order of the members of an object, and of the items of
//! a `@graph` at the top, is chosen here, because neither means anything.
//!
//! [`JsonLdFormatter`] works in four steps:
//!
//! 1. [`Contexts`](contexts::Contexts) reads up to the end of the context, and
//!    the local copies of those that it names, for the
//!    [`Aliases`](aliases::Aliases): the names of `@id` and `@graph`;
//! 2. [`Arranger`](arranger::Arranger) puts the tokens in a [`Log`](log::Log)
//!    in their new order. Whatever grows with the document is on disk;
//! 3. [`Walk`](walk::Walk) reads them in that order, for the layout, which is
//!    the one of the codec;
//! 4. [`Digest`](digest::Digest) reads the result again and compares it with
//!    the source.
//!
//! [`JsonLdSource`] reads the same documents as graphs, for the other formats.
//! [`JsonLdWriter`] writes a graph from another format, and
//! [`JsonLdDraft`](draft::JsonLdDraft) puts that in the layout.

mod aliases;
mod arranger;
mod contexts;
mod convert;
mod copy;
mod digest;
mod draft;
mod error;
mod format;
mod formatter;
mod frame;
mod log;
mod members;
mod reading;
mod record;
mod role;
mod tokens;
mod unmapped;
mod walk;
mod writer;

pub(super) use format::FORMAT;
pub(crate) use {
    convert::JsonLdSource,
    error::{exit_code, unresolved},
    formatter::JsonLdFormatter,
    writer::{JsonLdWriter, NoComments},
};
pub use {
    error::{ContextError, ContextProblem},
    unmapped::UnmappedNames,
};

#[cfg(test)]
mod tests;
