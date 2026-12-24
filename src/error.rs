//! [`FormatError`] — why a document was not formatted.

use {
    crate::{ExitCode, Omissions},
    async_fs_io::FsError,
    rdf_canonical_form::OrderingError,
    rdf_structural_model::DocumentPosition,
    rdf_turtle_codec::{
        DocumentError as TurtleDocumentError,
        ReadError as TurtleReadError,
    },
    rdf_xml_codec::{
        DocumentError as RdfXmlDocumentError,
        Error as RdfXmlReadError,
        Form1Error,
    },
    sort_governor::SorterError,
    std::io,
};

/// Why a source could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// It is not Turtle, or reading failed.
    #[error(transparent)]
    Turtle(#[from] TurtleReadError),
    /// It is not RDF/XML, or reading failed.
    #[error(transparent)]
    RdfXml(#[from] RdfXmlReadError),
}

impl SourceError {
    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Turtle(TurtleReadError::Io(_)) |
            Self::RdfXml(RdfXmlReadError::Io(_)) => ExitCode::Io,
            Self::Turtle(
                TurtleReadError::TokenLimit { .. } |
                TurtleReadError::PrefixLimit { .. } |
                TurtleReadError::NestingLimit { .. } |
                TurtleReadError::NestedTextLimit { .. } |
                TurtleReadError::CommentLimit { .. } |
                TurtleReadError::BlankNodeExhausted,
            ) |
            Self::RdfXml(
                RdfXmlReadError::InputLimit { .. } |
                RdfXmlReadError::IdLimit { .. } |
                RdfXmlReadError::PrefixLimit { .. } |
                RdfXmlReadError::EventLimit { .. } |
                RdfXmlReadError::CommentLimit { .. } |
                RdfXmlReadError::LiteralLimit { .. } |
                RdfXmlReadError::DepthLimit { .. } |
                RdfXmlReadError::EntityDepthLimit { .. } |
                RdfXmlReadError::EntityExpansionLimit { .. },
            ) => ExitCode::Budget,
            Self::Turtle(_) | Self::RdfXml(_) => ExitCode::Parse,
        }
    }
}

/// Why a document was not formatted.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// The source is not valid, or could not be read.
    #[error("{error}")]
    Read {
        /// What the reader found.
        error:    SourceError,
        /// Where, if the error is about the document.
        position: Option<DocumentPosition>,
    },
    /// The statements have no canonical order.
    #[error(transparent)]
    Order(#[from] OrderingError),
    /// The layout of `--fibo` cannot say what the graph says.
    #[error(transparent)]
    Fibo(#[from] RdfXmlDocumentError),
    /// Turtle cannot say what the graph says.
    #[error(transparent)]
    Turtle(#[from] TurtleDocumentError),
    /// RDF/XML cannot say what the graph says.
    #[error(transparent)]
    RdfXml(#[from] Form1Error),
    /// The source has something that the canonical layout does not keep.
    #[error("the document has {omissions}, which would be lost")]
    Omissions {
        /// How many there are.
        omissions: Omissions,
        /// Where the first one starts.
        first:     DocumentPosition,
    },
    /// Some comments got no place in the new document. This is a fault of the
    /// formatter, and better than losing them silently.
    #[error(
        "the document has {read} comments and its canonical form {written}; \
         please report this"
    )]
    LostComments {
        /// The comments in the source.
        read:    u64,
        /// The comments in the new document.
        written: u64,
    },
    /// The comments on the prefixes of the document are too long.
    #[error("the comments on prefixes take more than {limit} bytes")]
    PrefixComments {
        /// The bytes they may take.
        limit: usize,
    },
    /// The vocabularies of the document have too many namespaces.
    #[error("the namespaces of the document take more than {limit} bytes")]
    Namespaces {
        /// The bytes they may take.
        limit: usize,
    },
    /// A temporary file could not be used.
    #[error(transparent)]
    Scratch(#[from] FsError),
    /// The output or a report could not be written.
    #[error("cannot write: {0}")]
    Write(#[source] io::Error),
}

impl From<SorterError> for FormatError {
    fn from(error: SorterError) -> Self {
        Self::Order(OrderingError::Sort(error))
    }
}

impl FormatError {
    /// Where in the source the failure is, if it is in one place.
    #[must_use]
    pub const fn position(&self) -> Option<DocumentPosition> {
        match self {
            Self::Read { position, .. } => *position,
            Self::Omissions { first, .. } => Some(*first),
            _ => None,
        }
    }

    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Read { error, .. } => error.exit_code(),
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
            Self::Scratch(_) |
            Self::Write(_) => ExitCode::Io,
            Self::Fibo(RdfXmlDocumentError::Namespaces { .. }) |
            Self::RdfXml(Form1Error::Depth { .. }) |
            Self::PrefixComments { .. } |
            Self::Namespaces { .. } => ExitCode::Budget,
            Self::Order(_) |
            Self::Fibo(_) |
            Self::Turtle(_) |
            Self::RdfXml(_) |
            Self::LostComments { .. } |
            Self::Omissions { .. } => ExitCode::Form,
        }
    }
}
