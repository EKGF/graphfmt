//! The layout that rdf-toolkit 2.0 writes with FIBO's options.
//!
//! Its rules were read from the source of
//! [rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit), copyright (c)
//! 2015 Enterprise Data Management Council, and checked against its output.
//! See `NOTICE.md` for its licence.

mod error;
mod escape;
mod indent;
mod literal;
mod namespaces;
mod references;
mod writer;

pub use error::{FormError, NameRole};
pub use literal::{ChangeObserver, LiteralChange, LiteralChanges};

pub(crate) use literal::LiteralNormaliser;
pub(crate) use namespaces::{NamespaceTable, PropertyNamespaces};
pub(crate) use references::References;
pub(crate) use writer::Writer;
