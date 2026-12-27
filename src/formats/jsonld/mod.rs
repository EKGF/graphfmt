//! JSON-LD. It is formatted as it is written: the context, the names and the
//! shape stay. Only the order of the members of an object, and of the items of
//! a `@graph` at the top, is chosen here, because neither means anything.
//!
//! [`JsonLdFormatter`] works in four steps:
//!
//! 1. [`Aliases`](aliases::Aliases) reads up to the end of the context, for the
//!    names that it gives to `@id` and `@graph`;
//! 2. [`Arranger`](arranger::Arranger) puts the tokens in a [`Log`](log::Log)
//!    in their new order. Whatever grows with the document is on disk;
//! 3. [`Walk`](walk::Walk) reads them in that order, for the layout, which is
//!    the one of the codec;
//! 4. [`Digest`](digest::Digest) reads the result again and compares it with
//!    the source.

mod aliases;
mod arranger;
mod digest;
mod error;
mod format;
mod formatter;
mod frame;
mod log;
mod members;
mod record;
mod role;
mod tokens;
mod walk;

pub(super) use format::FORMAT;
pub(crate) use {error::exit_code, formatter::JsonLdFormatter};

#[cfg(test)]
mod tests;
