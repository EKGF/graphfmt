//! What the syntaxes of OWL 2 share. A document holds axioms, and those are
//! more than a graph: they are never turned into triples here.
//!
//! An [`OntologySyntax`] only reads the parts of a document one by one and
//! writes them, so nothing here knows of a codec. [`OntologyFormatter`] works
//! in three steps for all of them:
//!
//! 1. [`Intake`](intake::Intake) reads the axioms with their comments, for the
//!    ordering stage of owl-canonical-form. That sorts them, on disk when there
//!    are many;
//! 2. [`Printer`](printer::Printer) writes them in that order. In a syntax with
//!    a frame for each name, [`Frames`](frames::Frames) puts the declarations
//!    of a name where its frames start;
//! 3. [`Digest`](digest::Digest) reads the new text and compares it with what
//!    was to be written.

mod declarations;
mod digest;
mod entry;
mod error;
mod formatter;
mod frames;
mod intake;
mod names;
mod printer;
mod repeats;
mod source;
mod syntax;
mod unframed;

#[cfg(test)]
pub(in crate::formats) use {digest::Digest, intake::Intake};
pub(in crate::formats) use {
    entry::Item,
    names::ShownNames,
    syntax::{
        GeneratedComments,
        LookAhead,
        OntologyReader,
        OntologySyntax,
        OntologyWriter,
    },
};
pub(crate) use {
    error::exit_code,
    formatter::{OntologyFormatter, OntologyOptions},
    repeats::{Repeat, Repeats},
};
