//! [`FormatError`] — why a document was not formatted.

use {
    crate::{ExitCode, FormError},
    rdf_canonical_form::OrderingError,
    rdf_xml_codec::{DocumentPosition, Error as ReadError},
    sort_governor::SorterError,
    std::io,
};

/// Why a document was not formatted.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// The source is not RDF/XML, or could not be read.
    #[error("{error}")]
    Read {
        /// What the reader found.
        error:    ReadError,
        /// Where, if the error is about the document.
        position: Option<DocumentPosition>,
    },
    /// The statements have no canonical order.
    #[error(transparent)]
    Order(#[from] OrderingError),
    /// The form cannot say what the graph says.
    #[error(transparent)]
    Form(#[from] FormError),
    /// The properties use more namespaces than the budget allows.
    #[error("the namespaces of the properties take more than {limit} bytes")]
    Namespaces {
        /// The limit in bytes.
        limit: usize,
    },
    /// The output or a report could not be written.
    #[error("cannot write: {0}")]
    Write(#[source] io::Error),
}

impl FormatError {
    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Read { error, .. } => {
                match error {
                    ReadError::Io(_) => ExitCode::Io,
                    ReadError::InputLimit { .. } |
                    ReadError::IdLimit { .. } |
                    ReadError::PrefixLimit { .. } |
                    ReadError::EventLimit { .. } |
                    ReadError::LiteralLimit { .. } |
                    ReadError::DepthLimit { .. } |
                    ReadError::EntityDepthLimit { .. } |
                    ReadError::EntityExpansionLimit { .. } => ExitCode::Budget,
                    _ => ExitCode::Parse,
                }
            },
            Self::Order(error) if error.is_budget() => ExitCode::Budget,
            Self::Order(OrderingError::Sort(
                SorterError::Io(_) |
                SorterError::Encode(_) |
                SorterError::Decode(_) |
                SorterError::SessionFailed |
                SorterError::ReplaySourceFailed |
                SorterError::ReplayInUse |
                SorterError::Worker(_) |
                SorterError::Gone,
            )) |
            Self::Write(_) => ExitCode::Io,
            Self::Order(_) | Self::Form(_) => ExitCode::Form,
            Self::Namespaces { .. } => ExitCode::Budget,
        }
    }
}
