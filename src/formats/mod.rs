//! The formats: what each of them is, and how it is read and written.
//!
//! A document goes from any [`Reader`] through one stream of statements to any
//! [`Writer`], so nothing here knows of pairs of formats. To add one:
//!
//! 1. Add a variant to [`Syntax`](crate::Syntax), with its names for the
//!    command line, and a folder here with its [`Format`], which has the facts:
//!    extensions, languages in editors, marks of comments, where it has
//!    prefixes, how it tells its base, and what it cannot hold.
//! 2. In that folder, implement [`Reader`]. Add it to [`Source`].
//! 3. Implement [`Writer`] and [`TopWriter`] there, and add them to [`Output`]
//!    and [`Top`]. In a format with one statement on each line, [`LinesWriter`]
//!    writes the lines in order, and `LineText` makes them. A format that is
//!    only read has `is_writable: false`. It has no writer, so there it gives
//!    [`FormatError::ReadOnly`](crate::FormatError::ReadOnly).
//! 4. Add the errors of its codec to [`SourceError`](crate::SourceError) and
//!    [`FormatError`](crate::FormatError), with their exit codes in the folder.
//!
//! A format that needs more than the text, such as a mapping to properties of
//! its own, takes that with its [`ReadSettings`].
//!
//! What a statement needs and the format cannot say is an error of its writer,
//! with exit code 4. Nothing is left out silently.
//!
//! A format that holds more than RDF, such as rules or axioms, is not formatted
//! through this stream, because that would lose the rest. It needs a layout of
//! its own beside [`Layout::Canonical`](crate::tool::Layout), as `--fibo` and
//! [`n3`], [`jsonld`] and [`ontology`] have, and uses this stream only to
//! become another format, or to come from one.
//!
//! A syntax of OWL 2 shares its layout with the others. It implements
//! [`OntologySyntax`](ontology::OntologySyntax), as [`functional`],
//! [`owl_xml`], [`manchester`] and [`owl_json`] do.

mod format;
pub(crate) mod functional;
pub(crate) mod jsonld;
pub(crate) mod lines;
pub(crate) mod manchester;
pub(crate) mod n3;
pub(crate) mod ontology;
mod output;
pub(crate) mod owl_json;
pub(crate) mod owl_xml;
pub(crate) mod rdf_xml;
pub(crate) mod rdfa;
mod reader;
mod remark;
mod source;
mod store;
mod top;
mod trig;
pub(crate) mod turtle;
mod writer;

pub(crate) use {
    format::{CommentMarks, Conversions, Format, PrefixUse, Unit},
    lines::{LineText, LinesWriter},
    output::Output,
    reader::{ReadSettings, Reader},
    source::Source,
    top::{Top, TopWriter},
    writer::Writer,
};
pub use {
    jsonld::{ContextError, ContextProblem, UnmappedNames},
    manchester::WiderForm,
    rdf_xml::VersionedPart,
    remark::SourceRemark,
};
